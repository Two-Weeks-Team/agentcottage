//! Audited delivery of one candidate to the authenticated planning session.
//! The planning owner supplies the live context and the exact basis mapping.
//! This module records source reads; it has no approval or execution entry point.
use crate::{
    AppointmentAuthority, Decision, Error, FixtureCaller, Ledger, ProjectScope, ResolvedSource,
    SourceVersion, Window, appointment, decision, project_memory, sha256, wiki,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

pub(crate) mod history;
mod opinion;
pub(crate) mod readback;
mod setup;
pub use history::*;
pub use opinion::*;
pub use setup::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheCandidatePlan {
    pub registration: String,
    pub mac: String,
    pub volume: String,
    pub task: String,
    pub target: String,
    pub fingerprint: String,
    pub event: String,
    pub revision: i64,
    pub basis: String,
    pub seq: u64,
}

/// Trusted host input, independently resolved for each read and contribution.
/// Supply no context when the plan is closed or current scope, identity, grant
/// or ledger time cannot be established. A submitted plan is never a context.
#[derive(Clone, Copy)]
pub struct CacheCandidateReadContext<'a> {
    pub plan: &'a CacheCandidatePlan,
    pub project: &'a ProjectScope,
    /// The immutable source mapped to this basis by the planning host.
    pub source: SourceVersion,
    pub actor: &'a FixtureCaller,
    pub appointment: &'a AppointmentAuthority,
    pub grant_id: &'a str,
    pub device: &'a str,
    pub physical_id: &'a str,
    pub session: &'a str,
    pub session_window: Window,
    pub now: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CacheCandidateReadReceipt {
    pub id: i64,
    pub plan: CacheCandidatePlan,
    pub evidence_id: i64,
    pub source_revision: i64,
    pub source_digest: [u8; 32],
    pub author: String,
    pub role: String,
    pub session_digest: [u8; 32],
    pub read_at: i64,
}

/// Returned to the reading session after the provenance write commits.
/// The contribution must carry the receipt it received with this body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheCandidateRead {
    pub body: String,
    pub receipt: CacheCandidateReadReceipt,
}

const C5_TABLES: [&str; 5] = [
    "cache_candidate_reads",
    "cache_candidate_opinions",
    "cache_candidate_consultations",
    "cache_candidate_close_seals",
    "cache_candidate_close_links",
];

/// A pre-C5 ledger has none of the core tables and no first preparation.
/// Once any C5 table is present, installing missing tables could hide lost
/// history. A complete core may legitimately predate first preparations.
pub(crate) fn c5_schema_installed(db: &Connection) -> Result<bool, Error> {
    // Query the stored schema rather than connection-cached table metadata.
    let (installed, prepared): (i64, bool) = db.query_row(
        "SELECT count(*) FILTER (WHERE name <> ?6), count(*) FILTER (WHERE name = ?6) <> 0
           FROM main.sqlite_schema
          WHERE type = 'table' AND name IN (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params_from_iter(C5_TABLES.into_iter().chain(["cache_candidate_setups"])),
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if installed == C5_TABLES.len() as i64 {
        return Ok(true);
    }
    if installed == 0 && !prepared {
        return Ok(false);
    }
    Err(Error::CaseDenied)
}

pub(crate) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    install_c5(tx)?;
    readback::install(tx)
}

fn install_c5(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cache_candidate_reads (
             id INTEGER PRIMARY KEY,
             evidence_id INTEGER NOT NULL REFERENCES project_evidence(id),
             plan TEXT NOT NULL,
             appointment_id TEXT NOT NULL REFERENCES appointments(id),
             epoch INTEGER NOT NULL,
             author TEXT NOT NULL,
             role TEXT NOT NULL,
             physical_id TEXT NOT NULL,
             session_digest BLOB NOT NULL CHECK(length(session_digest)=32),
             session_from INTEGER NOT NULL,
             grant_id TEXT NOT NULL REFERENCES wiki_grants(id),
             read_at INTEGER NOT NULL,
             UNIQUE(evidence_id,plan,appointment_id,epoch,session_digest,session_from,grant_id)
         );",
    )?;
    opinion::install(tx)?;
    history::install(tx)
}

struct Binding {
    evidence: i64,
    plan: String,
    role: String,
    session_digest: [u8; 32],
    source: ResolvedSource,
}

impl Binding {
    fn matches_publication(&self, publication: Option<i64>) -> bool {
        publication.is_none_or(|id| self.evidence == id)
    }
}

impl Ledger {
    /// Delivers only the current source of the authenticated candidate plan.
    /// A repeat under the same binding preserves the first delivery time.
    pub fn read_cache_candidate(
        &mut self,
        context: Option<&CacheCandidateReadContext<'_>>,
    ) -> Result<Option<CacheCandidateRead>, Error> {
        self.read_cache_candidate_for_publication(context, None)
    }

    /// The parent's exact source identity is checked in the read receipt's
    /// write transaction. An earlier lookup is not sufficient to pin it.
    pub fn read_cache_candidate_for_publication(
        &mut self,
        context: Option<&CacheCandidateReadContext<'_>>,
        publication: Option<i64>,
    ) -> Result<Option<CacheCandidateRead>, Error> {
        self.read_cache_candidate_with_sample(context, publication, None)
    }

    pub(crate) fn read_cache_candidate_with_sample(
        &mut self,
        context: Option<&CacheCandidateReadContext<'_>>,
        publication: Option<i64>,
        sample: Option<&readback::Sample>,
    ) -> Result<Option<CacheCandidateRead>, Error> {
        let Some(c) = context else { return Ok(None) };
        let tx = self.write_transaction()?;
        let Some(binding) =
            current_binding(&tx, c)?.filter(|binding| binding.matches_publication(publication))
        else {
            return Ok(None);
        };
        let inserted = tx.execute(
            "INSERT INTO cache_candidate_reads
                 (evidence_id,plan,appointment_id,epoch,author,role,physical_id,session_digest,session_from,grant_id,read_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(evidence_id,plan,appointment_id,epoch,session_digest,session_from,grant_id) DO NOTHING",
            params![
                binding.evidence, binding.plan, c.appointment.appointment_id, c.appointment.epoch,
                c.actor.0, binding.role, c.physical_id, binding.session_digest, c.session_window.from, c.grant_id, c.now,
            ],
        )?;
        let receipt = receipt(&tx, c, &binding, None)?;
        if let (1, Some(receipt), Some(sample)) = (inserted, &receipt, sample) {
            readback::record_on(&tx, c, receipt.id, readback::Kind::Read, sample)?;
        }
        tx.commit()?;
        Ok(receipt.map(|receipt| CacheCandidateRead {
            body: binding.source.body,
            receipt,
        }))
    }

    /// Checks an explicitly returned receipt using current authority and the
    /// contribution author's actual session. Returns provenance without text.
    pub fn cache_candidate_read_proof(
        &self,
        context: Option<&CacheCandidateReadContext<'_>>,
        receipt_id: i64,
    ) -> Result<Option<CacheCandidateReadReceipt>, Error> {
        let Some(c) = context else { return Ok(None) };
        let tx = self.connection.unchecked_transaction()?;
        let Some(binding) = current_binding(&tx, c)? else {
            return Ok(None);
        };
        receipt(&tx, c, &binding, Some(receipt_id))
    }
}

fn receipt(
    db: &Connection,
    c: &CacheCandidateReadContext<'_>,
    binding: &Binding,
    id: Option<i64>,
) -> Result<Option<CacheCandidateReadReceipt>, Error> {
    Ok(db
        .query_row(
            "SELECT id, read_at FROM cache_candidate_reads
         WHERE evidence_id=?1 AND plan=?2 AND appointment_id=?3 AND epoch=?4
           AND author=?5 AND role=?6 AND physical_id=?7 AND session_digest=?8
           AND grant_id=?9 AND session_from=?10 AND read_at<=?11 AND (?12 IS NULL OR id=?12)",
            params![
                binding.evidence,
                binding.plan,
                c.appointment.appointment_id,
                c.appointment.epoch,
                c.actor.0,
                binding.role,
                c.physical_id,
                binding.session_digest,
                c.grant_id,
                c.session_window.from,
                c.now,
                id,
            ],
            |row| {
                Ok(CacheCandidateReadReceipt {
                    id: row.get(0)?,
                    plan: c.plan.clone(),
                    evidence_id: binding.evidence,
                    source_revision: binding.source.version.revision,
                    source_digest: binding.source.version.digest,
                    author: c.actor.0.clone(),
                    role: binding.role.clone(),
                    session_digest: binding.session_digest,
                    read_at: row.get(1)?,
                })
            },
        )
        .optional()?)
}

fn current_binding(
    db: &Connection,
    c: &CacheCandidateReadContext<'_>,
) -> Result<Option<Binding>, Error> {
    if history::is_sealed(db, c.plan)? {
        return Ok(None);
    }
    authorized_binding(db, c)
}

fn unavailable(error: &Error) -> bool {
    matches!(
        error,
        Error::CaseDenied
            | Error::WikiDenied
            | Error::AppointmentUnavailable
            | Error::AppointmentInactive
            | Error::AppointmentScopeMismatch
            | Error::SourceChanged
    )
}

// The seal operation can verify an exact retry without reopening the writer.
fn authorized_binding(
    db: &Connection,
    c: &CacheCandidateReadContext<'_>,
) -> Result<Option<Binding>, Error> {
    match resolve_binding(db, c) {
        Ok(binding) => Ok(Some(binding)),
        Err(error) if unavailable(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

fn valid_plan(plan: &CacheCandidatePlan) -> bool {
    plan.revision > 0
        && plan.seq <= i64::MAX as u64
        && [
            &plan.registration,
            &plan.mac,
            &plan.volume,
            &plan.task,
            &plan.target,
            &plan.fingerprint,
            &plan.event,
            &plan.basis,
        ]
        .iter()
        .all(|part| !part.trim().is_empty())
}

/// A parent may pin a shared source only for a well-formed plan that is not
/// sealed yet. A sealed plan keeps the source it was closed with.
pub(crate) fn plan_open(db: &Connection, plan: &CacheCandidatePlan) -> rusqlite::Result<bool> {
    Ok(valid_plan(plan) && !history::is_sealed(db, plan)?)
}

fn resolve_binding(db: &Connection, c: &CacheCandidateReadContext<'_>) -> Result<Binding, Error> {
    let plan = c.plan;
    if c.device != plan.mac
        || c.session_window.from < 0
        || c.now < c.session_window.from
        || c.now >= c.session_window.until
        || !valid_plan(plan)
        || !crate::team_wire::identifier(c.session)
    {
        return Err(Error::CaseDenied);
    }
    let case = project_memory::project_case(db, c.project, c.now)?;
    if case.target != plan.target {
        return Err(Error::CaseDenied);
    }
    let role = appointment::require_read_propose_role(
        db,
        c.appointment,
        c.actor,
        &case,
        (c.device, c.physical_id),
        c.now,
    )?;
    wiki::require_named_read(db, c.actor, &case.scope, c.grant_id, c.now)?;
    let (evidence, source) = current_project_reference(db, &case, c.now)?;
    if source.version != c.source {
        return Err(Error::SourceChanged);
    }
    Ok(Binding {
        evidence,
        plan: serde_json::to_string(plan).map_err(|_| Error::InvalidTransition)?,
        role,
        session_digest: sha256(c.session.as_bytes()),
        source,
    })
}

pub(crate) fn current_project_reference(
    db: &Connection,
    case: &decision::ActiveCase,
    now: i64,
) -> Result<(i64, ResolvedSource), Error> {
    let Decision::Ready(source) = decision::resolve_source(db, case, now)? else {
        return Err(Error::SourceChanged);
    };
    let evidence = db.query_row(
        "SELECT id FROM project_current WHERE case_id=?1 AND revision=?2 AND digest=?3 AND NOT conflict",
        params![case.scope.case_id, source.version.revision, source.version.digest],
        |row| row.get(0),
    ).optional()?.ok_or(Error::SourceChanged)?;
    Ok((evidence, source))
}

pub(crate) mod consultation;

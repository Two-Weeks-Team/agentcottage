//! Match a pre-close device seal to the planning host's committed ML close.
//! Citations are provenance for opinions, never observations or execution authority.
use super::{
    CacheCandidateOpinion, CacheCandidatePlan, CacheCandidateReadContext, authorized_binding,
    current_project_reference, opinion, receipt, unavailable, valid_plan,
};
#[cfg(unix)]
use crate::SourceVersion;
use crate::{
    AppointmentAuthority, Error, FixtureCaller, Ledger, ProjectScope, appointment, decision,
    project_memory, team_wire::identifier, wiki,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheCandidatePhoneRow {
    pub offer: String,
    pub index: u64,
    pub selection: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheCandidateCloseBinding {
    pub execution: String,
    pub executor: String,
    pub session_digest: [u8; 32],
    pub phone_row: CacheCandidatePhoneRow,
}

/// Projection of a contribution verified in the ML ledger by the trusted
/// local planning host. A user request or unverified JSON is not this proof.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheCandidateMlContribution {
    pub evidence_id: String,
    pub plan: CacheCandidatePlan,
    pub seen_basis: String,
    pub author: String,
    pub role: String,
    pub session_digest: [u8; 32],
    pub value: CacheCandidateOpinion,
    pub at_ms: i64,
}

#[derive(Clone, Copy)]
pub struct CacheCandidateCloseSelection<'a> {
    pub context: &'a CacheCandidateReadContext<'a>,
    pub read_id: i64,
    pub ml: &'a CacheCandidateMlContribution,
}

/// The planning host supplies this only before making its close transaction,
/// with the original writers and the actual selected ML records checked.
#[derive(Clone, Copy)]
pub struct CacheCandidateClosePreparation<'a> {
    pub plan: &'a CacheCandidatePlan,
    pub binding: &'a CacheCandidateCloseBinding,
    pub selections: &'a [CacheCandidateCloseSelection<'a>],
    /// One trusted AC ledger tick for all checks made by this call.
    pub now: i64,
}

/// Obtain from the committed original ML close, including the prebound phone
/// row, after the outer ML transaction commits. Never supply an in-flight
/// close, an inferred timestamp, or a receipt selected after execution.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheCandidateCommittedClose {
    pub id: String,
    pub plan: CacheCandidatePlan,
    pub binding: CacheCandidateCloseBinding,
    pub evidence_ids: Vec<String>,
    pub closed_at_ms: i64,
}

/// The trusted parent's exact shared source for a close confirmation.
#[derive(Clone, Copy)]
pub struct CacheCandidateClosePublication<'a> {
    pub owner: &'a FixtureCaller,
    pub project: &'a ProjectScope,
    pub evidence_id: i64,
    pub now: i64,
}

#[cfg(unix)]
pub(crate) enum CloseSource {
    Version(SourceVersion),
    Publication(i64),
}

/// An exact target and live enrollment asserted over the trusted parent pipe.
#[cfg(unix)]
pub(crate) struct CloseScope<'a> {
    pub(crate) owner: &'a FixtureCaller,
    pub(crate) project: &'a ProjectScope,
    pub(crate) registration: &'a str,
    pub(crate) device: &'a str,
    pub(crate) physical_id: &'a str,
    pub(crate) now: i64,
}

#[cfg(unix)]
impl CloseScope<'_> {
    fn case(
        &self,
        db: &Connection,
        close: &CacheCandidateCommittedClose,
        seal: &Seal,
    ) -> Result<decision::ActiveCase, Error> {
        if self.registration != close.plan.registration
            || self.device != close.plan.mac
            || self.now < seal.prepared_at
        {
            return Err(Error::CaseDenied);
        }
        let case = project_memory::project_case(db, self.project, self.now)?;
        decision::require_owner(&case, self.owner)?;
        if case.target != close.plan.target {
            return Err(Error::CaseDenied);
        }
        Ok(case)
    }
}

/// Current host authorization for reusing specific authors in the next
/// active task. A past author session is neither needed nor renewed here.
#[derive(Clone, Copy)]
pub struct CacheCandidateHistoryContext<'a> {
    pub owner: &'a FixtureCaller,
    pub origin_project: &'a ProjectScope,
    pub next_plan: &'a CacheCandidatePlan,
    pub next_project: &'a ProjectScope,
    pub physical_id: &'a str,
    pub reusable_authors: &'a [&'a str],
    pub now: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CacheCandidateCitation {
    pub close_id: String,
    pub mac: String,
    pub event: String,
    pub revision: i64,
    pub author: String,
    pub role: String,
    pub read_id: i64,
    pub ml_evidence_id: String,
}

pub(super) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    super::consultation::install(tx)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cache_candidate_close_seals (
             event TEXT PRIMARY KEY NOT NULL,
             mac TEXT NOT NULL,
             registration TEXT NOT NULL,
             task TEXT NOT NULL,
             revision INTEGER NOT NULL,
             execution TEXT NOT NULL,
             offer TEXT NOT NULL UNIQUE,
             plan TEXT NOT NULL,
             binding TEXT NOT NULL,
             prepared_at INTEGER NOT NULL CHECK(prepared_at>=0),
             close_id TEXT UNIQUE,
             closed_at_ms INTEGER CHECK(closed_at_ms>=0),
             CHECK((close_id IS NULL) = (closed_at_ms IS NULL)),
             UNIQUE(mac,registration,task,revision),
             UNIQUE(mac,execution)
         );
         CREATE TABLE IF NOT EXISTS cache_candidate_close_links (
             event TEXT NOT NULL REFERENCES cache_candidate_close_seals(event),
             read_id INTEGER NOT NULL UNIQUE REFERENCES cache_candidate_opinions(read_id),
             ml_evidence_id TEXT NOT NULL UNIQUE,
             ml_at_ms INTEGER NOT NULL CHECK(ml_at_ms>=0),
             PRIMARY KEY(event,read_id)
         );",
    )
}

pub(super) fn is_sealed(db: &Connection, plan: &CacheCandidatePlan) -> rusqlite::Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM cache_candidate_close_seals
           WHERE event=?1 OR (mac,registration,task,revision)=(?2,?3,?4,?5))",
        params![
            plan.event,
            plan.mac,
            plan.registration,
            plan.task,
            plan.revision
        ],
        |row| row.get(0),
    )
}

struct Seal {
    plan: String,
    binding: String,
    prepared_at: i64,
    close_id: Option<String>,
    closed_at_ms: Option<i64>,
}

fn load_seal(db: &Connection, event: &str) -> rusqlite::Result<Option<Seal>> {
    db.query_row(
        "SELECT plan,binding,prepared_at,close_id,closed_at_ms
         FROM cache_candidate_close_seals WHERE event=?1",
        [event],
        |r| {
            Ok(Seal {
                plan: r.get(0)?,
                binding: r.get(1)?,
                prepared_at: r.get(2)?,
                close_id: r.get(3)?,
                closed_at_ms: r.get(4)?,
            })
        },
    )
    .optional()
}

#[derive(PartialEq, Eq)]
struct Link {
    read_id: i64,
    ml_id: String,
    ml_at_ms: i64,
}

fn load_links(db: &Connection, event: &str) -> rusqlite::Result<Vec<Link>> {
    db.prepare(
        "SELECT read_id,ml_evidence_id,ml_at_ms FROM cache_candidate_close_links
                WHERE event=?1 ORDER BY ml_evidence_id",
    )?
    .query_map([event], |r| {
        Ok(Link {
            read_id: r.get(0)?,
            ml_id: r.get(1)?,
            ml_at_ms: r.get(2)?,
        })
    })?
    .collect()
}

fn encode<T: Serialize>(value: &T) -> Result<String, Error> {
    serde_json::to_string(value).map_err(|_| Error::InvalidTransition)
}

fn prepared_links(
    db: &Connection,
    input: &CacheCandidateClosePreparation<'_>,
    publication: Option<i64>,
) -> Result<Option<Vec<Link>>, Error> {
    let mut links = Vec::new();
    let mut prior = Vec::new();
    for pick in input.selections {
        let c = pick.context;
        if c.plan != input.plan || c.now != input.now || pick.ml.plan != *input.plan {
            return Ok(None);
        }
        let Some(binding) =
            authorized_binding(db, c)?.filter(|binding| binding.matches_publication(publication))
        else {
            return Ok(None);
        };
        let Some(read) = receipt(db, c, &binding, Some(pick.read_id))? else {
            return Ok(None);
        };
        let Some(opinion) = opinion::load_for_read(db, read, c.now)? else {
            return Ok(None);
        };
        let read = &opinion.read;
        let ml = pick.ml;
        let role = if read.role == "researcher" {
            "owner"
        } else {
            "advisor"
        };
        if ml.seen_basis != input.plan.basis
            || ml.author != read.author
            || ml.role != role
            || ml.session_digest != read.session_digest
            || ml.value != opinion.value
            || ml.at_ms < 0
            || !identifier(&ml.evidence_id)
        {
            return Ok(None);
        }
        if prior
            .iter()
            .any(|other: &super::CacheCandidateOpinionReceipt| {
                other.read.role == read.role
                    || other.read.author == read.author
                    || other.read.session_digest == read.session_digest
                    || other.read.evidence_id != read.evidence_id
            })
        {
            return Ok(None);
        }
        links.push(Link {
            read_id: read.id,
            ml_id: ml.evidence_id.clone(),
            ml_at_ms: ml.at_ms,
        });
        prior.push(opinion);
    }
    links.sort_by(|a, b| a.ml_id.cmp(&b.ml_id));
    if !prior
        .iter()
        .any(|opinion| opinion.read.role == "researcher")
        || (links.len() == 2 && links[0].ml_id == links[1].ml_id)
    {
        return Ok(None);
    }
    Ok(Some(links))
}

fn exact_close(
    db: &Connection,
    close: &CacheCandidateCommittedClose,
) -> Result<Option<Seal>, Error> {
    let Some(seal) = load_seal(db, &close.plan.event)? else {
        return Ok(None);
    };
    if !identifier(&close.id)
        || close.closed_at_ms < 0
        || seal.plan != encode(&close.plan)?
        || seal.binding != encode(&close.binding)?
    {
        return Ok(None);
    }
    let links = load_links(db, &close.plan.event)?;
    let mut supplied = close.evidence_ids.clone();
    supplied.sort();
    Ok((!links.is_empty()
        && links.iter().all(|link| link.ml_at_ms <= close.closed_at_ms)
        && links.iter().map(|link| &link.ml_id).eq(supplied.iter()))
    .then_some(seal))
}

// Every selected read in the seal must name one publication, and the
// private parent must be on the same physical device as those reads.
fn sealed_publication(
    db: &Connection,
    close: &CacheCandidateCommittedClose,
    physical_id: Option<&str>,
) -> rusqlite::Result<Option<i64>> {
    db.query_row(
        "SELECT MIN(r.evidence_id)
           FROM cache_candidate_close_links l
           LEFT JOIN cache_candidate_reads r ON r.id=l.read_id
          WHERE l.event=?1
         HAVING count(*)>0 AND count(*)=count(r.id)
            AND MIN(r.evidence_id)=MAX(r.evidence_id)
            AND (?2 IS NULL OR (MIN(r.physical_id)=?2 AND MAX(r.physical_id)=?2))",
        params![close.plan.event, physical_id],
        |row| row.get(0),
    )
    .optional()
}

/// A historical acknowledgment carries no current close, contribution or
/// execution authority. The caller holds a read-only snapshot.
#[cfg(unix)]
pub(crate) fn close_receipt_on(
    db: &Connection,
    close: &CacheCandidateCommittedClose,
    scope: &CloseScope<'_>,
    original_publication: i64,
) -> Result<bool, Error> {
    let Some(seal) = exact_close(db, close)? else {
        return Ok(false);
    };
    let case = scope.case(db, close, &seal)?;
    if seal.close_id.as_deref() != Some(close.id.as_str())
        || seal.closed_at_ms != Some(close.closed_at_ms)
        || sealed_publication(db, close, Some(scope.physical_id))? != Some(original_publication)
    {
        return Ok(false);
    }
    project_memory::historical_publication_available(db, &case, original_publication, scope.now)
}

impl Ledger {
    /// Freeze exactly the selected, already recorded opinions before the ML
    /// transaction. This fence never opens a sealed plan again, including
    /// when the ML close is interrupted. It grants no permission to execute.
    pub fn prepare_cache_candidate_close(
        &mut self,
        input: Option<&CacheCandidateClosePreparation<'_>>,
    ) -> Result<bool, Error> {
        self.prepare_cache_candidate_close_for_publication(input, None)
    }

    pub fn prepare_cache_candidate_close_for_publication(
        &mut self,
        input: Option<&CacheCandidateClosePreparation<'_>>,
        publication: Option<i64>,
    ) -> Result<bool, Error> {
        let Some(input) = input else { return Ok(false) };
        let p = input.plan;
        let b = input.binding;
        let row = &b.phone_row;
        if !valid_plan(p)
            || input.now < 0
            || !(1..=2).contains(&input.selections.len())
            || ![&b.execution, &b.executor, &row.offer]
                .iter()
                .all(|value| identifier(value))
            || row.index > i64::MAX as u64
            || row.selection.len() != 64
            || !row
                .selection
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Ok(false);
        }
        let tx = self.write_transaction()?;
        let Some(links) = prepared_links(&tx, input, publication)? else {
            return Ok(false);
        };
        let plan = encode(p)?;
        let binding = encode(b)?;
        if let Some(old) = load_seal(&tx, &p.event)? {
            return Ok(old.close_id.is_none()
                && input.now >= old.prepared_at
                && old.plan == plan
                && old.binding == binding
                && load_links(&tx, &p.event)? == links);
        }
        let changed = tx.execute(
            "INSERT INTO cache_candidate_close_seals
             (event,mac,registration,task,revision,execution,offer,plan,binding,prepared_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) ON CONFLICT DO NOTHING",
            params![
                p.event,
                p.mac,
                p.registration,
                p.task,
                p.revision,
                b.execution,
                row.offer,
                plan,
                binding,
                input.now
            ],
        )?;
        if changed == 0 {
            return Ok(false);
        }
        for link in links {
            if tx.execute(
                "INSERT INTO cache_candidate_close_links(event,read_id,ml_evidence_id,ml_at_ms)
                 VALUES (?1,?2,?3,?4) ON CONFLICT DO NOTHING",
                params![p.event, link.read_id, link.ml_id, link.ml_at_ms],
            )? != 1
            {
                return Ok(false);
            }
        }
        tx.commit()?;
        Ok(true)
    }

    /// Bind the independently verified committed ML close to a pre-existing
    /// device seal. Missing or rolled-back ML closure leaves the seal pending.
    pub fn confirm_cache_candidate_close(
        &mut self,
        close: Option<&CacheCandidateCommittedClose>,
    ) -> Result<bool, Error> {
        self.confirm_cache_candidate_close_for_publication(close, None)
    }

    pub fn confirm_cache_candidate_close_for_publication(
        &mut self,
        close: Option<&CacheCandidateCommittedClose>,
        publication: Option<CacheCandidateClosePublication<'_>>,
    ) -> Result<bool, Error> {
        self.confirm_close_on(close, |db, close, _| {
            let Some(sealed) = sealed_publication(db, close, None)? else {
                return Ok(false);
            };
            let Some(publication) = publication else {
                // The legacy trusted Rust call has no current clock or
                // enrollment. It still cannot confirm a replaced publication.
                return Ok(db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM project_current WHERE id=?1 AND NOT conflict)",
                    [sealed],
                    |row| row.get(0),
                )?);
            };
            let case = project_memory::project_case(db, publication.project, publication.now)?;
            decision::require_owner(&case, publication.owner)?;
            let (current, _) = current_project_reference(db, &case, publication.now)?;
            Ok(current == sealed
                && current == publication.evidence_id
                && case.target == close.plan.target)
        })
    }

    #[cfg(unix)]
    pub(crate) fn confirm_close_in_scope(
        &mut self,
        close: &CacheCandidateCommittedClose,
        scope: &CloseScope<'_>,
        claim: CloseSource,
    ) -> Result<bool, Error> {
        self.confirm_close_on(Some(close), |db, close, seal| {
            let case = scope.case(db, close, seal)?;
            let (current, source) = current_project_reference(db, &case, scope.now)?;
            let matches = match claim {
                CloseSource::Version(version) => version == source.version,
                CloseSource::Publication(id) => id == current,
            };
            Ok(matches && sealed_publication(db, close, Some(scope.physical_id))? == Some(current))
        })
    }

    fn confirm_close_on(
        &mut self,
        close: Option<&CacheCandidateCommittedClose>,
        verify: impl FnOnce(&Connection, &CacheCandidateCommittedClose, &Seal) -> Result<bool, Error>,
    ) -> Result<bool, Error> {
        let Some(close) = close else { return Ok(false) };
        let tx = self.write_transaction()?;
        let Some(seal) = exact_close(&tx, close)? else {
            return Ok(false);
        };
        match verify(&tx, close, &seal) {
            Ok(true) => {}
            Ok(false) => return Ok(false),
            Err(error) if unavailable(&error) => return Ok(false),
            Err(error) => return Err(error),
        }
        if let Some(id) = seal.close_id {
            return Ok(id == close.id && seal.closed_at_ms == Some(close.closed_at_ms));
        }
        let changed = tx.execute(
            "UPDATE cache_candidate_close_seals SET close_id=?2,closed_at_ms=?3 WHERE event=?1
             AND NOT EXISTS (SELECT 1 FROM cache_candidate_close_seals WHERE close_id=?2)",
            params![close.plan.event, close.id, close.closed_at_ms],
        )?;
        tx.commit()?;
        Ok(changed == 1)
    }

    /// A compatibility list for display. Both an unconfirmed request and a
    /// confirmed request with no citable contributors produce an empty list.
    /// Use [Self::cache_candidate_citation_set] for planning decisions.
    pub fn cache_candidate_citations(
        &self,
        current: Option<&CacheCandidateHistoryContext<'_>>,
        close: Option<&CacheCandidateCommittedClose>,
    ) -> Result<Vec<CacheCandidateCitation>, Error> {
        Ok(self
            .cache_candidate_citation_set(current, close)?
            .unwrap_or_default())
    }

    /// Resolve canonical, currently authorized references for the next plan.
    ///
    /// `Ok(None)` means the close, next plan, scope, or current source could
    /// not be confirmed. A replacement of the sealed origin publication
    /// holds even if the bytes match. `Ok(Some(vec![]))` is a confirmed
    /// result with no currently citable contributors.
    ///
    /// The context provides no earlier publication ID for the next plan.
    /// This lookup verifies the next case's current publication at `now`.
    /// The parent bridge also compares both publications to the source claims
    /// supplied with its request, using the same read snapshot.
    ///
    /// Before using a reference in an experience-based assignment, the
    /// planning host also verifies the separate result and observation.
    pub fn cache_candidate_citation_set(
        &self,
        current: Option<&CacheCandidateHistoryContext<'_>>,
        close: Option<&CacheCandidateCommittedClose>,
    ) -> Result<Option<Vec<CacheCandidateCitation>>, Error> {
        let (Some(current), Some(close)) = (current, close) else {
            return Ok(None);
        };
        let tx = self.connection.unchecked_transaction()?;
        citation_set_on(&tx, current, close)
    }
}

/// The same answer on a caller's snapshot, so a parent check of the
/// requested sources and the lookup see one ledger state.
pub(crate) fn citation_set_on(
    db: &Connection,
    current: &CacheCandidateHistoryContext<'_>,
    close: &CacheCandidateCommittedClose,
) -> Result<Option<Vec<CacheCandidateCitation>>, Error> {
    match citations(db, current, close) {
        Err(error) if unavailable(&error) => Ok(None),
        result => result,
    }
}

fn citations(
    db: &Connection,
    current: &CacheCandidateHistoryContext<'_>,
    close: &CacheCandidateCommittedClose,
) -> Result<Option<Vec<CacheCandidateCitation>>, Error> {
    let prior = &close.plan;
    let next = current.next_plan;
    let now = current.now;
    if !valid_plan(next)
        || next.event == prior.event
        || next.task == prior.task
        || next.registration != prior.registration
        || next.mac != prior.mac
        || current.origin_project.project_id != current.next_project.project_id
        || current.origin_project.room_id != current.next_project.room_id
        || current.origin_project.wiki.purpose != current.next_project.wiki.purpose
        || is_sealed(db, next)?
    {
        return Ok(None);
    }
    let Some(seal) = exact_close(db, close)? else {
        return Ok(None);
    };
    if seal.close_id.as_deref() != Some(close.id.as_str())
        || seal.closed_at_ms != Some(close.closed_at_ms)
        || now < seal.prepared_at
    {
        return Ok(None);
    }
    let origin = project_memory::project_case(db, current.origin_project, now)?;
    let following = project_memory::project_case(db, current.next_project, now)?;
    if origin.scope.case_id == following.scope.case_id
        || origin.target != prior.target
        || following.target != next.target
    {
        return Ok(None);
    }
    decision::require_owner(&origin, current.owner)?;
    decision::require_owner(&following, current.owner)?;
    current_project_reference(db, &following, now)?;
    let (evidence, _) = current_project_reference(db, &origin, now)?;
    // Every sealed read must belong to the current publication. Otherwise
    // the source was replaced after the close (even with identical bytes)
    // and the sealed contributions cannot be confirmed, let alone counted
    // as "none".
    let (sealed, current_reads): (i64, i64) = db.query_row(
        "SELECT count(*), coalesce(sum(r.evidence_id=?2),0)
         FROM cache_candidate_close_links l
         JOIN cache_candidate_reads r ON r.id=l.read_id
         WHERE l.event=?1",
        params![prior.event, evidence],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if sealed != current_reads {
        return Ok(None);
    }

    let mut query = db.prepare(
        "SELECT r.id,r.author,r.role,r.physical_id,r.appointment_id,r.epoch,r.grant_id,l.ml_evidence_id
         FROM cache_candidate_close_links l
         JOIN cache_candidate_reads r ON r.id=l.read_id
         WHERE l.event=?1 AND r.evidence_id=?2 ORDER BY r.role",
    )?;
    let mut rows = query.query(params![prior.event, evidence])?;
    let mut result = Vec::new();
    while let Some(r) = rows.next()? {
        let author: String = r.get(1)?;
        let role: String = r.get(2)?;
        let physical: String = r.get(3)?;
        if physical != current.physical_id || !current.reusable_authors.contains(&author.as_str()) {
            continue;
        }
        let authority = AppointmentAuthority {
            appointment_id: r.get(4)?,
            epoch: r.get(5)?,
        };
        let actor = FixtureCaller::from_trusted_adapter(&author);
        let grant: String = r.get(6)?;
        let live = appointment::require_read_propose_role(
            db,
            &authority,
            &actor,
            &origin,
            (&prior.mac, &physical),
            now,
        )
        .and_then(|current_role| {
            if current_role != role {
                return Err(Error::AppointmentScopeMismatch);
            }
            wiki::require_named_read(db, &actor, &origin.scope, &grant, now)
        });
        match live {
            Ok(()) => result.push(CacheCandidateCitation {
                close_id: close.id.clone(),
                mac: prior.mac.clone(),
                event: prior.event.clone(),
                revision: prior.revision,
                author,
                role,
                read_id: r.get(0)?,
                ml_evidence_id: r.get(7)?,
            }),
            Err(error) if unavailable(&error) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(Some(result))
}

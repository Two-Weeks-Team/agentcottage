use super::{CacheCandidatePlan, current_project_reference, history, valid_plan};
use crate::{
    AppointmentAuthority, CaseSpec, Error, FixtureCaller, Ledger, ProjectScope, SourceObservation,
    SourceVersion, Window, appointment, decision, project_memory, sha256, team_wire, wiki,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Serialize;
use serde_json::json;
use std::num::NonZeroU64;

/// The trusted local parent has already authenticated this enrollment and its
/// consent. This type is deliberately unavailable to deserialized wire input.
#[derive(Serialize)]
pub struct CacheSetupEnrollment<'a> {
    pub id: &'a str,
    pub owner: &'a str,
    pub device: &'a str,
    pub physical_id: &'a str,
    pub registration_generation: NonZeroU64,
    pub consent_generation: NonZeroU64,
    pub registration_window: Window,
    pub consent_window: Window,
}

pub struct CacheSetupReader<'a> {
    pub actor: &'a FixtureCaller,
    pub appointment: &'a AppointmentAuthority,
    pub read_grant: &'a str,
}

/// Inputs independently checked by the owner and publisher adapters. The case
/// id is allocated once to this plan by the owner and kept across retries.
pub struct CacheCandidateSetup<'a> {
    pub enrollment: &'a CacheSetupEnrollment<'a>,
    pub project: &'a ProjectScope,
    pub case: &'a CaseSpec,
    pub plan: &'a CacheCandidatePlan,
    pub observation: &'a SourceObservation,
    pub owner_read_grant: &'a str,
    pub researcher: CacheSetupReader<'a>,
    pub reviewer: CacheSetupReader<'a>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheCandidateSetupReceipt {
    pub evidence_id: i64,
    pub version: SourceVersion,
    pub created: bool,
}

impl Ledger {
    /// Check the named inputs for a new case on the caller's read-only ledger.
    /// Preparation still checks the same authorities in its write transaction.
    #[cfg(unix)]
    pub(crate) fn check_cache_candidate_inputs(
        &self,
        owner: &FixtureCaller,
        publisher: &FixtureCaller,
        setup: &CacheCandidateSetup<'_>,
        now: i64,
    ) -> Result<(), Error> {
        setup.verify_input(owner, publisher, now)?;
        let tx = self.connection.unchecked_transaction()?;
        require_readback_schema(&tx)?;
        let case_exists: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM decision_cases WHERE id=?1)",
            [&setup.case.scope.case_id],
            |row| row.get(0),
        )?;
        if case_exists {
            return Err(Error::CaseExists);
        }
        let prospective = decision::ActiveCase {
            owner: owner.clone(),
            scope: setup.case.scope.clone(),
            target: setup.case.target.clone(),
            max_source_age: setup.case.max_source_age,
        };
        setup.require_named_inputs(&tx, owner, &prospective, now)
    }

    /// Read the receipt for an already recorded preparation in one snapshot.
    /// The parent supplies current authority and the original preparation.
    #[cfg(unix)]
    pub(crate) fn cache_candidate_prepare_receipt(
        &self,
        owner: &FixtureCaller,
        publisher: &FixtureCaller,
        setup: &CacheCandidateSetup<'_>,
        now: i64,
    ) -> Result<CacheCandidateSetupReceipt, Error> {
        setup.verify_input(owner, publisher, now)?;
        let tx = self.connection.unchecked_transaction()?;
        require_readback_schema(&tx)?;
        let binding = setup.binding(owner, publisher);
        let evidence_id = existing_publication(&tx, &setup.project.wiki.case_id, &binding)?
            .ok_or(Error::CaseDenied)?;
        let case = project_memory::project_case(&tx, setup.project, now)?;
        setup.require_named_inputs(&tx, owner, &case, now)?;
        if history::is_sealed(&tx, setup.plan)? {
            return Err(Error::CaseDenied);
        }
        let version = current_publication_version(&tx, &case, evidence_id, now)?;
        Ok(CacheCandidateSetupReceipt {
            evidence_id,
            version,
            created: false,
        })
    }

    /// Register and publish one investigation atomically on the local owner
    /// boundary. This uses existing grants and appointments. An identical
    /// retry must still pass the current gates and resolve the original id.
    /// The trusted service serializes its consent changes with this operation.
    pub fn setup_cache_candidate(
        &mut self,
        owner: &FixtureCaller,
        publisher: &FixtureCaller,
        setup: &CacheCandidateSetup<'_>,
        clock: impl FnOnce() -> i64,
    ) -> Result<CacheCandidateSetupReceipt, Error> {
        let tx = self.write_transaction()?;
        let now = clock();
        setup.verify_input(owner, publisher, now)?;
        let case_id = &setup.project.wiki.case_id;
        let binding = setup.binding(owner, publisher);
        let existing = existing_publication(&tx, case_id, &binding)?;
        if existing.is_none() {
            Self::create_case_on(&tx, owner, setup.case)?;
            Self::bind_case_on(&tx, owner, setup.project, now)?;
        }
        let case = project_memory::project_case(&tx, setup.project, now)?;
        setup.require_named_inputs(&tx, owner, &case, now)?;
        ensure_c5_schema(&tx)?;
        if history::is_sealed(&tx, setup.plan)? {
            return Err(Error::CaseDenied);
        }

        let publication = if let Some(evidence_id) = existing {
            evidence_id
        } else {
            decision::record_source_in(&tx, publisher, setup.observation)?;
            Self::publish_reference_on(&tx, publisher, setup.project, setup.observation, None, now)?
        };
        let version = current_publication_version(&tx, &case, publication, now)?;
        let created = existing.is_none();
        if created {
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS cache_candidate_setups (
                    case_id TEXT PRIMARY KEY NOT NULL REFERENCES project_cases(case_id),
                    binding BLOB NOT NULL CHECK(length(binding)=32),
                    evidence_id INTEGER NOT NULL REFERENCES project_evidence(id)
                );",
            )?;
            tx.execute(
                "INSERT INTO cache_candidate_setups(case_id,binding,evidence_id) VALUES(?1,?2,?3)",
                params![case_id, binding.as_slice(), publication],
            )?;
            crate::install_table_write_fences(&tx, Some("cache_candidate_setups"))?;
        }
        tx.commit()?;
        Ok(CacheCandidateSetupReceipt {
            evidence_id: publication,
            version,
            created,
        })
    }
}

#[cfg(unix)]
fn require_readback_schema(db: &Connection) -> Result<(), Error> {
    let version: i64 = db.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if !(crate::TEAM_SCHEMA_VERSION..=crate::ACCEPTED_HANDOFF_SCHEMA_VERSION).contains(&version) {
        return Err(Error::UnsupportedSchema(version));
    }
    Ok(())
}

fn existing_publication(
    db: &Connection,
    case_id: &str,
    binding: &[u8; 32],
) -> Result<Option<i64>, Error> {
    if !db.table_exists(None, "cache_candidate_setups")? {
        return Ok(None);
    }
    let saved: Option<([u8; 32], i64)> = db
        .query_row(
            "SELECT binding,evidence_id FROM cache_candidate_setups WHERE case_id=?1",
            [case_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    match saved {
        Some((original, evidence_id)) if &original == binding => Ok(Some(evidence_id)),
        Some(_) => Err(Error::RequestConflict),
        None => Ok(None),
    }
}

fn current_publication_version(
    db: &Connection,
    case: &decision::ActiveCase,
    evidence_id: i64,
    now: i64,
) -> Result<SourceVersion, Error> {
    let (current, source) = current_project_reference(db, case, now)?;
    if current != evidence_id {
        return Err(Error::SourceChanged);
    }
    Ok(source.version)
}

const C5_TABLES: [&str; 5] = [
    "cache_candidate_reads",
    "cache_candidate_opinions",
    "cache_candidate_consultations",
    "cache_candidate_close_seals",
    "cache_candidate_close_links",
];

fn ensure_c5_schema(tx: &Transaction<'_>) -> Result<(), Error> {
    let mut installed = 0;
    for table in C5_TABLES {
        installed += usize::from(tx.table_exists(None, table)?);
    }
    if installed == C5_TABLES.len() {
        return Ok(());
    }
    // An enrolled ledger that predates C5 has none of these tables. A
    // partial C5 schema may have lost history, including an earlier seal.
    if installed != 0 || tx.table_exists(None, "cache_candidate_setups")? {
        return Err(Error::CaseDenied);
    }
    super::install(tx)?;
    for table in C5_TABLES {
        crate::install_table_write_fences(tx, Some(table))?;
    }
    Ok(())
}

impl CacheCandidateSetup<'_> {
    fn require_named_inputs(
        &self,
        db: &Connection,
        owner: &FixtureCaller,
        case: &decision::ActiveCase,
        now: i64,
    ) -> Result<(), Error> {
        decision::require_owner(case, owner)?;
        wiki::require_named_read(db, owner, &case.scope, self.owner_read_grant, now)?;
        for (role, reader) in [
            ("researcher", &self.researcher),
            ("reviewer", &self.reviewer),
        ] {
            let actual = appointment::require_read_propose_role(
                db,
                reader.appointment,
                reader.actor,
                case,
                (self.enrollment.device, self.enrollment.physical_id),
                now,
            )?;
            if actual != role {
                return Err(Error::AppointmentScopeMismatch);
            }
            wiki::require_named_read(db, reader.actor, &case.scope, reader.read_grant, now)?;
        }
        Ok(())
    }

    fn verify_input(
        &self,
        owner: &FixtureCaller,
        publisher: &FixtureCaller,
        now: i64,
    ) -> Result<(), Error> {
        let enrollment = self.enrollment;
        let registration = format!(
            "{}.{}.{}.{}",
            enrollment.id,
            enrollment.registration_generation,
            enrollment.consent_generation,
            enrollment.consent_window.from
        );
        if enrollment.owner != owner.0
            || enrollment.device != self.plan.mac
            || registration != self.plan.registration
            || enrollment.registration_window.from < 0
            || enrollment.registration_window.from > enrollment.consent_window.from
            || enrollment.consent_window.from > now
            || now
                >= enrollment
                    .registration_window
                    .until
                    .min(enrollment.consent_window.until)
            || self.case.scope != self.project.wiki
            || self.case.target != self.plan.target
            || !valid_plan(self.plan)
            || self.researcher.actor.0 == self.reviewer.actor.0
            || ![
                enrollment.id,
                enrollment.owner,
                enrollment.device,
                enrollment.physical_id,
            ]
            .into_iter()
            .all(team_wire::identifier)
        {
            return Err(Error::CaseDenied);
        }
        if publisher.0 != self.project.wiki.owner
            || self.observation.document != self.project.wiki.document
        {
            return Err(Error::WikiDenied);
        }
        Ok(())
    }

    fn binding(&self, owner: &FixtureCaller, publisher: &FixtureCaller) -> [u8; 32] {
        let scope = &self.project.wiki;
        let observation = self.observation;
        let member = |reader: &CacheSetupReader<'_>| {
            json!([reader.actor.0, reader.appointment, reader.read_grant])
        };
        sha256(json!({
            "owner":owner.0, "publisher":publisher.0, "enrollment":self.enrollment,
            "project":[self.project.project_id,self.project.room_id,scope.owner,scope.document,scope.case_id,scope.purpose],
            "plan":self.plan, "case_window":self.case.window, "max_source_age":self.case.max_source_age,
            "observation":[observation.document,observation.revision,observation.observed_at,observation.effective,observation.body],
            "owner_read_grant":self.owner_read_grant, "researcher":member(&self.researcher), "reviewer":member(&self.reviewer),
        }).to_string().as_bytes())
    }
}

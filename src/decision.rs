use crate::{
    Error, FixtureCaller, Ledger, WikiOperation, WikiScope, Window, appointment, attention, sha256,
    wiki,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

#[derive(Debug, Clone)]
pub struct CaseSpec {
    pub scope: WikiScope,
    /// The canonical target ID for this case, supplied by the local authority.
    pub target: String,
    pub window: Window,
    /// Maximum source observation age in ticks of the trusted clock.
    pub max_source_age: i64,
}

#[derive(Debug, Clone)]
pub struct SourceObservation {
    pub document: String,
    pub revision: i64,
    pub observed_at: i64,
    pub effective: Window,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceVersion {
    pub revision: i64,
    pub digest: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedSource {
    pub version: SourceVersion,
    pub body: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HoldReason {
    #[error("no effective governing source observation")]
    MissingSource,
    #[error("the governing source requires a fresh observation")]
    StaleSource,
    #[error("the governing source has conflicting replies at the same revision")]
    ConflictingSource,
    #[error("the case has unresolved decision-relevant questions")]
    AttentionPending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Ready(ResolvedSource),
    Hold(HoldReason),
}

#[derive(Debug, Clone)]
pub struct CaseStartGrant {
    pub id: String,
    pub case_id: String,
    pub principal: String,
    pub window: Window,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetSnapshot {
    pub id: String,
    pub digest: [u8; 32],
}

#[derive(Debug, Clone)]
pub struct CaseApproval {
    pub id: String,
    pub case_id: String,
    pub grant_id: String,
    pub source: SourceVersion,
    pub target: TargetSnapshot,
}

impl Ledger {
    /// Creates a case owned by the principal asserted by the trusted adapter.
    pub fn create_case(&self, owner: &FixtureCaller, case: &CaseSpec) -> Result<(), Error> {
        Self::create_case_on(&self.connection, owner, case)
    }

    pub(crate) fn create_case_on(
        db: &Connection,
        owner: &FixtureCaller,
        case: &CaseSpec,
    ) -> Result<(), Error> {
        let inserted = db.execute(
            "INSERT INTO decision_cases
                (id, owner, source_owner, source_document, purpose, target, valid_from,
                 valid_until, max_source_age)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT (id) DO NOTHING",
            params![
                case.scope.case_id,
                owner.0,
                case.scope.owner,
                case.scope.document,
                case.scope.purpose,
                case.target,
                case.window.from,
                case.window.until,
                case.max_source_age,
            ],
        )?;
        if inserted == 0 {
            return Err(Error::CaseExists);
        }
        Ok(())
    }

    /// Records evidence under the source owner's identity supplied by the trusted adapter.
    pub fn record_source(
        &self,
        source_owner: &FixtureCaller,
        observation: &SourceObservation,
    ) -> Result<(), Error> {
        record_source_in(&self.connection, source_owner, observation)
    }

    pub fn resolve_case(
        &self,
        owner: &FixtureCaller,
        case_id: &str,
        now: i64,
    ) -> Result<Decision, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let case = active_case(&tx, case_id, now)?;
        require_owner(&case, owner)?;
        if !attention::case_attention_ready(&tx, &case, now)? {
            return Ok(Decision::Hold(HoldReason::AttentionPending));
        }
        resolve_source(&tx, &case, now)
    }

    pub fn grant_case_start(
        &self,
        owner: &FixtureCaller,
        grant: &CaseStartGrant,
    ) -> Result<(), Error> {
        record_start_grant(&self.connection, owner, grant)
    }

    pub fn revoke_case_start(&self, owner: &FixtureCaller, grant_id: &str) -> Result<(), Error> {
        let changed = self.connection.execute(
            "UPDATE case_start_grants SET revoked = 1
             WHERE id = ?1 AND case_id IN (SELECT id FROM decision_cases WHERE owner = ?2)",
            params![grant_id, owner.0],
        )?;
        if changed == 0 {
            return Err(Error::CaseGrantDenied);
        }
        Ok(())
    }

    /// Records the exact source and target the owner reviewed and the grant they approved.
    pub fn approve_case_action(
        &mut self,
        owner: &FixtureCaller,
        request: &CaseApproval,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        record_approval(&tx, owner, request, now)?;
        tx.commit()?;
        Ok(())
    }

    /// Checks start eligibility in one authority snapshot. The trusted adapter supplies
    /// the current target ID and digest. This check does not consume a start or run an effect.
    pub fn check_case_start(
        &self,
        executor: &FixtureCaller,
        case_id: &str,
        approval_id: &str,
        current_target: &TargetSnapshot,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.connection.unchecked_transaction()?;
        verify_case_start(&tx, executor, case_id, approval_id, current_target, now)
    }
}

pub(crate) fn record_approval(
    connection: &Transaction<'_>,
    owner: &FixtureCaller,
    request: &CaseApproval,
    now: i64,
) -> Result<(), Error> {
    let case = active_case(connection, &request.case_id, now)?;
    require_owner(&case, owner)?;
    require_start_grant(connection, &request.case_id, &request.grant_id, None, now)?;
    if case.target != request.target.id {
        return Err(Error::TargetChanged);
    }
    require_source_version(connection, &case, request.source, now)?;
    let inserted = connection.execute(
        "INSERT INTO case_approvals
                (id, case_id, grant_id, source_revision, source_digest, target_digest, approved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (id) DO NOTHING",
        params![
            request.id,
            request.case_id,
            request.grant_id,
            request.source.revision,
            request.source.digest,
            request.target.digest,
            now,
        ],
    )?;
    if inserted == 0 {
        return Err(Error::CaseApprovalExists);
    }
    // A later grant for the same document is not authority for this share.
    connection.execute(
        "DELETE FROM wiki_approval_reads WHERE approval_id=?1
        AND EXISTS(SELECT 1 FROM project_cases WHERE case_id=?2)
        AND grant_id NOT IN (SELECT b.grant_id FROM project_reads b
            JOIN project_current e ON e.id=b.evidence_id WHERE e.case_id=?2)",
        params![request.id, request.case_id],
    )?;
    Ok(())
}

pub(crate) fn verify_case_start(
    connection: &Connection,
    executor: &FixtureCaller,
    case_id: &str,
    approval_id: &str,
    current_target: &TargetSnapshot,
    now: i64,
) -> Result<(), Error> {
    let approval = load_approval(connection, case_id, approval_id, now)?;
    wiki::require_unrevoked_approval(connection, approval_id, now)?;
    let case = active_case(connection, case_id, now)?;
    require_start_grant(connection, case_id, &approval.grant_id, Some(executor), now)?;
    appointment::check_plan_observer(connection, approval_id, now)?;
    if current_target.id != case.target || current_target.digest != approval.target_digest {
        return Err(Error::TargetChanged);
    }
    require_source_version(connection, &case, approval.source, now)
}

pub(crate) struct ActiveCase {
    pub(crate) owner: FixtureCaller,
    pub(crate) scope: WikiScope,
    pub(crate) target: String,
    pub(crate) max_source_age: i64,
}

pub(crate) fn active_case(
    connection: &Connection,
    id: &str,
    now: i64,
) -> Result<ActiveCase, Error> {
    connection
        .query_row(
            "SELECT owner, source_owner, source_document, purpose, target, max_source_age
             FROM decision_cases WHERE id = ?1 AND valid_from <= ?2 AND ?2 < valid_until",
            params![id, now],
            |row| {
                Ok(ActiveCase {
                    owner: FixtureCaller(row.get(0)?),
                    scope: WikiScope {
                        owner: row.get(1)?,
                        document: row.get(2)?,
                        case_id: id.into(),
                        purpose: row.get(3)?,
                    },
                    target: row.get(4)?,
                    max_source_age: row.get(5)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::CaseDenied)
}

pub(crate) fn require_owner(case: &ActiveCase, owner: &FixtureCaller) -> Result<(), Error> {
    if case.owner.0 == owner.0 {
        Ok(())
    } else {
        Err(Error::CaseDenied)
    }
}

pub(crate) fn record_start_grant(
    connection: &Connection,
    owner: &FixtureCaller,
    grant: &CaseStartGrant,
) -> Result<(), Error> {
    let inserted = connection.execute(
        "INSERT INTO case_start_grants (id, case_id, principal, valid_from, valid_until)
             SELECT ?1, id, ?4, ?5, ?6 FROM decision_cases WHERE id = ?2 AND owner = ?3",
        params![
            grant.id,
            grant.case_id,
            owner.0,
            grant.principal,
            grant.window.from,
            grant.window.until,
        ],
    )?;
    if inserted == 0 {
        return Err(Error::CaseDenied);
    }
    Ok(())
}

pub(crate) fn require_start_grant(
    connection: &Connection,
    case_id: &str,
    grant_id: &str,
    executor: Option<&FixtureCaller>,
    now: i64,
) -> Result<(), Error> {
    let allowed: bool = connection.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM case_start_grants
            WHERE id = ?1 AND case_id = ?2 AND valid_from <= ?3 AND ?3 < valid_until
              AND revoked = 0 AND (?4 IS NULL OR principal = ?4)
              AND NOT EXISTS (
                  SELECT 1 FROM m2_handoffs h
                  WHERE h.case_id = case_start_grants.case_id
                    AND h.predecessor = case_start_grants.principal AND h.acceptance IS NOT NULL
              )
         )",
        params![
            grant_id,
            case_id,
            now,
            executor.map(|caller| caller.0.as_str())
        ],
        |row| row.get(0),
    )?;
    if !allowed {
        return Err(Error::CaseGrantDenied);
    }
    appointment::check_grant_authority(connection, grant_id, now)
}

pub(crate) fn resolve_source(
    connection: &Connection,
    case: &ActiveCase,
    now: i64,
) -> Result<Decision, Error> {
    wiki::require_grant(
        connection,
        &case.owner,
        &case.scope,
        WikiOperation::Read,
        now,
    )?;
    if let Some(decision) = crate::project_memory::resolve(connection, case, now)? {
        return Ok(decision);
    }
    let mut statement = connection.prepare(
        "WITH effective AS (
            SELECT revision, body, observed_at FROM source_observations
            WHERE owner = ?1 AND document = ?2 AND observed_at <= ?3
              AND effective_from <= ?3 AND ?3 < effective_until
         )
         SELECT revision, body, MAX(observed_at)
         FROM effective WHERE revision = (SELECT MAX(revision) FROM effective)
         GROUP BY revision, body LIMIT 2",
    )?;
    let mut rows = statement.query(params![case.scope.owner, case.scope.document, now])?;
    let Some(candidate) = rows.next()? else {
        return Ok(Decision::Hold(HoldReason::MissingSource));
    };
    let revision = candidate.get(0)?;
    let body: String = candidate.get(1)?;
    let observed_at: i64 = candidate.get(2)?;
    if rows.next()?.is_some() {
        return Ok(Decision::Hold(HoldReason::ConflictingSource));
    }
    if observed_at < now.saturating_sub(case.max_source_age) {
        return Ok(Decision::Hold(HoldReason::StaleSource));
    }
    Ok(Decision::Ready(ResolvedSource {
        version: SourceVersion {
            revision,
            digest: sha256(body.as_bytes()),
        },
        body,
    }))
}

fn require_source_version(
    connection: &Connection,
    case: &ActiveCase,
    expected: SourceVersion,
    now: i64,
) -> Result<(), Error> {
    if !attention::case_attention_ready(connection, case, now)? {
        return Err(Error::DecisionHeld(HoldReason::AttentionPending));
    }
    match resolve_source(connection, case, now)? {
        Decision::Ready(source) if source.version == expected => Ok(()),
        Decision::Ready(_) => Err(Error::SourceChanged),
        Decision::Hold(reason) => Err(Error::DecisionHeld(reason)),
    }
}

struct ApprovedAction {
    grant_id: String,
    source: SourceVersion,
    target_digest: [u8; 32],
}

fn load_approval(
    connection: &Connection,
    case_id: &str,
    approval_id: &str,
    now: i64,
) -> Result<ApprovedAction, Error> {
    connection
        .query_row(
            "SELECT grant_id, source_revision, source_digest, target_digest
             FROM case_approvals WHERE id = ?1 AND case_id = ?2 AND approved_at <= ?3",
            params![approval_id, case_id, now],
            |row| {
                Ok(ApprovedAction {
                    grant_id: row.get(0)?,
                    source: SourceVersion {
                        revision: row.get(1)?,
                        digest: row.get(2)?,
                    },
                    target_digest: row.get(3)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::CaseApprovalUnavailable)
}

pub(crate) fn record_source_in(
    connection: &Connection,
    source_owner: &FixtureCaller,
    observation: &SourceObservation,
) -> Result<(), Error> {
    connection.execute(
        "INSERT INTO source_observations
                (owner, document, revision, observed_at, effective_from, effective_until, body)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT DO NOTHING",
        params![
            source_owner.0,
            observation.document,
            observation.revision,
            observation.observed_at,
            observation.effective.from,
            observation.effective.until,
            observation.body,
        ],
    )?;
    Ok(())
}

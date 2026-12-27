use crate::{
    AppointmentAuthority, CaseApproval, ClaimAttempt, ClaimRequest, Error, FixtureCaller, Ledger,
    NativeTarget, TargetSnapshot, appointment, budget, claim, decision, m2_origin, settlement,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct ExecutionPlan {
    pub native_target: NativeTarget,
    pub budget_id: String,
    pub max_units: i64,
    pub observer: String,
    /// Digest of the exact target bytes expected after the operation.
    pub effect_digest: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecutionRequest {
    pub id: String,
    pub case_id: String,
    pub approval_id: String,
    pub native_target: NativeTarget,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionIntent {
    pub request: ExecutionRequest,
    pub route_id: String,
    pub target: TargetSnapshot,
    pub effect_digest: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartReceipt {
    pub execution_id: String,
    pub started_at: i64,
    pub authority: Option<AppointmentAuthority>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum StartAttempt {
    /// The adapter may invoke the approved effect once.
    Started(StartReceipt),
    /// The previous start receipt, with no new authority to invoke the effect.
    Replay(StartReceipt),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectObservation {
    pub execution_id: String,
    pub device: String,
    pub physical_id: String,
    pub target: TargetSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectReceipt {
    pub observation: EffectObservation,
    pub observer: String,
    pub observed_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum EffectAttempt {
    Confirmed(EffectReceipt),
    Replay(EffectReceipt),
}

impl Ledger {
    /// Records the exact action and its case approval together.
    pub fn approve_execution(
        &mut self,
        owner: &FixtureCaller,
        approval: &CaseApproval,
        plan: &ExecutionPlan,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        approve_on(&tx, owner, approval, plan, now)?;
        tx.commit()?;
        Ok(())
    }

    /// Reserves the approved maximum cost and writes the claim and outbox together.
    pub fn prepare_execution(
        &mut self,
        executor: &FixtureCaller,
        request: &ExecutionRequest,
        current_target: &TargetSnapshot,
        candidates: &[&str],
        now: i64,
    ) -> Result<ExecutionIntent, Error> {
        let tx = self.write_transaction()?;
        m2_origin::require_unanchored(&tx, request)?;
        let intent = prepare_execution_on(&tx, executor, request, current_target, candidates, now)?;
        tx.commit()?;
        Ok(intent)
    }

    /// Returns the caller's durable intents that have yet to consume a start.
    pub fn pending_executions(
        &self,
        executor: &FixtureCaller,
    ) -> Result<Vec<ExecutionIntent>, Error> {
        let query = format!(
            "{EXECUTION_QUERY}
             WHERE c.principal = ?1 AND e.started_at IS NULL AND e.cancelled_at IS NULL
               AND NOT EXISTS (SELECT 1 FROM m2_origin_preparations m WHERE m.execution_id = e.id)
             ORDER BY e.prepared_at, e.id"
        );
        let mut statement = self.connection.prepare(&query)?;
        let rows = statement.query_map([&executor.0], |row| Ok(execution_from_row(row)?.intent))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The trusted adapter re-reads the target and consumes the start immediately before acting.
    pub fn consume_execution_start(
        &mut self,
        executor: &FixtureCaller,
        request: &ExecutionRequest,
        current_target: &TargetSnapshot,
        now: i64,
    ) -> Result<StartAttempt, Error> {
        let tx = self.write_transaction()?;
        m2_origin::require_unanchored(&tx, request)?;
        let attempt = consume_execution_start_on(&tx, executor, request, current_target, now)?;
        tx.commit()?;
        Ok(attempt)
    }

    /// Explicitly releases a reservation and claim before any start has been consumed.
    pub fn cancel_prepared_execution(
        &mut self,
        caller: &FixtureCaller,
        id: &str,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let execution = require_execution(&tx, id)?;
        if execution.executor != caller.0 && execution.owner != caller.0 {
            return Err(Error::ExecutionUnavailable);
        }
        if execution.started_at.is_some() || now < execution.prepared_at {
            return Err(Error::InvalidTransition);
        }
        if execution.cancelled_at.is_some() {
            return Ok(());
        }
        tx.execute(
            "UPDATE execution_outbox SET cancelled_at = ?2 WHERE id = ?1",
            params![id, now],
        )?;
        close_claim(&tx, id)?;
        tx.commit()?;
        Ok(())
    }

    /// Records matching read-back from the approved independent observer and releases the claim.
    pub fn observe_execution_effect(
        &mut self,
        observer: &FixtureCaller,
        observation: &EffectObservation,
        now: i64,
    ) -> Result<EffectAttempt, Error> {
        let tx = self.write_transaction()?;
        crate::m2_origin::require_fixture_settlement(&tx, &observation.execution_id)?;
        let attempt = observe_effect_on(&tx, observer, observation, now)?;
        tx.commit()?;
        Ok(attempt)
    }
}

// A missing write record must not turn a started bridge operation into a
// generic fixture eligible for settlement on a caller-supplied digest.
pub(crate) fn document_start(tx: &Transaction<'_>, id: &str) -> rusqlite::Result<bool> {
    tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM team_writes WHERE execution_id=?1)
         OR EXISTS(SELECT 1 FROM bridge_operations
                   WHERE operation_id=substr(?1,6) AND json_extract(state,'$.start.execution_id')=?1)",
        [id], |r| r.get(0))
}

pub(crate) fn observe_effect_on(
    tx: &Transaction<'_>,
    observer: &FixtureCaller,
    observation: &EffectObservation,
    now: i64,
) -> Result<EffectAttempt, Error> {
    observe_effect_with_document_on(tx, observer, observation, now, || {})
}

pub(crate) fn observe_effect_with_document_on(
    tx: &Transaction<'_>,
    observer: &FixtureCaller,
    observation: &EffectObservation,
    now: i64,
    document_verified: impl FnOnce(),
) -> Result<EffectAttempt, Error> {
    let id = &observation.execution_id;
    let target = &observation.target;
    let execution = require_execution(tx, id)?;
    require_observer(
        tx,
        &execution,
        observer,
        &observation.device,
        &observation.physical_id,
        &target.id,
        now,
    )?;
    if target.digest != execution.intent.effect_digest {
        return Err(Error::EffectMismatch);
    }
    if let Some(receipt) = effect_receipt(tx, id)? {
        return Ok(EffectAttempt::Replay(receipt));
    }
    if document_start(tx, id)? {
        #[cfg(unix)]
        {
            crate::team_document::verify(tx, &execution)?;
            document_verified();
        }
        #[cfg(not(unix))]
        {
            let _ = document_verified;
            return Err(Error::EffectMismatch);
        }
    }
    if settlement::has_authoritative_absence(tx, id)? {
        return Err(Error::InvalidTransition);
    }
    settlement::check_observation_order(tx, id, now)?;
    tx.execute(
        "INSERT INTO effect_receipts
                (execution_id, observer, device, physical_id, target_id, digest, observed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            id,
            observer.0,
            observation.device,
            observation.physical_id,
            target.id,
            target.digest,
            now,
        ],
    )?;
    close_claim(tx, id)?;
    Ok(EffectAttempt::Confirmed(EffectReceipt {
        observation: observation.clone(),
        observer: observer.0.clone(),
        observed_at: now,
    }))
}

// Returning a duplicate intent still discloses the reviewed target and effect.
pub(crate) fn require_intent_access(
    connection: &Connection,
    execution: &StoredExecution,
    now: i64,
) -> Result<(), Error> {
    let request = &execution.intent.request;
    let grant: String = connection.query_row(
        "SELECT grant_id FROM case_approvals WHERE id = ?1",
        [&request.approval_id],
        |r| r.get(0),
    )?;
    decision::require_start_grant(
        connection,
        &request.case_id,
        &grant,
        Some(&FixtureCaller(execution.executor.clone())),
        now,
    )?;
    crate::wiki::require_unrevoked_approval(connection, &request.approval_id, now)?;
    let case = decision::active_case(connection, &request.case_id, now)?;
    crate::wiki::require_grant(
        connection,
        &case.owner,
        &case.scope,
        crate::WikiOperation::Read,
        now,
    )
}

pub(crate) fn prepare_execution_on(
    tx: &Transaction<'_>,
    executor: &FixtureCaller,
    request: &ExecutionRequest,
    current_target: &TargetSnapshot,
    candidates: &[&str],
    now: i64,
) -> Result<ExecutionIntent, Error> {
    if let Some(existing) = load_execution(tx, &request.id)? {
        require_execution_binding(&existing, executor, request)?;
        require_intent_access(tx, &existing, now)?;
        return Ok(existing.intent);
    }

    verify_start(tx, executor, request, current_target, now)?;
    let plan = load_plan(tx, &request.approval_id)?;
    if plan.native_target != request.native_target {
        return Err(Error::TargetChanged);
    }
    let bound: bool = tx.query_row(
        "SELECT EXISTS (
                SELECT 1 FROM execution_outbox WHERE approval_id = ?1 AND cancelled_at IS NULL
             )",
        [&request.approval_id],
        |row| row.get(0),
    )?;
    if bound {
        return Err(Error::ExecutionApprovalBound);
    }
    budget::check_budget_capacity(tx, &plan.budget_id, plan.max_units)?;
    m2_origin::handoff::require_successor_capacity(tx, &request.approval_id, plan.max_units)?;
    let claim = ClaimRequest {
        id: request.id.clone(),
        case_id: request.case_id.clone(),
        step: "execution".into(),
        target: request.native_target.clone(),
    };
    let ClaimAttempt::Granted(receipt) = claim::claim_in(tx, executor, &claim, candidates, now)?
    else {
        return Err(Error::RequestConflict);
    };
    tx.execute(
        "INSERT INTO execution_outbox (id, approval_id, prepared_at) VALUES (?1, ?2, ?3)",
        params![request.id, request.approval_id, now],
    )?;
    Ok(ExecutionIntent {
        request: request.clone(),
        route_id: receipt.route_id,
        target: current_target.clone(),
        effect_digest: plan.effect_digest,
    })
}

pub(crate) fn consume_execution_start_on(
    tx: &Transaction<'_>,
    executor: &FixtureCaller,
    request: &ExecutionRequest,
    current_target: &TargetSnapshot,
    now: i64,
) -> Result<StartAttempt, Error> {
    let execution = require_execution(tx, &request.id)?;
    require_execution_binding(&execution, executor, request)?;
    let execution_id = request.id.clone();
    let authority = appointment::approval_authority(tx, &request.approval_id)?;
    if let Some(started_at) = execution.started_at {
        return Ok(StartAttempt::Replay(StartReceipt {
            execution_id,
            started_at,
            authority,
        }));
    }
    crate::wiki::require_unrevoked_approval(tx, &request.approval_id, now)?;
    if execution.cancelled_at.is_some() || now < execution.prepared_at {
        if let Some(authority) = &authority {
            appointment::check_authority(tx, authority, now)?;
        }
        return Err(Error::InvalidTransition);
    }
    verify_start(tx, executor, request, current_target, now)?;
    let route_id = &execution.intent.route_id;
    if claim::live_route(tx, executor, &request.native_target, route_id, now)?.is_none() {
        return Err(Error::NoRoute);
    }
    budget::check_budget_disputes(tx, &execution.budget_id)?;
    tx.execute(
        "UPDATE execution_outbox SET started_at = ?2 WHERE id = ?1",
        params![request.id, now],
    )?;
    Ok(StartAttempt::Started(StartReceipt {
        execution_id,
        started_at: now,
        authority,
    }))
}

fn verify_start(
    connection: &Connection,
    executor: &FixtureCaller,
    request: &ExecutionRequest,
    current_target: &TargetSnapshot,
    now: i64,
) -> Result<(), Error> {
    decision::verify_case_start(
        connection,
        executor,
        &request.case_id,
        &request.approval_id,
        current_target,
        now,
    )
}

fn require_execution_binding(
    execution: &StoredExecution,
    executor: &FixtureCaller,
    request: &ExecutionRequest,
) -> Result<(), Error> {
    if execution.executor != executor.0 || execution.intent.request != *request {
        return Err(Error::RequestConflict);
    }
    Ok(())
}

fn load_plan(connection: &Connection, id: &str) -> Result<ExecutionPlan, Error> {
    connection.query_row(
        "SELECT device, provider, session, physical_id, budget_id, max_units, observer, effect_digest
         FROM execution_plans WHERE approval_id = ?1",
        [id],
        |row| {
            Ok(ExecutionPlan {
                native_target: NativeTarget {
                    device: row.get(0)?, provider: row.get(1)?, session: row.get(2)?,
                    physical_id: row.get(3)?,
                },
                budget_id: row.get(4)?, max_units: row.get(5)?, observer: row.get(6)?,
                effect_digest: row.get(7)?,
            })
        },
    ).optional()?.ok_or(Error::ExecutionPlanUnavailable)
}

pub(crate) struct StoredExecution {
    pub(crate) intent: ExecutionIntent,
    pub(crate) executor: String,
    pub(crate) owner: String,
    pub(crate) budget_id: String,
    pub(crate) observer: String,
    pub(crate) max_units: i64,
    prepared_at: i64,
    pub(crate) started_at: Option<i64>,
    pub(crate) cancelled_at: Option<i64>,
}

const EXECUTION_QUERY: &str =
    "SELECT e.id, a.case_id, e.approval_id, c.device, c.provider, c.session, c.physical_id,
            c.route_id, cases.target, a.target_digest, p.effect_digest, c.principal, p.budget_id,
            p.observer, e.prepared_at, e.started_at, e.cancelled_at, cases.owner, p.max_units
     FROM execution_outbox e
     JOIN claims c ON c.request_id = e.id
     JOIN execution_plans p ON p.approval_id = e.approval_id
     JOIN case_approvals a ON a.id = e.approval_id
     JOIN decision_cases cases ON cases.id = a.case_id";

fn execution_from_row(row: &Row<'_>) -> rusqlite::Result<StoredExecution> {
    Ok(StoredExecution {
        intent: ExecutionIntent {
            request: ExecutionRequest {
                id: row.get(0)?,
                case_id: row.get(1)?,
                approval_id: row.get(2)?,
                native_target: NativeTarget {
                    device: row.get(3)?,
                    provider: row.get(4)?,
                    session: row.get(5)?,
                    physical_id: row.get(6)?,
                },
            },
            route_id: row.get(7)?,
            target: TargetSnapshot {
                id: row.get(8)?,
                digest: row.get(9)?,
            },
            effect_digest: row.get(10)?,
        },
        executor: row.get(11)?,
        owner: row.get(17)?,
        max_units: row.get(18)?,
        budget_id: row.get(12)?,
        observer: row.get(13)?,
        prepared_at: row.get(14)?,
        started_at: row.get(15)?,
        cancelled_at: row.get(16)?,
    })
}

pub(crate) fn load_execution(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<Option<StoredExecution>> {
    connection
        .query_row(
            &format!("{EXECUTION_QUERY} WHERE e.id = ?1"),
            [id],
            execution_from_row,
        )
        .optional()
}

pub(crate) fn require_execution(
    connection: &Connection,
    id: &str,
) -> Result<StoredExecution, Error> {
    load_execution(connection, id)?.ok_or(Error::ExecutionUnavailable)
}

pub(crate) fn close_claim(connection: &Connection, id: &str) -> Result<(), Error> {
    let updated = connection.execute(
        "UPDATE claims SET execution_closed = 1 WHERE request_id = ?1 AND execution_closed = 0",
        [id],
    )?;
    if updated != 1 {
        return Err(Error::InvalidTransition);
    }
    Ok(())
}

pub(crate) fn effect_receipt(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<Option<EffectReceipt>> {
    connection
        .query_row(
            "SELECT observer, device, physical_id, target_id, digest, observed_at
             FROM effect_receipts
             WHERE execution_id = ?1",
            [id],
            |row| {
                Ok(EffectReceipt {
                    observer: row.get(0)?,
                    observation: EffectObservation {
                        execution_id: id.into(),
                        device: row.get(1)?,
                        physical_id: row.get(2)?,
                        target: TargetSnapshot {
                            id: row.get(3)?,
                            digest: row.get(4)?,
                        },
                    },
                    observed_at: row.get(5)?,
                })
            },
        )
        .optional()
}

pub(crate) fn require_observer(
    connection: &Connection,
    execution: &StoredExecution,
    observer: &FixtureCaller,
    device: &str,
    physical_id: &str,
    target_id: &str,
    now: i64,
) -> Result<Option<crate::AppointmentAuthority>, Error> {
    if observer.0 == execution.executor {
        return Err(Error::ObserverDenied);
    }
    let authority = if observer.0 == execution.observer {
        appointment::check_plan_observer(connection, &execution.intent.request.approval_id, now)?
    } else {
        Some(appointment::check_replacement_observer(
            connection,
            &execution.intent.request.id,
            observer,
            now,
        )?)
    };
    if execution.started_at.is_none_or(|start| now < start) {
        return Err(Error::InvalidTransition);
    }
    let native = &execution.intent.request.native_target;
    if device != native.device
        || physical_id != native.physical_id
        || target_id != execution.intent.target.id
    {
        return Err(Error::EffectMismatch);
    }
    Ok(authority)
}

pub(crate) fn approve_on(
    tx: &Transaction<'_>,
    owner: &FixtureCaller,
    approval: &CaseApproval,
    plan: &ExecutionPlan,
    now: i64,
) -> Result<(), Error> {
    if plan.max_units < 0 {
        return Err(Error::BudgetExceeded);
    }
    if plan.effect_digest == approval.target.digest {
        return Err(Error::EffectMismatch);
    }
    decision::record_approval(tx, owner, approval, now)?;
    appointment::bind_plan_scope(tx, approval, plan, now)?;
    let executor: String = tx.query_row(
        "SELECT principal FROM case_start_grants WHERE id = ?1",
        [&approval.grant_id],
        |row| row.get(0),
    )?;
    if plan.observer == executor {
        return Err(Error::ObserverDenied);
    }
    let limit: i64 = tx
        .query_row(
            "SELECT unit_limit FROM execution_budgets WHERE id = ?1 AND owner = ?2",
            params![plan.budget_id, owner.0],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(Error::BudgetUnavailable)?;
    if plan.max_units > limit {
        return Err(Error::BudgetExceeded);
    }

    let target = &plan.native_target;
    tx.execute(
        "INSERT INTO execution_plans
                (approval_id, device, provider, session, physical_id, budget_id,
                 max_units, observer, effect_digest)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            approval.id,
            target.device,
            target.provider,
            target.session,
            target.physical_id,
            plan.budget_id,
            plan.max_units,
            plan.observer,
            plan.effect_digest,
        ],
    )?;
    Ok(())
}

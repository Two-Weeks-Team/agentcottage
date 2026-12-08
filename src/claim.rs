use crate::{Error, FixtureCaller, Ledger, Window};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeTarget {
    pub device: String,
    pub provider: String,
    /// The canonical native session ID attested by the fixture adapter.
    pub session: String,
    /// The physical workspace ID attested by the fixture adapter on this device.
    pub physical_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteAccess {
    Execute,
    ReadOnly,
}

#[derive(Debug, Clone)]
pub struct FixtureRoute {
    pub id: String,
    pub profile: String,
    pub target: NativeTarget,
    pub access: RouteAccess,
    pub window: Window,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimRequest {
    pub id: String,
    pub case_id: String,
    pub step: String,
    pub target: NativeTarget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimState {
    Claimed,
    Unknown,
    FixtureReconciled,
    ExecutionClosed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimReceipt {
    pub id: String,
    pub route_id: String,
    pub profile: String,
    pub state: ClaimState,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ClaimAttempt {
    /// Only this outcome hands a newly claimed route to the adapter.
    Granted(ClaimReceipt),
    /// A receipt for an existing claim, without authority to run it again.
    Replay(ClaimReceipt),
}

impl Ledger {
    /// Seeds a route binding asserted by the trusted fixture adapter.
    pub fn register_route(
        &self,
        caller: &FixtureCaller,
        route: &FixtureRoute,
    ) -> Result<(), Error> {
        self.connection.execute(
            "INSERT INTO routes
                (id, principal, profile, device, provider, session, physical_id,
                 can_execute, valid_from, valid_until)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                route.id,
                caller.0,
                route.profile,
                route.target.device,
                route.target.provider,
                route.target.session,
                route.target.physical_id,
                route.access == RouteAccess::Execute,
                route.window.from,
                route.window.until,
            ],
        )?;
        Ok(())
    }

    pub fn claim(
        &mut self,
        caller: &FixtureCaller,
        request: &ClaimRequest,
        candidates: &[&str],
        now: i64,
    ) -> Result<ClaimAttempt, Error> {
        let tx = self.write_transaction()?;
        let attempt = claim_in(&tx, caller, request, candidates, now)?;
        tx.commit()?;
        Ok(attempt)
    }

    pub fn mark_unknown(
        &mut self,
        caller: &FixtureCaller,
        id: &str,
    ) -> Result<ClaimReceipt, Error> {
        self.transition_claim(caller, id, ClaimState::Claimed, ClaimState::Unknown)
    }

    /// Resolves the inert fixture when the adapter confirms no external work occurred.
    /// This transition is only valid for a fixture with no external execution path.
    pub fn reconcile_fixture(
        &mut self,
        caller: &FixtureCaller,
        id: &str,
    ) -> Result<ClaimReceipt, Error> {
        self.transition_claim(
            caller,
            id,
            ClaimState::Unknown,
            ClaimState::FixtureReconciled,
        )
    }

    fn transition_claim(
        &mut self,
        caller: &FixtureCaller,
        id: &str,
        from: ClaimState,
        to: ClaimState,
    ) -> Result<ClaimReceipt, Error> {
        let tx = self.write_transaction()?;
        let execution_owned: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM execution_outbox WHERE id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        if execution_owned {
            return Err(Error::ClaimUnavailable);
        }
        let mut claim = stored_claim(&tx, id)?
            .filter(|stored| stored.principal == caller.0)
            .ok_or(Error::ClaimUnavailable)?;
        if claim.receipt.state == to {
            return Ok(claim.receipt);
        }
        if claim.receipt.state != from {
            return Err(Error::InvalidTransition);
        }
        let state = match to {
            ClaimState::Claimed => "claimed",
            ClaimState::Unknown => "unknown",
            ClaimState::FixtureReconciled => "fixture-reconciled",
            ClaimState::ExecutionClosed => return Err(Error::InvalidTransition),
        };
        tx.execute(
            "UPDATE claims SET state = ?1 WHERE request_id = ?2",
            (state, id),
        )?;
        tx.commit()?;
        claim.receipt.state = to;
        Ok(claim.receipt)
    }
}

pub(crate) fn claim_in(
    connection: &Transaction<'_>,
    caller: &FixtureCaller,
    request: &ClaimRequest,
    candidates: &[&str],
    now: i64,
) -> Result<ClaimAttempt, Error> {
    if let Some(existing) = stored_claim(connection, &request.id)? {
        if existing.principal != caller.0 || existing.request != *request {
            return Err(Error::RequestConflict);
        }
        return Ok(ClaimAttempt::Replay(existing.receipt));
    }

    let target = &request.target;
    let mut selected = None;
    for candidate in candidates {
        let profile = live_route(connection, caller, target, candidate, now)?;
        if let Some(profile) = profile {
            selected = Some((*candidate, profile));
            break;
        }
    }
    let (route_id, profile) = selected.ok_or(Error::NoRoute)?;

    let (case_busy, native_busy, physical_busy): (bool, bool, bool) = connection.query_row(
        "SELECT EXISTS (
                SELECT 1 FROM claims WHERE case_id = ?1 AND step = ?2
                    AND state IN ('claimed', 'unknown') AND execution_closed = 0
             ), EXISTS (
                SELECT 1 FROM claims WHERE device = ?3 AND provider = ?4 AND session = ?5
                    AND state IN ('claimed', 'unknown') AND execution_closed = 0
             ), EXISTS (
                SELECT 1 FROM claims WHERE device = ?3 AND physical_id = ?6
                    AND state IN ('claimed', 'unknown') AND execution_closed = 0
             )",
        params![
            request.case_id,
            request.step,
            target.device,
            target.provider,
            target.session,
            target.physical_id,
        ],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if case_busy {
        return Err(Error::CaseBusy);
    }
    if native_busy {
        return Err(Error::TargetBusy);
    }
    if physical_busy {
        return Err(Error::PhysicalTargetBusy);
    }

    connection.execute(
        "INSERT INTO claims
                (request_id, principal, case_id, step, device, provider, session,
                 physical_id, route_id, profile, state)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'claimed')",
        params![
            request.id,
            caller.0,
            request.case_id,
            request.step,
            target.device,
            target.provider,
            target.session,
            target.physical_id,
            route_id,
            profile,
        ],
    )?;
    Ok(ClaimAttempt::Granted(ClaimReceipt {
        id: request.id.clone(),
        route_id: route_id.into(),
        profile,
        state: ClaimState::Claimed,
    }))
}

pub(crate) fn live_route(
    connection: &Connection,
    caller: &FixtureCaller,
    target: &NativeTarget,
    candidate: &str,
    now: i64,
) -> rusqlite::Result<Option<String>> {
    connection
        .query_row(
            "SELECT profile FROM routes
             WHERE id = ?1 AND principal = ?2 AND device = ?3 AND provider = ?4
               AND session = ?5 AND physical_id = ?6
               AND can_execute = 1 AND valid_from <= ?7 AND ?7 < valid_until",
            params![
                candidate,
                caller.0,
                target.device,
                target.provider,
                target.session,
                target.physical_id,
                now,
            ],
            |row| row.get(0),
        )
        .optional()
}

struct StoredClaim {
    principal: String,
    request: ClaimRequest,
    receipt: ClaimReceipt,
}

fn stored_claim(connection: &Connection, id: &str) -> rusqlite::Result<Option<StoredClaim>> {
    connection
        .query_row(
            "SELECT principal, case_id, step, device, provider, session, physical_id,
                    route_id, profile, state, execution_closed
             FROM claims WHERE request_id = ?1",
            [id],
            |row| {
                let state: String = row.get(9)?;
                let state = match (state.as_str(), row.get::<_, bool>(10)?) {
                    (_, true) => ClaimState::ExecutionClosed,
                    ("claimed", false) => ClaimState::Claimed,
                    ("unknown", false) => ClaimState::Unknown,
                    ("fixture-reconciled", false) => ClaimState::FixtureReconciled,
                    _ => return Err(rusqlite::Error::InvalidQuery),
                };
                Ok(StoredClaim {
                    principal: row.get(0)?,
                    request: ClaimRequest {
                        id: id.into(),
                        case_id: row.get(1)?,
                        step: row.get(2)?,
                        target: NativeTarget {
                            device: row.get(3)?,
                            provider: row.get(4)?,
                            session: row.get(5)?,
                            physical_id: row.get(6)?,
                        },
                    },
                    receipt: ClaimReceipt {
                        id: id.into(),
                        route_id: row.get(7)?,
                        profile: row.get(8)?,
                        state,
                    },
                })
            },
        )
        .optional()
}

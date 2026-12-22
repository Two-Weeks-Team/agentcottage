use crate::{
    AssignmentError, CaseStartGrant, Error, ExecutionPlan, FixtureCaller, Ledger, RolePolicy,
    VerifiedConnection, Window, budget, decision, execution,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleSpec {
    pub id: String,
    pub purpose: String,
    pub target_id: String,
    pub device: String,
    pub physical_id: String,
    pub budget_id: String,
}

#[derive(Debug, Clone)]
pub struct AppointmentSpec {
    pub id: String,
    pub role_id: String,
    pub principal: String,
    /// Principal authorized to acknowledge connector revocation.
    pub connector: String,
    pub window: Window,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppointmentAuthority {
    pub appointment_id: String,
    pub epoch: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppointmentState {
    Active,
    Suspended,
    Offboarded,
}

impl AppointmentState {
    fn label(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Suspended => "suspended",
            Self::Offboarded => "offboarded",
        }
    }

    fn from_row(row: &rusqlite::Row<'_>, column: usize) -> rusqlite::Result<Self> {
        match row.get::<_, String>(column)?.as_str() {
            "active" => Ok(Self::Active),
            "suspended" => Ok(Self::Suspended),
            "offboarded" => Ok(Self::Offboarded),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppointmentFence {
    Suspend,
    Offboard,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutoffReceipt {
    pub appointment_id: String,
    pub state: AppointmentState,
    pub epoch: i64,
    pub recorded_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectorStatus {
    NotRequested,
    Pending,
    Revoked { at: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectorRevocation {
    pub cutoff: CutoffReceipt,
    /// Consumed starts that still hold the target and may need an adapter-supported stop.
    pub in_flight: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppointmentStatus {
    pub authority: AppointmentAuthority,
    pub role_id: String,
    pub role_epoch: i64,
    pub state: AppointmentState,
    pub cutoff: Option<CutoffReceipt>,
    pub connector: ConnectorStatus,
}

impl Ledger {
    pub fn create_role(&self, owner: &FixtureCaller, role: &RoleSpec) -> Result<(), Error> {
        let inserted = self.connection.execute(
            "INSERT INTO roles (id, owner, purpose, target_id, device, physical_id, budget_id)
             SELECT ?1, b.owner, ?2, ?3, ?4, ?5, b.id FROM execution_budgets b
             WHERE b.id = ?6 AND b.owner = ?7",
            params![
                role.id,
                role.purpose,
                role.target_id,
                role.device,
                role.physical_id,
                role.budget_id,
                owner.0
            ],
        )?;
        if inserted == 0 {
            return Err(Error::BudgetUnavailable);
        }
        Ok(())
    }

    pub fn appoint(
        &mut self,
        owner: &FixtureCaller,
        spec: &AppointmentSpec,
        now: i64,
    ) -> Result<AppointmentAuthority, Error> {
        // The four team roles require an authenticated capability snapshot.
        if RolePolicy::actions(&spec.role_id).is_some() {
            return Err(Error::AppointmentScopeMismatch);
        }
        let tx = self.write_transaction()?;
        let authority = Self::appoint_on(&tx, owner, spec, now)?;
        tx.commit()?;
        Ok(authority)
    }

    /// Check eligibility against the stored role and current budget in the same
    /// write transaction as admission. Only execution reserves or spends units.
    pub fn appoint_team(
        &mut self,
        owner: &FixtureCaller,
        spec: &AppointmentSpec,
        connection: &VerifiedConnection,
        units: i64,
        now: i64,
    ) -> Result<AppointmentAuthority, AssignmentError> {
        let tx = self.write_transaction().map_err(Error::from)?;
        let role = tx
            .query_row(
                "SELECT purpose, target_id, device, physical_id, budget_id
             FROM roles WHERE id = ?1 AND owner = ?2",
                params![spec.role_id, owner.0],
                |row| {
                    Ok(RoleSpec {
                        id: spec.role_id.clone(),
                        purpose: row.get(0)?,
                        target_id: row.get(1)?,
                        device: row.get(2)?,
                        physical_id: row.get(3)?,
                        budget_id: row.get(4)?,
                    })
                },
            )
            .optional()
            .map_err(Error::from)?
            .ok_or(Error::AppointmentUnavailable)?;
        let policy = RolePolicy::new(role).ok_or(Error::AppointmentScopeMismatch)?;
        policy.eligible(spec, connection, units, now)?;
        budget::check_budget_capacity(&tx, &policy.spec().budget_id, units)?;
        let authority = Self::appoint_on(&tx, owner, spec, now)?;
        tx.commit().map_err(Error::from)?;
        Ok(authority)
    }

    fn appoint_on(
        tx: &Transaction<'_>,
        owner: &FixtureCaller,
        spec: &AppointmentSpec,
        now: i64,
    ) -> Result<AppointmentAuthority, Error> {
        let epoch: i64 = tx
            .query_row(
                "SELECT epoch FROM roles WHERE id = ?1 AND owner = ?2",
                params![spec.role_id, owner.0],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::AppointmentUnavailable)?;
        let occupied: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM appointments WHERE role_id = ?1 AND state <> 'offboarded')",
            [&spec.role_id], |row| row.get(0),
        )?;
        if occupied {
            return Err(Error::RoleOccupied);
        }
        let last_cutoff: Option<i64> = tx.query_row(
            "SELECT MAX(c.recorded_at) FROM appointment_cutoffs c JOIN appointments a
             ON a.id = c.appointment_id WHERE a.role_id = ?1",
            [&spec.role_id],
            |row| row.get(0),
        )?;
        if last_cutoff.is_some_and(|at| now < at)
            || spec.window.from >= spec.window.until
            || now >= spec.window.until
        {
            return Err(Error::AppointmentInactive);
        }
        tx.execute(
            "INSERT INTO appointments
                (id, role_id, principal, connector, issued_epoch, issued_at, valid_from, valid_until)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                spec.id, spec.role_id, spec.principal, spec.connector, epoch, now,
                spec.window.from, spec.window.until,
            ],
        )?;
        Ok(AppointmentAuthority {
            appointment_id: spec.id.clone(),
            epoch,
        })
    }

    pub fn grant_appointment_start(
        &mut self,
        owner: &FixtureCaller,
        appointment_id: &str,
        grant: &CaseStartGrant,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let appointment = owned_appointment(&tx, owner, appointment_id)?;
        require_current(&appointment, appointment.authority.epoch, now)?;
        let case = decision::active_case(&tx, &grant.case_id, now)?;
        decision::require_owner(&case, owner)?;
        if grant.principal != appointment.principal
            || case.scope.purpose != appointment.purpose
            || case.target != appointment.target_id
        {
            return Err(Error::AppointmentScopeMismatch);
        }
        crate::m2_origin::handoff::require_successor_case(&tx, appointment_id, &grant.case_id)?;
        insert_appointment_grant(&tx, owner, &appointment.authority, grant)?;
        tx.commit()?;
        Ok(())
    }

    /// The write transaction serializes this cutoff against start consumption.
    pub fn fence_appointment(
        &mut self,
        owner: &FixtureCaller,
        appointment_id: &str,
        fence: AppointmentFence,
        now: i64,
    ) -> Result<CutoffReceipt, Error> {
        let tx = self.write_transaction()?;
        let appointment = owned_appointment(&tx, owner, appointment_id)?;
        let receipt = fence_on(&tx, &appointment, fence, now, None)?;
        tx.commit()?;
        Ok(receipt)
    }

    /// Records revocation of the connector against the current cutoff.
    pub fn acknowledge_appointment_connector(
        &mut self,
        connector: &FixtureCaller,
        receipt: &CutoffReceipt,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let appointment = load_appointment(&tx, &receipt.appointment_id)?;
        let (stored, ack) = load_cutoff(&tx, &receipt.appointment_id, appointment.state)?
            .ok_or(Error::ConnectorDenied)?;
        if appointment.connector != connector.0 || stored != *receipt || now < stored.recorded_at {
            return Err(Error::ConnectorDenied);
        }
        if ack.is_none() {
            tx.execute(
                "UPDATE appointment_cutoffs SET connector_ack_at = ?3
                 WHERE appointment_id = ?1 AND epoch = ?2",
                params![receipt.appointment_id, receipt.epoch, now],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn appointment_status(
        &self,
        owner: &FixtureCaller,
        id: &str,
    ) -> Result<AppointmentStatus, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let appointment = owned_appointment(&tx, owner, id)?;
        let (cutoff, connector) = match load_cutoff(&tx, id, appointment.state)? {
            Some((cutoff, ack)) => (
                Some(cutoff),
                ack.map_or(ConnectorStatus::Pending, |at| ConnectorStatus::Revoked {
                    at,
                }),
            ),
            None => (None, ConnectorStatus::NotRequested),
        };
        Ok(AppointmentStatus {
            authority: appointment.authority,
            role_id: appointment.role_id,
            role_epoch: appointment.role_epoch,
            state: appointment.state,
            cutoff,
            connector,
        })
    }

    /// Returns durable revocation requests for this authenticated connector.
    pub fn pending_connector_revocations(
        &self,
        connector: &FixtureCaller,
    ) -> Result<Vec<ConnectorRevocation>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let mut cutoffs = tx.prepare(
            "SELECT c.appointment_id, c.state, c.epoch, c.recorded_at
             FROM appointment_cutoffs c JOIN appointments a ON a.id = c.appointment_id
             WHERE a.connector = ?1 AND c.state = a.state AND c.connector_ack_at IS NULL
             ORDER BY c.recorded_at, c.appointment_id",
        )?;
        let mut in_flight = tx.prepare(
            "SELECT e.id FROM execution_outbox e
             JOIN case_approvals a ON a.id = e.approval_id
             JOIN appointment_grants g ON g.grant_id = a.grant_id
             JOIN claims c ON c.request_id = e.id
             WHERE g.appointment_id = ?1 AND e.started_at IS NOT NULL AND c.execution_closed = 0
             ORDER BY e.id",
        )?;
        let mut requests = Vec::new();
        let rows = cutoffs.query_map([&connector.0], |row| {
            Ok(CutoffReceipt {
                appointment_id: row.get(0)?,
                state: AppointmentState::from_row(row, 1)?,
                epoch: row.get(2)?,
                recorded_at: row.get(3)?,
            })
        })?;
        for cutoff in rows {
            let cutoff = cutoff?;
            let ids = in_flight.query_map([&cutoff.appointment_id], |row| row.get(0))?;
            requests.push(ConnectorRevocation {
                cutoff,
                in_flight: ids.collect::<rusqlite::Result<_>>()?,
            });
        }
        Ok(requests)
    }
}

fn fence_on(
    tx: &Transaction<'_>,
    appointment: &StoredAppointment,
    fence: AppointmentFence,
    now: i64,
    one_off_case: Option<&str>,
) -> Result<CutoffReceipt, Error> {
    let appointment_id = appointment.authority.appointment_id.as_str();
    let state = match fence {
        AppointmentFence::Suspend => AppointmentState::Suspended,
        AppointmentFence::Offboard => AppointmentState::Offboarded,
    };
    if let Some((receipt, _)) = load_cutoff(tx, appointment_id, state)? {
        return Ok(receipt);
    }
    if appointment.state == AppointmentState::Offboarded || now < appointment.issued_at {
        return Err(Error::InvalidTransition);
    }
    if let Some((cutoff, _)) = load_cutoff(tx, appointment_id, appointment.state)?
        && now < cutoff.recorded_at
    {
        return Err(Error::InvalidTransition);
    }
    let epoch = appointment
        .role_epoch
        .checked_add(1)
        .ok_or(Error::AuthorityEpochExhausted)?;
    tx.execute(
        "UPDATE roles SET epoch = ?2 WHERE id = ?1",
        params![appointment.role_id, epoch],
    )?;
    tx.execute(
        "UPDATE appointments SET state = ?2 WHERE id = ?1",
        params![appointment_id, state.label()],
    )?;
    tx.execute(
        "INSERT INTO appointment_cutoffs (appointment_id, state, epoch, recorded_at)
             VALUES (?1, ?2, ?3, ?4)",
        params![appointment_id, state.label(), epoch, now],
    )?;
    cancel_unstarted(tx, appointment, now, one_off_case)?;
    Ok(CutoffReceipt {
        appointment_id: appointment_id.into(),
        state,
        epoch,
        recorded_at: now,
    })
}

fn insert_appointment_grant(
    tx: &Transaction<'_>,
    owner: &FixtureCaller,
    authority: &AppointmentAuthority,
    grant: &CaseStartGrant,
) -> Result<(), Error> {
    decision::record_start_grant(tx, owner, grant)?;
    tx.execute(
        "INSERT INTO appointment_grants (grant_id, appointment_id, epoch) VALUES (?1, ?2, ?3)",
        params![grant.id, authority.appointment_id, authority.epoch],
    )?;
    Ok(())
}

pub(crate) fn transfer_handoff_on(
    tx: &Transaction<'_>,
    owner: &FixtureCaller,
    predecessor: &AppointmentAuthority,
    successor: &AppointmentAuthority,
    grant: &CaseStartGrant,
    now: i64,
) -> Result<(), Error> {
    let prior = owned_appointment(tx, owner, &predecessor.appointment_id)?;
    require_current(&prior, predecessor.epoch, now)?;
    let cutoff = fence_on(
        tx,
        &prior,
        AppointmentFence::Offboard,
        now,
        Some(&grant.case_id),
    )?;
    if cutoff.epoch != successor.epoch || now >= grant.window.until {
        return Err(Error::M2HandoffConflict);
    }
    tx.execute(
        "INSERT INTO appointments
            (id, role_id, principal, connector, issued_epoch, issued_at, valid_from, valid_until)
         VALUES (?1, ?2, ?3, ?3, ?4, ?5, ?5, ?6)",
        params![
            successor.appointment_id,
            prior.role_id,
            grant.principal,
            successor.epoch,
            now,
            grant.window.until
        ],
    )?;
    insert_appointment_grant(tx, owner, successor, grant)
}

struct StoredAppointment {
    authority: AppointmentAuthority,
    role_id: String,
    principal: String,
    connector: String,
    issued_at: i64,
    window: Window,
    state: AppointmentState,
    owner: String,
    role_epoch: i64,
    purpose: String,
    target_id: String,
    device: String,
    physical_id: String,
    budget_id: String,
}

fn load_appointment(connection: &Connection, id: &str) -> Result<StoredAppointment, Error> {
    connection
        .query_row(
            "SELECT a.issued_epoch, a.role_id, a.principal, a.connector, a.issued_at, a.valid_from,
                a.valid_until, a.state, r.owner, r.epoch, r.purpose, r.target_id, r.device,
                r.physical_id, r.budget_id
         FROM appointments a JOIN roles r ON r.id = a.role_id WHERE a.id = ?1",
            [id],
            |row| {
                Ok(StoredAppointment {
                    authority: AppointmentAuthority {
                        appointment_id: id.into(),
                        epoch: row.get(0)?,
                    },
                    role_id: row.get(1)?,
                    principal: row.get(2)?,
                    connector: row.get(3)?,
                    issued_at: row.get(4)?,
                    window: Window {
                        from: row.get(5)?,
                        until: row.get(6)?,
                    },
                    state: AppointmentState::from_row(row, 7)?,
                    owner: row.get(8)?,
                    role_epoch: row.get(9)?,
                    purpose: row.get(10)?,
                    target_id: row.get(11)?,
                    device: row.get(12)?,
                    physical_id: row.get(13)?,
                    budget_id: row.get(14)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::AppointmentUnavailable)
}

fn owned_appointment(
    connection: &Connection,
    owner: &FixtureCaller,
    id: &str,
) -> Result<StoredAppointment, Error> {
    let appointment = load_appointment(connection, id)?;
    if appointment.owner != owner.0 {
        return Err(Error::AppointmentUnavailable);
    }
    Ok(appointment)
}

fn require_current(appointment: &StoredAppointment, epoch: i64, now: i64) -> Result<(), Error> {
    if appointment.role_epoch != epoch
        || appointment.authority.epoch != epoch
        || appointment.state != AppointmentState::Active
        || now < appointment.issued_at
        || now < appointment.window.from
        || now >= appointment.window.until
    {
        return Err(Error::AppointmentInactive);
    }
    Ok(())
}

fn grant_authority(
    connection: &Connection,
    grant: &str,
) -> rusqlite::Result<Option<AppointmentAuthority>> {
    connection
        .query_row(
            "SELECT appointment_id, epoch FROM appointment_grants WHERE grant_id = ?1",
            [grant],
            authority_from_row,
        )
        .optional()
}

fn authority_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AppointmentAuthority> {
    Ok(AppointmentAuthority {
        appointment_id: row.get(0)?,
        epoch: row.get(1)?,
    })
}

pub(crate) fn approval_authority(
    connection: &Connection,
    approval: &str,
) -> rusqlite::Result<Option<AppointmentAuthority>> {
    connection
        .query_row(
            "SELECT g.appointment_id, g.epoch FROM case_approvals a
         JOIN appointment_grants g ON g.grant_id = a.grant_id WHERE a.id = ?1",
            [approval],
            authority_from_row,
        )
        .optional()
}

pub(crate) fn check_authority(
    connection: &Connection,
    authority: &AppointmentAuthority,
    now: i64,
) -> Result<(), Error> {
    let appointment = load_appointment(connection, &authority.appointment_id)?;
    require_current(&appointment, authority.epoch, now)
}

pub(crate) fn check_grant_authority(
    connection: &Connection,
    grant: &str,
    now: i64,
) -> Result<(), Error> {
    if let Some(authority) = grant_authority(connection, grant)? {
        check_authority(connection, &authority, now)?;
    }
    Ok(())
}

pub(crate) fn check_plan_scope(
    connection: &Connection,
    grant: &str,
    plan: &ExecutionPlan,
) -> Result<(), Error> {
    if let Some(authority) = grant_authority(connection, grant)? {
        let appointment = load_appointment(connection, &authority.appointment_id)?;
        if plan.budget_id != appointment.budget_id
            || plan.native_target.device != appointment.device
            || plan.native_target.physical_id != appointment.physical_id
        {
            return Err(Error::AppointmentScopeMismatch);
        }
    }
    Ok(())
}

fn load_cutoff(
    connection: &Connection,
    appointment_id: &str,
    state: AppointmentState,
) -> rusqlite::Result<Option<(CutoffReceipt, Option<i64>)>> {
    connection
        .query_row(
            "SELECT epoch, recorded_at, connector_ack_at FROM appointment_cutoffs
         WHERE appointment_id = ?1 AND state = ?2",
            params![appointment_id, state.label()],
            |row| {
                Ok((
                    CutoffReceipt {
                        appointment_id: appointment_id.into(),
                        state,
                        epoch: row.get(0)?,
                        recorded_at: row.get(1)?,
                    },
                    row.get(2)?,
                ))
            },
        )
        .optional()
}

fn cancel_unstarted(
    tx: &Transaction<'_>,
    appointment: &StoredAppointment,
    now: i64,
    one_off_case: Option<&str>,
) -> Result<(), Error> {
    let mut one_off = tx.prepare(
        "UPDATE case_start_grants SET revoked = 1
         WHERE principal = ?1 AND (?5 IS NULL OR case_id = ?5)
           AND case_id IN (SELECT id FROM decision_cases
                           WHERE owner = ?2 AND purpose = ?3 AND target = ?4)
           AND NOT EXISTS (SELECT 1 FROM appointment_grants
                           WHERE grant_id = case_start_grants.id)
         RETURNING id",
    )?;
    let mut grants = one_off
        .query_map(
            params![
                appointment.principal,
                appointment.owner,
                appointment.purpose,
                appointment.target_id,
                one_off_case,
            ],
            |row| row.get::<_, String>(0),
        )?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut bound =
        tx.prepare("SELECT grant_id FROM appointment_grants WHERE appointment_id = ?1")?;
    for grant in bound.query_map([&appointment.authority.appointment_id], |row| row.get(0))? {
        grants.push(grant?);
    }

    let mut cancel = tx.prepare(
        "UPDATE execution_outbox SET cancelled_at = MAX(prepared_at, ?2)
         WHERE started_at IS NULL AND cancelled_at IS NULL
           AND approval_id IN (SELECT id FROM case_approvals WHERE grant_id = ?1)
         RETURNING id",
    )?;
    for grant in grants {
        let ids = cancel
            .query_map(params![grant, now], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        for id in ids {
            execution::close_claim(tx, &id)?;
        }
    }
    Ok(())
}

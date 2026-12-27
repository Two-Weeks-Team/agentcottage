//! Explicit local delegation of the C6b free-space read-gap role.

use crate::{AppointmentAuthority, Error, FixtureCaller, Ledger, Window, appointment, team_wire};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

/// The existing authorized sampling scope for the free-space read-gap signal.
/// The local owner supplies the opaque registration identity and generation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadGapScope {
    pub device: String,
    pub physical_id: String,
    pub registration: String,
    pub generation: String,
    /// The authorized volume UUID, in canonical lowercase form.
    pub volume: String,
}

impl ReadGapScope {
    fn validate(&self) -> Result<(), Error> {
        let valid_ids = [
            &self.device,
            &self.physical_id,
            &self.registration,
            &self.generation,
        ]
        .into_iter()
        .all(|id| team_wire::identifier(id));
        let volume = self.volume.as_bytes();
        let valid_volume = volume.len() == 36
            && volume.iter().enumerate().all(|(index, byte)| {
                if matches!(index, 8 | 13 | 18 | 23) {
                    *byte == b'-'
                } else {
                    matches!(byte, b'0'..=b'9' | b'a'..=b'f')
                }
            })
            && volume.iter().any(|byte| !matches!(byte, b'-' | b'0'));
        if !valid_ids || !valid_volume {
            return Err(Error::AppointmentScopeMismatch);
        }
        Ok(())
    }
}

/// Private current delegation metadata. This is scoped evidence for the
/// local parent, and confers no system or phone approval authority.
#[derive(Debug, Serialize)]
pub struct ReadGapAssignment {
    pub epoch: i64,
    pub actor: String,
    pub appointment: AppointmentAuthority,
    pub window: Window,
}

impl Ledger {
    /// Explicitly assign C6b observation and suggestion to a current team
    /// member. The owner must end the previous assignment for this Mac first.
    pub fn assign_read_gap(
        &mut self,
        owner: &FixtureCaller,
        id: &str,
        appointment: &AppointmentAuthority,
        scope: &ReadGapScope,
        window: Window,
        now: i64,
    ) -> Result<i64, Error> {
        scope.validate()?;
        if !team_wire::identifier(id) || now < 0 || window.from < now || window.from >= window.until
        {
            return Err(Error::AppointmentScopeMismatch);
        }
        let tx = self.write_transaction()?;
        let (_, term) = appointment::read_gap_team_member(
            &tx,
            owner,
            appointment,
            (&scope.device, &scope.physical_id),
            now,
        )?;
        if window.until > term.until {
            return Err(Error::AppointmentScopeMismatch);
        }
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS read_gap_assignments (
                epoch INTEGER PRIMARY KEY AUTOINCREMENT,
                id TEXT NOT NULL UNIQUE,
                owner TEXT NOT NULL,
                device TEXT NOT NULL,
                physical_id TEXT NOT NULL,
                scope TEXT NOT NULL,
                appointment_id TEXT NOT NULL,
                appointment_epoch INTEGER NOT NULL,
                issued_at INTEGER NOT NULL,
                valid_from INTEGER NOT NULL,
                valid_until INTEGER NOT NULL,
                revoked_at INTEGER CHECK(revoked_at >= issued_at),
                CHECK(issued_at <= valid_from AND valid_from < valid_until),
                FOREIGN KEY(appointment_id,appointment_epoch) REFERENCES appointments(id,issued_epoch)
            );
            CREATE UNIQUE INDEX IF NOT EXISTS one_read_gap_assignment_per_mac
                ON read_gap_assignments(owner,device,physical_id) WHERE revoked_at IS NULL;",
        )?;
        let scope_key = serde_json::to_string(scope).map_err(|_| Error::InvalidTransition)?;
        let epoch = tx.query_row(
            "INSERT INTO read_gap_assignments(id,owner,device,physical_id,scope,appointment_id,
                                               appointment_epoch,issued_at,valid_from,valid_until)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10) RETURNING epoch",
            params![
                id,
                owner.0,
                scope.device,
                scope.physical_id,
                scope_key,
                appointment.appointment_id,
                appointment.epoch,
                now,
                window.from,
                window.until
            ],
            |row| row.get(0),
        )?;
        tx.commit()?;
        Ok(epoch)
    }

    /// End the C6b assignment without changing the underlying team role.
    pub fn revoke_read_gap(
        &mut self,
        owner: &FixtureCaller,
        id: &str,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        if !tx.table_exists(None, "read_gap_assignments")?
            || tx.execute(
                "UPDATE read_gap_assignments SET revoked_at=COALESCE(revoked_at,?3)
                 WHERE id=?1 AND owner=?2 AND issued_at<=?3 AND (revoked_at IS NULL OR revoked_at<=?3)",
                params![id, owner.0, now],
            )? != 1
        {
            return Err(Error::AppointmentUnavailable);
        }
        tx.commit()?;
        Ok(())
    }

    /// Read one exact scope in a single snapshot with its underlying
    /// appointment. An expected epoch binds a recheck to an earlier reply.
    pub fn current_read_gap(
        &self,
        owner: &FixtureCaller,
        scope: &ReadGapScope,
        expected_epoch: Option<i64>,
        now: i64,
    ) -> Result<Option<ReadGapAssignment>, Error> {
        scope.validate()?;
        let tx = self.connection.unchecked_transaction()?;
        if !tx.table_exists(None, "read_gap_assignments")? {
            return Ok(None);
        }
        let scope_key = serde_json::to_string(scope).map_err(|_| Error::InvalidTransition)?;
        let assignment = tx
            .query_row(
                "SELECT epoch,appointment_id,appointment_epoch,valid_from,valid_until
             FROM read_gap_assignments
             WHERE owner=?1 AND device=?2 AND physical_id=?3 AND scope=?4 AND revoked_at IS NULL
               AND valid_from<=?5 AND ?5<valid_until AND (?6 IS NULL OR epoch=?6)",
                params![
                    owner.0,
                    scope.device,
                    scope.physical_id,
                    scope_key,
                    now,
                    expected_epoch
                ],
                |row| {
                    Ok((
                        row.get(0)?,
                        AppointmentAuthority {
                            appointment_id: row.get(1)?,
                            epoch: row.get(2)?,
                        },
                        Window {
                            from: row.get(3)?,
                            until: row.get(4)?,
                        },
                    ))
                },
            )
            .optional()?;
        let Some((epoch, appointment, window)) = assignment else {
            return Ok(None);
        };
        let actor = match appointment::read_gap_team_member(
            &tx,
            owner,
            &appointment,
            (&scope.device, &scope.physical_id),
            now,
        ) {
            Ok((actor, _)) => actor,
            Err(
                Error::AppointmentUnavailable
                | Error::AppointmentInactive
                | Error::AppointmentScopeMismatch
                | Error::CaseDenied,
            ) => return Ok(None),
            Err(error) => return Err(error),
        };
        Ok(Some(ReadGapAssignment {
            epoch,
            actor,
            appointment,
            window,
        }))
    }
}

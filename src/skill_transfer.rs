//! One inert, bundled checklist. The active row is a profile-local overlay:
//! no existing artifact, profile file, permission or route is modified.
use crate::{
    AppointmentAuthority, Destination, Error, FixtureCaller, Ledger, appointment, sha256,
    team_bridge::TeamExtensions,
};
use rusqlite::{OptionalExtension, Transaction, params};

const CHECKLIST: &[u8] = include_bytes!("../fixtures/skill-checklist-v1.json");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkillPlan {
    pub id: String,
    pub assignment: AppointmentAuthority,
    pub destination: Destination,
    pub digest: [u8; 32],
    pub version: i64,
    pub expires_at: i64,
    pub added_permissions: Vec<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct SkillReceipt {
    pub plan: SkillPlan,
    pub imported_at: i64,
}

impl SkillPlan {
    /// The fixture adapter uses the verified principal as the local profile.
    fn validate(&self, tx: &Transaction<'_>, now: i64) -> Result<String, Error> {
        if self.version != 1
            || self.digest != sha256(CHECKLIST)
            || !self.added_permissions.is_empty()
            || self.id.trim().is_empty()
        {
            return Err(Error::ArtifactMismatch);
        }
        if now >= self.expires_at || !crate::team_schema(tx)? {
            return Err(Error::ApprovalInactive);
        }
        appointment::current_team_member(tx, &self.assignment, now)?;
        tx.query_row(
            "SELECT r.owner FROM appointments a JOIN roles r ON r.id=a.role_id
             WHERE a.id=?1 AND r.id='reviewer' AND a.principal=?2 AND r.device=?3
             AND a.valid_until>=?4",
            params![
                self.assignment.appointment_id,
                self.destination.profile,
                self.destination.device,
                self.expires_at
            ],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::AppointmentScopeMismatch)
    }

    fn binding(&self) -> [u8; 32] {
        sha256(
            &serde_json::to_vec(&(
                &self.id,
                &self.assignment,
                &self.destination.device,
                &self.destination.profile,
                self.digest,
                self.version,
                self.expires_at,
                &self.added_permissions,
            ))
            .expect("fixed plan"),
        )
    }
}

fn install(tx: &Transaction<'_>) -> Result<(), Error> {
    tx.execute_batch("CREATE TABLE IF NOT EXISTS team_skill_plans(
        id TEXT PRIMARY KEY NOT NULL,
        binding BLOB NOT NULL, digest BLOB NOT NULL,
        appointment TEXT NOT NULL REFERENCES team_admissions(appointment_id),
        device TEXT NOT NULL, profile TEXT NOT NULL,
        previewed INTEGER NOT NULL, expires INTEGER NOT NULL CHECK(expires>previewed),
        approved INTEGER CHECK(approved>=previewed AND approved<expires),
        imported INTEGER CHECK(approved IS NOT NULL AND imported>=approved AND imported<expires OR imported IS NULL),
        revoked INTEGER CHECK(revoked>=COALESCE(imported,approved,previewed))
    );")?;
    crate::install_write_fence(tx)?;
    Ok(())
}

impl Ledger {
    /// Preview records the exact plan but grants no consent. Only the owner
    /// can review it; a tampered file with a matching self-hash is still refused.
    pub fn preview_skill(
        &mut self,
        caps: &TeamExtensions,
        owner: &FixtureCaller,
        plan: &SkillPlan,
        bytes: &[u8],
        now: i64,
    ) -> Result<&'static [u8], Error> {
        caps.require_skill()?;
        if bytes != CHECKLIST {
            return Err(Error::DigestMismatch);
        }
        let tx = self.write_transaction()?;
        if plan.validate(&tx, now)? != owner.0 {
            return Err(Error::ApprovalInactive);
        }
        install(&tx)?;
        tx.execute(
            "INSERT INTO team_skill_plans(id,binding,appointment,device,profile,previewed,expires,digest)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
             params![plan.id,plan.binding(),plan.assignment.appointment_id,plan.destination.device,plan.destination.profile,now,plan.expires_at,plan.digest],
        )?;
        tx.commit()?;
        Ok(CHECKLIST)
    }

    pub fn approve_skill(
        &mut self,
        caps: &TeamExtensions,
        owner: &FixtureCaller,
        plan: &SkillPlan,
        now: i64,
    ) -> Result<(), Error> {
        caps.require_skill()?;
        let tx = self.write_transaction()?;
        if plan.validate(&tx, now)? != owner.0 || !tx.table_exists(None, "team_skill_plans")? {
            return Err(Error::ApprovalInactive);
        }
        let changed = tx.execute(
            "UPDATE team_skill_plans SET approved=COALESCE(approved,?3)
              WHERE id=?1 AND binding=?2 AND revoked IS NULL AND COALESCE(approved,previewed)<=?3",
            params![plan.id, plan.binding(), now],
        )?;
        if changed != 1 {
            return Err(Error::ApprovalInactive);
        }
        tx.commit()?;
        Ok(())
    }

    /// Cancelling an applied plan removes only its overlay. Recovery remains
    /// available to its owner after expiry, disconnection or role cutoff.
    pub fn cancel_skill(
        &mut self,
        owner: &FixtureCaller,
        plan: &SkillPlan,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        if !tx.table_exists(None, "team_skill_plans")? {
            return Err(Error::ApprovalInactive);
        }
        let changed = tx.execute(
            "UPDATE team_skill_plans SET revoked=COALESCE(revoked,?3)
            WHERE id=?1 AND binding=?2 AND COALESCE(revoked,imported,approved,previewed)<=?3
            AND appointment IN (SELECT a.id FROM appointments a JOIN roles r ON r.id=a.role_id WHERE r.owner=?4)",
            params![plan.id, plan.binding(), now, owner.0],
        )?;
        if changed != 1 {
            return Err(Error::ApprovalInactive);
        }
        tx.commit()?;
        Ok(())
    }

    pub fn import_skill(
        &mut self,
        caps: &TeamExtensions,
        recipient: &FixtureCaller,
        plan: &SkillPlan,
        bytes: &[u8],
        now: i64,
    ) -> Result<SkillReceipt, Error> {
        caps.require_skill()?;
        if bytes != CHECKLIST {
            return Err(Error::DigestMismatch);
        }
        let tx = self.write_transaction()?;
        plan.validate(&tx, now)?;
        if recipient.0 != plan.destination.profile || !tx.table_exists(None, "team_skill_plans")? {
            return Err(Error::ApprovalInactive);
        }
        let at = tx
            .query_row(
                "UPDATE team_skill_plans SET imported=COALESCE(imported,?3)
                WHERE id=?1 AND binding=?2 AND approved<=?3 AND (imported IS NULL OR imported<=?3)
                AND revoked IS NULL AND NOT EXISTS (
                    SELECT 1 FROM team_skill_plans p WHERE p.id<>?1 AND p.device=?4 AND p.profile=?5
                    AND p.imported IS NOT NULL AND p.expires>?3 AND p.revoked IS NULL)
                RETURNING imported",
                params![
                    plan.id,
                    plan.binding(),
                    now,
                    plan.destination.device,
                    plan.destination.profile
                ],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(Error::ApprovalInactive)?;
        tx.commit()?;
        Ok(SkillReceipt {
            plan: plan.clone(),
            imported_at: at,
        })
    }

    pub fn read_skill(
        &self,
        recipient: &FixtureCaller,
        destination: &Destination,
        now: i64,
    ) -> Result<Option<&'static [u8]>, Error> {
        if recipient.0 != destination.profile {
            return Err(Error::AppointmentScopeMismatch);
        }
        let tx = self.connection.unchecked_transaction()?;
        if !tx.table_exists(None, "team_skill_plans")? {
            return Ok(None);
        }
        let visible: bool = tx.query_row(
            "SELECT EXISTS(
            SELECT 1 FROM team_skill_plans p JOIN appointments a ON a.id=p.appointment
            JOIN roles r ON r.id=a.role_id JOIN team_admissions t ON t.appointment_id=a.id
            WHERE p.profile=?1 AND p.device=?2 AND p.digest=?4 AND p.imported<=?3 AND p.expires>?3 AND p.revoked IS NULL
              AND a.principal=p.profile AND r.device=p.device AND r.id='reviewer'
              AND a.state='active' AND a.issued_epoch=r.epoch AND t.epoch=r.epoch
              AND a.valid_from<=?3 AND ?3<a.valid_until)",
              params![destination.profile, destination.device, now, sha256(CHECKLIST)],
            |r| r.get(0),
        )?;
        Ok(visible.then_some(CHECKLIST))
    }
}

use crate::{Error, Ledger, Window};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    pub device: String,
    pub profile: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactSpec {
    pub item: String,
    pub version: i64,
    pub digest: [u8; 32],
    pub destination: Destination,
}

#[derive(Debug, Clone)]
pub struct Approval {
    pub id: String,
    pub artifact: ArtifactSpec,
    pub window: Window,
    pub epoch: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactReceipt {
    pub approval_id: String,
    pub applied_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ApplyOutcome {
    Applied(ArtifactReceipt),
    Replay(ArtifactReceipt),
}

pub fn sha256(payload: &[u8]) -> [u8; 32] {
    Sha256::digest(payload).into()
}

impl Ledger {
    /// Changes the active policy epoch for one fixture destination.
    pub fn set_artifact_epoch(&self, destination: &Destination, epoch: i64) -> Result<(), Error> {
        let changed = self.connection.execute(
            "INSERT INTO artifact_epochs (device, profile, epoch) VALUES (?1, ?2, ?3)
             ON CONFLICT (device, profile) DO UPDATE SET epoch = excluded.epoch
             WHERE excluded.epoch >= artifact_epochs.epoch",
            params![destination.device, destination.profile, epoch],
        )?;
        if changed == 0 {
            return Err(Error::EpochRegression);
        }
        Ok(())
    }

    /// Prepares an immutable item version for one exact fixture destination.
    pub fn prepare_artifact(&mut self, spec: &ArtifactSpec, payload: &[u8]) -> Result<(), Error> {
        if sha256(payload) != spec.digest {
            return Err(Error::DigestMismatch);
        }
        let tx = self.write_transaction()?;
        tx.execute(
            "INSERT INTO artifact_contents (item, version, digest, payload)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (item, version) DO NOTHING",
            params![spec.item, spec.version, spec.digest.as_slice(), payload],
        )?;
        let changed = tx.execute(
            "INSERT INTO prepared_artifacts (item, version, device, profile)
             SELECT item, version, ?3, ?4 FROM artifact_contents
             WHERE item = ?1 AND version = ?2 AND digest = ?5 AND payload = ?6",
            params![
                spec.item,
                spec.version,
                spec.destination.device,
                spec.destination.profile,
                spec.digest.as_slice(),
                payload,
            ],
        )?;
        if changed == 0 {
            return Err(Error::ArtifactMismatch);
        }
        tx.commit()?;
        Ok(())
    }

    /// Records the fixture approval authority's grant against an existing preparation.
    pub fn approve_artifact(&self, approval: &Approval) -> Result<(), Error> {
        let spec = &approval.artifact;
        let changed = self.connection.execute(
            "INSERT INTO artifact_approvals
                (id, item, version, device, profile, valid_from, valid_until, epoch)
             SELECT ?1, p.item, p.version, p.device, p.profile, ?2, ?3, ?4
             FROM prepared_artifacts p JOIN artifact_contents c USING (item, version)
             WHERE p.item = ?5 AND p.version = ?6 AND c.digest = ?7
               AND p.device = ?8 AND p.profile = ?9",
            params![
                approval.id,
                approval.window.from,
                approval.window.until,
                approval.epoch,
                spec.item,
                spec.version,
                spec.digest.as_slice(),
                spec.destination.device,
                spec.destination.profile,
            ],
        )?;
        if changed == 0 {
            return Err(Error::ArtifactMismatch);
        }
        Ok(())
    }

    pub fn revoke_artifact_approval(&self, id: &str) -> Result<(), Error> {
        let changed = self.connection.execute(
            "UPDATE artifact_approvals SET revoked = 1 WHERE id = ?1",
            [id],
        )?;
        if changed == 0 {
            return Err(Error::ApprovalInactive);
        }
        Ok(())
    }

    pub fn apply_artifact(
        &mut self,
        approval_id: &str,
        spec: &ArtifactSpec,
        payload: &[u8],
        now: i64,
    ) -> Result<ApplyOutcome, Error> {
        if sha256(payload) != spec.digest {
            return Err(Error::DigestMismatch);
        }

        let tx = self.write_transaction()?;
        let (matches, active): (bool, bool) = tx
            .query_row(
                "SELECT a.item = ?2 AND a.version = ?3 AND c.digest = ?4
                            AND a.device = ?5 AND a.profile = ?6 AND c.payload = ?7,
                        a.revoked = 0 AND a.valid_from <= ?8 AND ?8 < a.valid_until
                            AND EXISTS (
                                SELECT 1 FROM artifact_epochs e WHERE e.device = a.device
                                    AND e.profile = a.profile AND e.epoch = a.epoch
                            )
                 FROM artifact_approvals a JOIN artifact_contents c USING (item, version)
                 WHERE a.id = ?1",
                params![
                    approval_id,
                    spec.item,
                    spec.version,
                    spec.digest.as_slice(),
                    spec.destination.device,
                    spec.destination.profile,
                    payload,
                    now,
                ],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(Error::ApprovalInactive)?;
        if !matches {
            return Err(Error::ArtifactMismatch);
        }

        let prior = tx
            .query_row(
                "SELECT approval_id, applied_at FROM artifact_effects
                 WHERE item = ?1 AND version = ?2 AND device = ?3 AND profile = ?4",
                params![
                    spec.item,
                    spec.version,
                    spec.destination.device,
                    spec.destination.profile
                ],
                |row| {
                    Ok(ArtifactReceipt {
                        approval_id: row.get(0)?,
                        applied_at: row.get(1)?,
                    })
                },
            )
            .optional()?;
        if let Some(receipt) = prior {
            if receipt.approval_id == approval_id {
                return Ok(ApplyOutcome::Replay(receipt));
            }
            return Err(Error::ArtifactAlreadyInstalled);
        }
        if !active {
            return Err(Error::ApprovalInactive);
        }

        // The effect row is also the durable record that the approval was consumed.
        tx.execute(
            "INSERT INTO artifact_effects
                (item, version, device, profile, approval_id, applied_at, payload)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                spec.item,
                spec.version,
                spec.destination.device,
                spec.destination.profile,
                approval_id,
                now,
                payload,
            ],
        )?;
        tx.commit()?;
        Ok(ApplyOutcome::Applied(ArtifactReceipt {
            approval_id: approval_id.into(),
            applied_at: now,
        }))
    }

    pub fn artifact_effect_count(&self) -> Result<i64, Error> {
        Ok(self
            .connection
            .query_row("SELECT COUNT(*) FROM artifact_effects", [], |row| {
                row.get(0)
            })?)
    }

    pub fn installed_payload(
        &self,
        item: &str,
        version: i64,
        destination: &Destination,
    ) -> Result<Option<Vec<u8>>, Error> {
        Ok(self
            .connection
            .query_row(
                "SELECT payload FROM artifact_effects
                 WHERE item = ?1 AND version = ?2 AND device = ?3 AND profile = ?4",
                params![item, version, destination.device, destination.profile],
                |row| row.get(0),
            )
            .optional()?)
    }
}

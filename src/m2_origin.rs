mod adapter;
mod anchor;
mod disposition;
mod evidence;
pub(crate) mod handoff;
mod readback;
mod receiver;
mod registration;
mod target;

pub use adapter::*;
pub use anchor::*;
pub use disposition::*;
pub use evidence::*;
pub use handoff::*;
pub use readback::*;
pub use receiver::M2Receiver;
pub use registration::*;

use crate::{
    Error, ExecutionIntent, ExecutionRequest, FixtureCaller, Ledger, StartAttempt, TargetSnapshot,
    appointment, execution, sha256,
};
use ed25519_dalek::SigningKey;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const START_SECONDS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2ObservedCheckout {
    pub canonical_worktree: PathBuf,
    pub baseline_head: String,
    pub digest: [u8; 32],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Preparation {
    pub anchor_digest: [u8; 32],
    pub receiver_nonce: [u8; 32],
    pub receiver_journal: PathBuf,
    pub checkout: M2ObservedCheckout,
    pub prepared_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2BaselineProof {
    pub anchor_digest: [u8; 32],
    pub preparation_digest: [u8; 32],
    pub checkout: M2ObservedCheckout,
    pub observed_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2StartRequest {
    pub anchor_digest: [u8; 32],
    pub preparation_digest: [u8; 32],
    pub request_id: [u8; 32],
    pub epoch: i64,
    pub issued_at: i64,
    pub expires_at: i64,
    pub checkout: M2ObservedCheckout,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2StartReceipt {
    pub anchor_digest: [u8; 32],
    pub signer_pin: [u8; 32],
    pub preparation_digest: [u8; 32],
    pub baseline_digest: [u8; 32],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_digest: Option<[u8; 32]>,
    pub request_digest: [u8; 32],
    pub request_id: [u8; 32],
    pub receiver_nonce: [u8; 32],
    pub execution_id: String,
    pub epoch: i64,
    pub issued_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum M2StartAttempt {
    Issued(Vec<u8>),
    /// Exact historical bytes. A replay cannot authorize another start.
    Replay(Vec<u8>),
    /// Original owner-signed stale epoch refusal.
    Revoked {
        receipt: Vec<u8>,
        /// An already-issued start is historical and remains subject to reconciliation.
        issued_start_digest: Option<[u8; 32]>,
    },
}

impl Ledger {
    /// Admits an executor preparation and independently signed baseline on the trusted origin.
    /// The adapter supplies the authenticated connection and the origin clock.
    pub fn prepare_m2_origin(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        preparation: &M2Envelope,
        baseline: &M2Envelope,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<ExecutionIntent, Error> {
        let (prepared, observed) = verify_preparation(anchor, preparation, baseline)?;
        let scope = &anchor.scope;
        let tx = self.write_transaction()?;
        require_origin(&tx, anchor, connection)?;
        registration::require_enrolled_anchor(&tx, anchor)?;
        let preparation_digest = preparation.digest();
        let baseline_digest = baseline.digest();
        if let Some(existing) = load_preparation(&tx, &scope.execution.id)? {
            existing.verify_evidence(anchor)?;
            if existing.preparation_digest != preparation_digest
                || existing.baseline_digest != baseline_digest
            {
                return Err(Error::M2PreparationMismatch);
            }
            let execution = execution::require_execution(&tx, &scope.execution.id)?;
            if execution.cancelled_at.is_some() {
                return Err(Error::M2PreparationCancelled);
            }
            let now = clock()?;
            require_lease(anchor, now)?;
            execution::require_intent_access(&tx, &execution, now)?;
            return Ok(execution.intent);
        }
        let now = clock()?;
        require_lease(anchor, now)?;
        if observed.observed_at > now {
            return Err(Error::M2PreparationMismatch);
        }
        if execution::load_execution(&tx, &scope.execution.id)?.is_some() {
            return Err(Error::M2PreparationMismatch);
        }

        let executor = FixtureCaller::from_trusted_adapter(&scope.actors.executor);
        let target = approved_target(anchor);
        let intent = execution::prepare_execution_on(
            &tx,
            &executor,
            &scope.execution,
            &target,
            &[&scope.connection.route_id],
            now,
        )?;
        let execution = execution::require_execution(&tx, &scope.execution.id)?;
        if execution.owner != scope.actors.owner
            || execution.observer != scope.actors.observer
            || execution.max_units != 0
            || execution.intent.effect_digest != scope.checkout.after_digest
            || appointment::approval_authority(&tx, &scope.execution.approval_id)?.as_ref()
                != Some(&scope.authority)
        {
            return Err(Error::M2PreparationMismatch);
        }
        tx.execute(
            "INSERT INTO m2_origin_preparations
                (execution_id, anchor_digest, signer_pin, preparation_digest, receiver_nonce,
                 baseline_digest, preparation_envelope, baseline_envelope, ready_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                scope.execution.id,
                anchor.digest(),
                anchor.pin,
                preparation_digest,
                prepared.receiver_nonce,
                baseline_digest,
                anchor::encode(preparation)?,
                anchor::encode(baseline)?,
                now,
            ],
        )?;
        let commit_time = clock()?;
        if commit_time < now {
            return Err(Error::M2RequestExpired);
        }
        require_lease(anchor, commit_time)?;
        tx.commit()?;
        Ok(intent)
    }

    /// Consumes one fresh authenticated start and stores the exact signed receipt in the same commit.
    /// The clock belongs to the trusted origin adapter and is sampled under the write lock.
    pub fn issue_m2_start(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        envelope: &M2Envelope,
        owner_key: &SigningKey,
        route_proof: &M2Envelope,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<M2StartAttempt, Error> {
        if owner_key.verifying_key().to_bytes() != anchor.keys.owner {
            return Err(Error::M2SignatureDenied);
        }
        let request: M2StartRequest =
            anchor::open(M2_REQUEST_DOMAIN, envelope, &anchor.keys.executor)?;
        let tx = self.write_transaction()?;
        require_origin(&tx, anchor, connection)?;
        let prepared = require_preparation(&tx, anchor)?;
        validate_request(anchor, &prepared, &request)?;

        let historical = recover_on(&tx, anchor, &prepared, &request, envelope)?;
        let issued_start_digest = historical.as_deref().map(sha256);
        if let Some(stored) = disposition::load_denial(&tx, &request, envelope)? {
            if stored.kind == "offline" {
                return Err(Error::M2OfflineFinal);
            }
            let route = anchor::decode_envelope(&stored.route_evidence)?;
            let denial = disposition::verify_revocation(
                anchor,
                envelope,
                &request,
                &route,
                &stored.receipt,
            )?;
            if denial.issued_start_digest.is_some()
                && denial.issued_start_digest != issued_start_digest
            {
                return Err(Error::M2ReceiptUnavailable);
            }
            return Ok(M2StartAttempt::Revoked {
                receipt: stored.receipt,
                issued_start_digest,
            });
        }
        let cutoff = disposition::current_cutoff(&tx, anchor)?;
        if cutoff.is_none()
            && let Some(bytes) = historical
        {
            return Ok(M2StartAttempt::Replay(bytes));
        }
        let now = clock()?;
        require_fresh(&request, now)?;
        let request_digest = envelope.digest();
        evidence::verify_route(
            anchor,
            connection,
            route_proof,
            request_digest,
            true,
            request.issued_at..request.expires_at,
            now,
        )?;
        if let Some((current_epoch, cutoff_at)) = cutoff {
            if cutoff_at > now {
                return Err(Error::M2RequestExpired);
            }
            let denial = M2RevocationDenial {
                anchor_digest: anchor.digest(),
                preparation_digest: prepared.preparation_digest,
                request_id: request.request_id,
                request_digest,
                requested_epoch: request.epoch,
                current_epoch,
                cutoff_at,
                refused_at: now,
                route_digest: route_proof.digest(),
                issued_start_digest,
            };
            let bytes = anchor::encode(&evidence::sign(M2_REVOCATION_DOMAIN, &denial, owner_key)?)?;
            disposition::store_denial(
                &tx,
                anchor,
                &request,
                envelope,
                "revoked",
                &bytes,
                route_proof,
            )?;
            tx.commit()?;
            return Ok(M2StartAttempt::Revoked {
                receipt: bytes,
                issued_start_digest,
            });
        }
        let scope = &anchor.scope;
        let outcome = execution::consume_execution_start_on(
            &tx,
            &FixtureCaller::from_trusted_adapter(&scope.actors.executor),
            &scope.execution,
            &approved_target(anchor),
            now,
        )?;
        let StartAttempt::Started(start) = outcome else {
            return Err(Error::M2RequestConflict);
        };
        if start.authority.as_ref() != Some(&scope.authority) {
            return Err(Error::M2RequestConflict);
        }

        let receipt = M2StartReceipt {
            anchor_digest: anchor.digest(),
            signer_pin: anchor.pin,
            preparation_digest: prepared.preparation_digest,
            baseline_digest: prepared.baseline_digest,
            route_digest: Some(route_proof.digest()),
            request_digest,
            request_id: request.request_id,
            receiver_nonce: prepared.receiver_nonce,
            execution_id: start.execution_id,
            epoch: request.epoch,
            issued_at: start.started_at,
            expires_at: request.expires_at,
        };
        let bytes = anchor::encode(&evidence::sign(M2_RECEIPT_DOMAIN, &receipt, owner_key)?)?;
        tx.execute(
            "INSERT INTO m2_origin_starts
                (execution_id, request_id, request_digest, request_envelope, receipt, receipt_digest, route_evidence)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![scope.execution.id, request.request_id, request_digest,
                anchor::encode(envelope)?, bytes, sha256(&bytes), anchor::encode(route_proof)?],
        )?;
        let commit_time = clock()?;
        if commit_time < now {
            return Err(Error::M2RequestExpired);
        }
        require_fresh(&request, commit_time)?;
        evidence::verify_route(
            anchor,
            connection,
            route_proof,
            request_digest,
            true,
            request.issued_at..request.expires_at,
            commit_time,
        )?;
        tx.commit()?;
        Ok(M2StartAttempt::Issued(bytes))
    }

    /// Returns the original signed bytes for the exact historical request, including after expiration.
    pub fn recover_m2_start(
        &self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        envelope: &M2Envelope,
    ) -> Result<Vec<u8>, Error> {
        let request: M2StartRequest =
            anchor::open(M2_REQUEST_DOMAIN, envelope, &anchor.keys.executor)?;
        let tx = self.connection.unchecked_transaction()?;
        require_origin(&tx, anchor, connection)?;
        let prepared = require_preparation(&tx, anchor)?;
        validate_request(anchor, &prepared, &request)?;
        recover_on(&tx, anchor, &prepared, &request, envelope)?.ok_or(Error::M2ReceiptUnavailable)
    }
}

fn require_archived_delivery(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
    delivery: M2Delivery<'_>,
) -> Result<(), Error> {
    let prepared = require_preparation(connection, anchor)?;
    let request = anchor::open(M2_REQUEST_DOMAIN, delivery.request, &anchor.keys.executor)?;
    validate_request(anchor, &prepared, &request)?;
    let archived = recover_on(connection, anchor, &prepared, &request, delivery.request)?;
    if archived.as_deref() != Some(delivery.start) {
        return Err(Error::M2ReceiptUnavailable);
    }
    Ok(())
}

pub(crate) fn require_unanchored(
    connection: &Connection,
    request: &ExecutionRequest,
) -> Result<(), Error> {
    let enrolled: bool = connection.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM m2_origin_preparations m
            JOIN execution_outbox e ON e.id = m.execution_id
            WHERE m.execution_id = ?1 OR e.approval_id = ?2
        ) OR EXISTS (
            SELECT 1 FROM m2_origin_enrollment m
            LEFT JOIN case_approvals a ON a.id = ?2
            WHERE m.execution_id = ?1 OR m.approval_id = ?2 OR m.grant_id = a.grant_id
        )",
        params![request.id, request.approval_id],
        |row| row.get(0),
    )?;
    if enrolled {
        return Err(Error::M2SignedStartRequired);
    }
    Ok(())
}

fn require_origin(
    ledger: &Connection,
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
) -> Result<(), Error> {
    if *connection != anchor.scope.connection {
        return Err(Error::M2OriginMismatch);
    }
    let path = Path::new(ledger.path().ok_or(Error::M2OriginMismatch)?);
    if path != anchor.scope.origin_journal || path.canonicalize().ok().as_deref() != Some(path) {
        return Err(Error::M2OriginMismatch);
    }
    Ok(())
}

fn approved_target(anchor: &VerifiedM2Anchor) -> TargetSnapshot {
    TargetSnapshot {
        id: anchor.scope.checkout.target_id.clone(),
        digest: anchor.scope.checkout.before_digest,
    }
}

fn matches_checkout(anchor: &VerifiedM2Anchor, observed: &M2ObservedCheckout) -> bool {
    let expected = &anchor.scope.checkout;
    observed.canonical_worktree == expected.canonical_worktree
        && observed.baseline_head == expected.baseline_head
        && observed.digest == expected.before_digest
}

fn verify_preparation(
    anchor: &VerifiedM2Anchor,
    preparation: &M2Envelope,
    baseline: &M2Envelope,
) -> Result<(M2Preparation, M2BaselineProof), Error> {
    let prepared: M2Preparation =
        anchor::open(M2_PREPARATION_DOMAIN, preparation, &anchor.keys.executor)?;
    let observed: M2BaselineProof =
        anchor::open(M2_BASELINE_DOMAIN, baseline, &anchor.keys.observer)?;
    if prepared.anchor_digest != anchor.digest()
        || observed.anchor_digest != anchor.digest()
        || observed.preparation_digest != preparation.digest()
        || prepared.receiver_nonce == [0; 32]
        || prepared.receiver_journal != anchor.scope.receiver_journal
        || prepared.prepared_at < anchor.scope.lease.from
        || observed.observed_at < prepared.prepared_at
        || observed.observed_at >= anchor.scope.lease.until
        || !matches_checkout(anchor, &prepared.checkout)
        || prepared.checkout != observed.checkout
    {
        return Err(Error::M2PreparationMismatch);
    }
    Ok((prepared, observed))
}

fn require_lease(anchor: &VerifiedM2Anchor, now: i64) -> Result<(), Error> {
    let lease = anchor.scope.lease;
    if !(lease.from..lease.until).contains(&now) {
        return Err(Error::M2RequestExpired);
    }
    Ok(())
}

fn validate_request(
    anchor: &VerifiedM2Anchor,
    prepared: &StoredPreparation,
    request: &M2StartRequest,
) -> Result<(), Error> {
    validate_request_binding(anchor, prepared.preparation_digest, request)?;
    validate_request_window(anchor, prepared.ready_at, request)
}

fn validate_request_binding(
    anchor: &VerifiedM2Anchor,
    preparation_digest: [u8; 32],
    request: &M2StartRequest,
) -> Result<(), Error> {
    if request.anchor_digest != anchor.digest()
        || request.preparation_digest != preparation_digest
        || request.request_id == [0; 32]
        || request.epoch != anchor.scope.authority.epoch
        || !matches_checkout(anchor, &request.checkout)
    {
        return Err(Error::M2RequestConflict);
    }
    Ok(())
}

fn validate_request_window(
    anchor: &VerifiedM2Anchor,
    ready_at: i64,
    request: &M2StartRequest,
) -> Result<(), Error> {
    if request.issued_at < ready_at
        || request.issued_at < anchor.scope.lease.from
        || request.expires_at > anchor.scope.lease.until
        || request.expires_at <= request.issued_at
        || request.expires_at.saturating_sub(request.issued_at) > START_SECONDS
    {
        return Err(Error::M2RequestExpired);
    }
    Ok(())
}

fn require_fresh(request: &M2StartRequest, now: i64) -> Result<(), Error> {
    if !(request.issued_at..request.expires_at).contains(&now) {
        return Err(Error::M2RequestExpired);
    }
    Ok(())
}

struct StoredPreparation {
    anchor_digest: [u8; 32],
    signer_pin: [u8; 32],
    preparation_digest: [u8; 32],
    receiver_nonce: [u8; 32],
    baseline_digest: [u8; 32],
    ready_at: i64,
    preparation_bytes: Vec<u8>,
    baseline_bytes: Vec<u8>,
}

impl StoredPreparation {
    fn verify_evidence(&self, anchor: &VerifiedM2Anchor) -> Result<(), Error> {
        if self.anchor_digest != anchor.digest() || self.signer_pin != anchor.pin {
            return Err(Error::M2PreparationMismatch);
        }
        let preparation = anchor::decode_envelope(&self.preparation_bytes)?;
        let baseline = anchor::decode_envelope(&self.baseline_bytes)?;
        let (prepared, observed) = verify_preparation(anchor, &preparation, &baseline)?;
        if preparation.digest() != self.preparation_digest
            || baseline.digest() != self.baseline_digest
            || prepared.receiver_nonce != self.receiver_nonce
            || !(observed.observed_at..anchor.scope.lease.until).contains(&self.ready_at)
        {
            return Err(Error::M2PreparationMismatch);
        }
        Ok(())
    }
}

fn load_preparation(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<Option<StoredPreparation>> {
    connection.query_row(
        "SELECT anchor_digest, signer_pin, preparation_digest, receiver_nonce, baseline_digest, ready_at,
                preparation_envelope, baseline_envelope
         FROM m2_origin_preparations WHERE execution_id = ?1",
        [id],
        |row| Ok(StoredPreparation {
            anchor_digest: row.get(0)?, signer_pin: row.get(1)?, preparation_digest: row.get(2)?,
            receiver_nonce: row.get(3)?, baseline_digest: row.get(4)?, ready_at: row.get(5)?,
            preparation_bytes: row.get(6)?, baseline_bytes: row.get(7)?,
        }),
    ).optional()
}

fn require_preparation(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
) -> Result<StoredPreparation, Error> {
    let preparation = load_preparation(connection, &anchor.scope.execution.id)?
        .ok_or(Error::M2PreparationMismatch)?;
    preparation.verify_evidence(anchor)?;
    Ok(preparation)
}

struct StoredStart {
    id: String,
    started_at: i64,
    request_digest: [u8; 32],
    request_envelope: Vec<u8>,
    bytes: Vec<u8>,
    digest: [u8; 32],
    route_evidence: Option<Vec<u8>>,
}

fn recover_on(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
    prepared: &StoredPreparation,
    request: &M2StartRequest,
    envelope: &M2Envelope,
) -> Result<Option<Vec<u8>>, Error> {
    let stored = connection.query_row(
        "SELECT s.execution_id, e.started_at, s.request_digest, s.request_envelope, s.receipt, s.receipt_digest,
                s.route_evidence
         FROM m2_origin_starts s JOIN execution_outbox e ON e.id = s.execution_id
         WHERE s.request_id = ?1",
        [request.request_id],
        |row| Ok(StoredStart {
            id: row.get(0)?, started_at: row.get(1)?, request_digest: row.get(2)?,
            request_envelope: row.get(3)?, bytes: row.get(4)?, digest: row.get(5)?,
            route_evidence: row.get(6)?,
        }),
    ).optional()?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    if stored.id != anchor.scope.execution.id || stored.request_digest != envelope.digest() {
        return Err(Error::M2RequestConflict);
    }
    if stored.request_envelope != anchor::encode(envelope)?
        || stored.digest != sha256(&stored.bytes)
    {
        return Err(Error::M2ReceiptUnavailable);
    }
    let signed = anchor::decode_envelope(&stored.bytes)?;
    let receipt: M2StartReceipt = anchor::open(M2_RECEIPT_DOMAIN, &signed, &anchor.keys.owner)?;
    let route_digest = stored
        .route_evidence
        .as_deref()
        .map(|bytes| {
            let proof = anchor::decode_envelope(bytes)?;
            evidence::verify_route(
                anchor,
                &anchor.scope.connection,
                &proof,
                stored.request_digest,
                true,
                request.issued_at..request.expires_at,
                stored.started_at,
            )?;
            Ok::<_, Error>(proof.digest())
        })
        .transpose()?;
    let expected = M2StartReceipt {
        anchor_digest: anchor.digest(),
        signer_pin: anchor.pin,
        preparation_digest: prepared.preparation_digest,
        baseline_digest: prepared.baseline_digest,
        route_digest,
        request_digest: stored.request_digest,
        request_id: request.request_id,
        receiver_nonce: prepared.receiver_nonce,
        execution_id: stored.id,
        epoch: request.epoch,
        issued_at: stored.started_at,
        expires_at: request.expires_at,
    };
    if receipt != expected || require_fresh(request, receipt.issued_at).is_err() {
        return Err(Error::M2ReceiptUnavailable);
    }
    Ok(Some(stored.bytes))
}

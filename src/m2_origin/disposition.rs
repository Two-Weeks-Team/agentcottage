use super::{
    M2Connection, M2Envelope, M2Receiver, M2RouteObservation, M2StartRequest, VerifiedM2Anchor,
    anchor, evidence, receiver::verify_enrollment, target::Checkout,
};
use crate::{CutoffReceipt, Error, Ledger};
use ed25519_dalek::SigningKey;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

pub const M2_REVOCATION_DOMAIN: &str = "agentcottage/m2/revocation-denial/v1";
pub const M2_OFFLINE_DOMAIN: &str = "agentcottage/m2/offline-denial/v1";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2RevocationDenial {
    pub anchor_digest: [u8; 32],
    pub preparation_digest: [u8; 32],
    pub request_id: [u8; 32],
    pub request_digest: [u8; 32],
    pub requested_epoch: i64,
    pub current_epoch: i64,
    pub cutoff_at: i64,
    pub refused_at: i64,
    pub route_digest: [u8; 32],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issued_start_digest: Option<[u8; 32]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2OfflineDenial {
    pub anchor_digest: [u8; 32],
    pub preparation_digest: [u8; 32],
    pub request_id: [u8; 32],
    pub request_digest: [u8; 32],
    pub receiver_nonce: [u8; 32],
    pub route_digest: [u8; 32],
    pub before_digest: [u8; 32],
    pub refused_at: i64,
}

/// Captures a direct before-image on the independently observed offline route.
pub fn observe_m2_offline(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    envelope: &M2Envelope,
    key: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2Envelope, Error> {
    evidence::require_connection(anchor, connection)?;
    evidence::require_key(key, anchor.keys.observer)?;
    let request: M2StartRequest =
        anchor::open(super::M2_REQUEST_DOMAIN, envelope, &anchor.keys.executor)?;
    super::validate_request_binding(anchor, request.preparation_digest, &request)?;
    super::validate_request_window(anchor, anchor.scope.lease.from, &request)?;
    let checkout = Checkout::open(anchor)?.observe(anchor)?;
    if !super::matches_checkout(anchor, &checkout) {
        return Err(Error::M2EffectUncertain);
    }
    let now = clock()?;
    super::require_fresh(&request, now)?;
    evidence::sign(
        super::M2_ROUTE_DOMAIN,
        &M2RouteObservation {
            anchor_digest: anchor.digest(),
            subject_digest: envelope.digest(),
            connection: connection.clone(),
            observed_at: now,
            reachable: false,
            offline_checkout: Some(checkout),
        },
        key,
    )
}

impl M2Receiver {
    /// Records an offline request locally before an origin receipt exists. Once recorded,
    /// the receiver will never apply a start for this ID, including after reconnection.
    pub fn refuse_offline(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        envelope: &M2Envelope,
        route_proof: &M2Envelope,
        key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<Vec<u8>, Error> {
        evidence::require_connection(anchor, connection)?;
        evidence::require_key(key, anchor.keys.executor)?;
        let request: M2StartRequest =
            anchor::open(super::M2_REQUEST_DOMAIN, envelope, &anchor.keys.executor)?;
        let tx = self
            .database
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (preparation, prepared) = verify_enrollment(&tx, anchor)?;
        super::validate_request_binding(anchor, preparation.digest(), &request)?;
        super::validate_request_window(anchor, prepared.prepared_at, &request)?;
        let request_digest = envelope.digest();
        let previous = tx
            .query_row(
                "SELECT request_digest, receipt FROM receiver_offline WHERE request_id = ?1",
                [request.request_id],
                |row| Ok((row.get::<_, [u8; 32]>(0)?, row.get::<_, Vec<u8>>(1)?)),
            )
            .optional()?;
        if let Some((stored, bytes)) = previous {
            if stored != request_digest {
                return Err(Error::M2RequestConflict);
            }
            verify_offline(
                anchor,
                envelope,
                &request,
                prepared.receiver_nonce,
                &bytes,
                route_proof,
            )?;
            return Ok(bytes);
        }
        let state: String = tx.query_row("SELECT state FROM receiver_run", [], |row| row.get(0))?;
        if state != "prepared" {
            return Err(Error::M2RequestConflict);
        }
        let digest = Checkout::open(anchor)?.observe(anchor)?.digest;
        if digest != anchor.scope.checkout.before_digest {
            return Err(Error::M2EffectUncertain);
        }
        let now = clock()?;
        super::require_fresh(&request, now)?;
        evidence::verify_route(
            anchor,
            connection,
            route_proof,
            request_digest,
            false,
            request.issued_at..request.expires_at,
            now,
        )?;
        let offline = M2OfflineDenial {
            anchor_digest: anchor.digest(),
            preparation_digest: preparation.digest(),
            request_id: request.request_id,
            request_digest,
            receiver_nonce: prepared.receiver_nonce,
            route_digest: route_proof.digest(),
            before_digest: digest,
            refused_at: now,
        };
        let bytes = anchor::encode(&evidence::sign(M2_OFFLINE_DOMAIN, &offline, key)?)?;
        tx.execute(
            "INSERT INTO receiver_offline (request_id, request_digest, receipt) VALUES (?1, ?2, ?3)",
            params![request.request_id, request_digest, bytes],
        )?;
        tx.commit()?;
        Ok(bytes)
    }
}

impl Ledger {
    /// Reconciles the receiver's terminal offline disposition against the origin ledger.
    /// A previously issued start remains in flight for independent reconciliation.
    pub fn record_m2_offline(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        envelope: &M2Envelope,
        route_proof: &M2Envelope,
        receipt: &[u8],
    ) -> Result<M2OfflineDenial, Error> {
        let request: M2StartRequest =
            anchor::open(super::M2_REQUEST_DOMAIN, envelope, &anchor.keys.executor)?;
        let tx = self.write_transaction()?;
        super::require_origin(&tx, anchor, connection)?;
        let prepared = super::require_preparation(&tx, anchor)?;
        super::validate_request(anchor, &prepared, &request)?;
        let denial = verify_offline(
            anchor,
            envelope,
            &request,
            prepared.receiver_nonce,
            receipt,
            route_proof,
        )?;
        let issued: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM m2_origin_starts WHERE request_id = ?1)",
            [request.request_id],
            |row| row.get(0),
        )?;
        if issued {
            return Err(Error::M2RequestConflict);
        }
        if let Some(previous) = load_denial(&tx, &request, envelope)? {
            if previous.kind != "offline" || previous.receipt != receipt {
                return Err(Error::M2RequestConflict);
            }
            return Ok(denial);
        }
        store_denial(
            &tx,
            anchor,
            &request,
            envelope,
            "offline",
            receipt,
            route_proof,
        )?;
        tx.commit()?;
        Ok(denial)
    }
}

pub fn verify_m2_revocation(
    anchor: &VerifiedM2Anchor,
    envelope: &M2Envelope,
    route_proof: &M2Envelope,
    bytes: &[u8],
    cutoff: &CutoffReceipt,
) -> Result<M2RevocationDenial, Error> {
    let request: M2StartRequest =
        anchor::open(super::M2_REQUEST_DOMAIN, envelope, &anchor.keys.executor)?;
    super::validate_request_binding(anchor, request.preparation_digest, &request)?;
    super::validate_request_window(anchor, anchor.scope.lease.from, &request)?;
    let denied = verify_revocation(anchor, envelope, &request, route_proof, bytes)?;
    if cutoff.appointment_id != anchor.scope.authority.appointment_id
        || cutoff.epoch != denied.current_epoch
        || cutoff.recorded_at != denied.cutoff_at
    {
        return Err(Error::M2ReceiverEvidenceMismatch);
    }
    Ok(denied)
}

fn verify_offline(
    anchor: &VerifiedM2Anchor,
    request_envelope: &M2Envelope,
    request: &M2StartRequest,
    nonce: [u8; 32],
    bytes: &[u8],
    proof: &M2Envelope,
) -> Result<M2OfflineDenial, Error> {
    let envelope = anchor::decode_envelope(bytes)?;
    let denial: M2OfflineDenial =
        anchor::open(M2_OFFLINE_DOMAIN, &envelope, &anchor.keys.executor)?;
    if denial.anchor_digest != anchor.digest()
        || denial.preparation_digest != request.preparation_digest
        || denial.request_id != request.request_id
        || denial.request_digest != request_envelope.digest()
        || denial.receiver_nonce != nonce
        || denial.route_digest != proof.digest()
        || denial.before_digest != anchor.scope.checkout.before_digest
    {
        return Err(Error::M2ReceiverEvidenceMismatch);
    }
    super::require_fresh(request, denial.refused_at)?;
    evidence::verify_route(
        anchor,
        &anchor.scope.connection,
        proof,
        denial.request_digest,
        false,
        request.issued_at..request.expires_at,
        denial.refused_at,
    )?;
    Ok(denial)
}

pub(super) fn verify_offline_for_start(
    anchor: &VerifiedM2Anchor,
    start: &super::M2StartReceipt,
    envelope: &M2Envelope,
) -> Result<(), Error> {
    let denial: M2OfflineDenial = anchor::open(M2_OFFLINE_DOMAIN, envelope, &anchor.keys.executor)?;
    if denial.anchor_digest != anchor.digest()
        || denial.preparation_digest != start.preparation_digest
        || denial.request_id != start.request_id
        || denial.request_digest != start.request_digest
        || denial.receiver_nonce != start.receiver_nonce
        || denial.before_digest != anchor.scope.checkout.before_digest
        || !(anchor.scope.lease.from..start.expires_at).contains(&denial.refused_at)
    {
        return Err(Error::M2ReceiverEvidenceMismatch);
    }
    Ok(())
}

pub(super) fn verify_revocation(
    anchor: &VerifiedM2Anchor,
    envelope: &M2Envelope,
    request: &M2StartRequest,
    proof: &M2Envelope,
    bytes: &[u8],
) -> Result<M2RevocationDenial, Error> {
    let signed = anchor::decode_envelope(bytes)?;
    let denial: M2RevocationDenial =
        anchor::open(M2_REVOCATION_DOMAIN, &signed, &anchor.keys.owner)?;
    if denial.anchor_digest != anchor.digest()
        || denial.preparation_digest != request.preparation_digest
        || denial.request_id != request.request_id
        || denial.request_digest != envelope.digest()
        || denial.route_digest != proof.digest()
        || denial.requested_epoch != request.epoch
        || denial.current_epoch <= request.epoch
        || denial.cutoff_at > denial.refused_at
    {
        return Err(Error::M2ReceiverEvidenceMismatch);
    }
    super::require_fresh(request, denial.refused_at)?;
    evidence::verify_route(
        anchor,
        &anchor.scope.connection,
        proof,
        denial.request_digest,
        true,
        request.issued_at..request.expires_at,
        denial.refused_at,
    )?;
    Ok(denial)
}

pub(super) struct StoredDenial {
    pub kind: String,
    pub receipt: Vec<u8>,
    pub route_evidence: Vec<u8>,
}

pub(super) fn load_denial(
    connection: &Connection,
    request: &M2StartRequest,
    envelope: &M2Envelope,
) -> Result<Option<StoredDenial>, Error> {
    let stored = connection.query_row(
        "SELECT request_digest, kind, receipt, route_evidence FROM m2_origin_denials WHERE request_id = ?1",
        [request.request_id],
        |row| Ok((row.get::<_, [u8; 32]>(0)?, StoredDenial {
            kind: row.get(1)?, receipt: row.get(2)?, route_evidence: row.get(3)?,
        })),
    ).optional()?;
    let Some((request_digest, denial)) = stored else {
        return Ok(None);
    };
    if request_digest != envelope.digest() {
        return Err(Error::M2RequestConflict);
    }
    Ok(Some(denial))
}

pub(super) fn store_denial(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
    request: &M2StartRequest,
    envelope: &M2Envelope,
    kind: &str,
    bytes: &[u8],
    route: &M2Envelope,
) -> Result<(), Error> {
    connection.execute(
        "INSERT INTO m2_origin_denials
         (request_id, execution_id, request_digest, kind, receipt, route_evidence)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            request.request_id,
            anchor.scope.execution.id,
            envelope.digest(),
            kind,
            bytes,
            anchor::encode(route)?
        ],
    )?;
    Ok(())
}

pub(super) fn current_cutoff(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
) -> Result<Option<(i64, i64)>, Error> {
    Ok(connection
        .query_row(
            "SELECT c.epoch, c.recorded_at FROM appointments a JOIN roles r ON r.id = a.role_id
         JOIN appointment_cutoffs c ON c.appointment_id = a.id AND c.epoch <= r.epoch
         WHERE a.id = ?1 AND c.epoch > ?2 ORDER BY c.epoch DESC LIMIT 1",
            params![
                anchor.scope.authority.appointment_id,
                anchor.scope.authority.epoch
            ],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?)
}

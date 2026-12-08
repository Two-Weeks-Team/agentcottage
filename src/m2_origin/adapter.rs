use super::{
    M2Connection, M2Delivery, M2Envelope, M2Preparation, M2StartRequest, VerifiedM2Anchor, anchor,
    evidence::{self, M2_ROUTE_DOMAIN, M2RouteObservation, require_connection, require_key},
};
use crate::Error;
use ed25519_dalek::SigningKey;

/// Creates an executor request from the exact signed receiver preparation.
pub fn sign_m2_start_request(
    anchor: &VerifiedM2Anchor,
    preparation: &M2Envelope,
    key: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2Envelope, Error> {
    require_key(key, anchor.keys.executor)?;
    let prepared: M2Preparation = anchor::open(
        super::M2_PREPARATION_DOMAIN,
        preparation,
        &anchor.keys.executor,
    )?;
    let now = clock()?;
    super::require_lease(anchor, now)?;
    if prepared.anchor_digest != anchor.digest()
        || prepared.receiver_journal != anchor.scope.receiver_journal
        || prepared.receiver_nonce == [0; 32]
        || !(anchor.scope.lease.from..=now).contains(&prepared.prepared_at)
        || !super::matches_checkout(anchor, &prepared.checkout)
    {
        return Err(Error::M2PreparationMismatch);
    }
    let mut request_id = [0; 32];
    getrandom::fill(&mut request_id).map_err(|_| Error::M2RandomUnavailable)?;
    if request_id == [0; 32] {
        return Err(Error::M2RandomUnavailable);
    }
    let request = M2StartRequest {
        anchor_digest: anchor.digest(),
        preparation_digest: preparation.digest(),
        request_id,
        epoch: anchor.scope.authority.epoch,
        issued_at: now,
        expires_at: now
            .saturating_add(super::START_SECONDS)
            .min(anchor.scope.lease.until),
        checkout: prepared.checkout,
    };
    evidence::sign(super::M2_REQUEST_DOMAIN, &request, key)
}

/// Attests an independently observed live route for this exact executor request.
/// The caller observes the authenticated connection outside the library.
pub fn attest_m2_request_route(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    signed: &M2Envelope,
    observer: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2Envelope, Error> {
    require_connection(anchor, connection)?;
    require_key(observer, anchor.keys.observer)?;
    let request: M2StartRequest =
        anchor::open(super::M2_REQUEST_DOMAIN, signed, &anchor.keys.executor)?;
    super::validate_request_binding(anchor, request.preparation_digest, &request)?;
    super::validate_request_window(anchor, anchor.scope.lease.from, &request)?;
    let now = clock()?;
    super::require_fresh(&request, now)?;
    attest_route(anchor, connection, signed.digest(), now, observer)
}

/// Attests an independently observed live route for the exact origin receipt.
pub fn attest_m2_start_route(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    delivery: M2Delivery<'_>,
    observer: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2Envelope, Error> {
    require_connection(anchor, connection)?;
    require_key(observer, anchor.keys.observer)?;
    let (start, binding) = evidence::verify_delivery(anchor, delivery)?;
    let now = clock()?;
    evidence::require_receiver_fresh(&start, now)?;
    attest_route(anchor, connection, binding.start_digest, now, observer)
}

/// Checks a supplied live-route proof's signature and exact subject for archival replay.
/// Issuance and application separately require a fresh proof at the effect boundary.
pub fn verify_m2_live_route_binding(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    proof: &M2Envelope,
    subject: [u8; 32],
) -> Result<(), Error> {
    evidence::verify_route_binding(anchor, connection, proof, subject, true)?;
    Ok(())
}

fn attest_route(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    subject_digest: [u8; 32],
    now: i64,
    observer: &SigningKey,
) -> Result<M2Envelope, Error> {
    evidence::sign(
        M2_ROUTE_DOMAIN,
        &M2RouteObservation {
            anchor_digest: anchor.digest(),
            subject_digest,
            connection: connection.clone(),
            observed_at: now,
            reachable: true,
            offline_checkout: None,
        },
        observer,
    )
}

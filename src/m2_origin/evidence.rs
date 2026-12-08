use super::{
    M2Connection, M2Envelope, M2ObservedCheckout, M2StartReceipt, M2StartRequest, VerifiedM2Anchor,
    anchor, m2_signature_message,
};
use crate::{Error, sha256};
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};
use std::ops::Range;

pub const M2_ROUTE_DOMAIN: &str = "agentcottage/m2/route-observation/v1";
pub const M2_TERMINAL_DOMAIN: &str = "agentcottage/m2/receiver-terminal/v1";
pub const M2_READBACK_DOMAIN: &str = "agentcottage/m2/readback/v1";
const CLOCK_TOLERANCE_SECONDS: i64 = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2RouteObservation {
    pub anchor_digest: [u8; 32],
    pub subject_digest: [u8; 32],
    pub connection: M2Connection,
    pub observed_at: i64,
    pub reachable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline_checkout: Option<M2ObservedCheckout>,
}

#[derive(Clone, Copy)]
pub struct M2Delivery<'a> {
    pub request: &'a M2Envelope,
    /// Exact owner-signed origin receipt bytes.
    pub start: &'a [u8],
}

pub struct M2Apply<'a> {
    pub delivery: M2Delivery<'a>,
    pub append: &'a [u8],
    pub route_proof: &'a M2Envelope,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2StartBinding {
    pub anchor_digest: [u8; 32],
    pub request_id: [u8; 32],
    pub request_digest: [u8; 32],
    pub start_digest: [u8; 32],
    pub target_digest: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum M2TerminalOutcome {
    Applied,
    SealedAbsent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2ReceiverTerminal {
    pub binding: M2StartBinding,
    pub outcome: M2TerminalOutcome,
    pub recorded_at: i64,
    pub readme_digest: [u8; 32],
    pub route_evidence: Option<M2Envelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offline_refusal: Option<M2Envelope>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Readback {
    pub binding: M2StartBinding,
    pub terminal_digest: Option<[u8; 32]>,
    pub connection: M2Connection,
    pub observed_at: i64,
    pub checkout: Option<M2ObservedCheckout>,
}

pub(super) fn sign<T: Serialize>(
    domain: &str,
    value: &T,
    key: &SigningKey,
) -> Result<M2Envelope, Error> {
    let payload = anchor::encode(value)?;
    let signature = key
        .sign(&m2_signature_message(domain, &payload))
        .to_bytes()
        .to_vec();
    Ok(M2Envelope { payload, signature })
}

pub(super) fn require_key(key: &SigningKey, expected: [u8; 32]) -> Result<(), Error> {
    if key.verifying_key().to_bytes() == expected {
        Ok(())
    } else {
        Err(Error::M2SignatureDenied)
    }
}

pub(super) fn require_connection(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
) -> Result<(), Error> {
    if *connection == anchor.scope.connection {
        Ok(())
    } else {
        Err(Error::M2OriginMismatch)
    }
}

pub(super) fn verify_route(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    proof: &M2Envelope,
    subject: [u8; 32],
    reachable: bool,
    subject_window: Range<i64>,
    now: i64,
) -> Result<M2RouteObservation, Error> {
    let evidence = verify_route_binding(anchor, connection, proof, subject, reachable)?;
    if !observation_is_fresh(evidence.observed_at, &subject_window, now) {
        return Err(Error::M2RouteEvidenceMismatch);
    }
    Ok(evidence)
}

fn observation_is_fresh(observed_at: i64, subject_window: &Range<i64>, now: i64) -> bool {
    let lifetime = subject_window
        .end
        .saturating_sub(subject_window.start)
        .min(super::START_SECONDS);
    subject_window.contains(&observed_at)
        && observed_at <= now.saturating_add(CLOCK_TOLERANCE_SECONDS)
        && now <= observed_at.saturating_add(lifetime + CLOCK_TOLERANCE_SECONDS)
}

pub(super) fn verify_route_binding(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    proof: &M2Envelope,
    subject: [u8; 32],
    reachable: bool,
) -> Result<M2RouteObservation, Error> {
    require_connection(anchor, connection)?;
    let evidence: M2RouteObservation = anchor::open(M2_ROUTE_DOMAIN, proof, &anchor.keys.observer)?;
    let valid_checkout = match (&evidence.offline_checkout, reachable) {
        (None, true) => true,
        (Some(checkout), false) => super::matches_checkout(anchor, checkout),
        _ => false,
    };
    if !valid_checkout
        || evidence.anchor_digest != anchor.digest()
        || evidence.subject_digest != subject
        || evidence.connection != *connection
        || evidence.reachable != reachable
        || !(anchor.scope.lease.from..anchor.scope.lease.until).contains(&evidence.observed_at)
    {
        return Err(Error::M2RouteEvidenceMismatch);
    }
    Ok(evidence)
}

pub(super) fn verify_delivery(
    anchor: &VerifiedM2Anchor,
    delivery: M2Delivery<'_>,
) -> Result<(M2StartReceipt, M2StartBinding), Error> {
    let signed = anchor::decode_envelope(delivery.start)?;
    let start: M2StartReceipt =
        anchor::open(super::M2_RECEIPT_DOMAIN, &signed, &anchor.keys.owner)?;
    let request: M2StartRequest = anchor::open(
        super::M2_REQUEST_DOMAIN,
        delivery.request,
        &anchor.keys.executor,
    )?;
    if start.anchor_digest != anchor.digest()
        || request.anchor_digest != anchor.digest()
        || start.signer_pin != anchor.pin
        || start.execution_id != anchor.scope.execution.id
        || start.route_digest.is_none()
        || start.request_digest != delivery.request.digest()
        || start.preparation_digest != request.preparation_digest
        || start.request_id != request.request_id
        || start.request_id == [0; 32]
        || start.epoch != request.epoch
        || start.epoch != anchor.scope.authority.epoch
        || start.expires_at != request.expires_at
        || request.issued_at < anchor.scope.lease.from
        || start.expires_at > anchor.scope.lease.until
        || start.expires_at.saturating_sub(request.issued_at) > super::START_SECONDS
        || !((request.issued_at..start.expires_at).contains(&start.issued_at))
        || !super::matches_checkout(anchor, &request.checkout)
    {
        return Err(Error::M2RequestConflict);
    }
    let binding = M2StartBinding {
        anchor_digest: anchor.digest(),
        request_id: start.request_id,
        request_digest: start.request_digest,
        start_digest: sha256(delivery.start),
        target_digest: anchor.scope.checkout.after_digest,
    };
    Ok((start, binding))
}

pub(super) fn verify_terminal(
    anchor: &VerifiedM2Anchor,
    start: &M2StartReceipt,
    binding: &M2StartBinding,
    bytes: &[u8],
) -> Result<M2ReceiverTerminal, Error> {
    let envelope = anchor::decode_envelope(bytes)?;
    let terminal: M2ReceiverTerminal =
        anchor::open(M2_TERMINAL_DOMAIN, &envelope, &anchor.keys.executor)?;
    let valid = match terminal.outcome {
        M2TerminalOutcome::Applied => {
            let proof = terminal
                .route_evidence
                .as_ref()
                .ok_or(Error::M2RouteEvidenceMismatch)?;
            verify_route(
                anchor,
                &anchor.scope.connection,
                proof,
                binding.start_digest,
                true,
                start.issued_at..start.expires_at,
                terminal.recorded_at,
            )?;
            (start.issued_at..start.expires_at).contains(&terminal.recorded_at)
                && terminal.offline_refusal.is_none()
                && terminal.readme_digest == anchor.scope.checkout.after_digest
        }
        M2TerminalOutcome::SealedAbsent => {
            if let Some(offline_refusal) = &terminal.offline_refusal {
                super::disposition::verify_offline_for_start(anchor, start, offline_refusal)?;
            }
            terminal.recorded_at >= start.expires_at
                && terminal.route_evidence.is_none()
                && terminal.readme_digest == anchor.scope.checkout.before_digest
        }
    };
    if terminal.binding != *binding || !valid {
        return Err(Error::M2ReceiverEvidenceMismatch);
    }
    Ok(terminal)
}

pub(super) fn require_receiver_fresh(start: &M2StartReceipt, now: i64) -> Result<(), Error> {
    if (start.issued_at..start.expires_at).contains(&now) {
        Ok(())
    } else {
        Err(Error::M2RequestExpired)
    }
}

#[cfg(test)]
mod tests {
    use super::observation_is_fresh;

    #[test]
    fn route_observation_allows_two_seconds_of_future_clock_skew() {
        assert!(observation_is_fresh(104, &(100..130), 102));
        assert!(!observation_is_fresh(105, &(100..130), 102));
    }

    #[test]
    fn route_observation_age_uses_the_signed_lifetime_plus_skew() {
        assert!(observation_is_fresh(100, &(100..130), 132));
        assert!(!observation_is_fresh(100, &(100..130), 133));
        assert!(observation_is_fresh(100, &(100..107), 109));
        assert!(!observation_is_fresh(100, &(100..107), 110));
    }

    #[test]
    fn route_observation_must_be_inside_the_signed_subject_window() {
        assert!(!observation_is_fresh(99, &(100..130), 100));
        assert!(observation_is_fresh(100, &(100..130), 100));
        assert!(!observation_is_fresh(130, &(100..130), 129));
    }
}

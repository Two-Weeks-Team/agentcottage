use super::{
    M2BaselineProof, M2Connection, M2Delivery, M2Envelope, M2Readback, M2TerminalOutcome,
    VerifiedM2Anchor, anchor, evidence, target::Checkout,
};
use crate::{
    EffectFinding, EffectObservation, EffectUncertainty, Error, ExecutionEffectReport,
    FixtureCaller, Ledger, TargetSettlement, TargetSnapshot, execution, settlement, sha256,
};
use ed25519_dalek::SigningKey;
use rusqlite::{Connection, OptionalExtension, params};

/// Reads the prepared README directly under the independent observer's identity.
pub fn observe_m2_baseline(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    preparation: &M2Envelope,
    key: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2Envelope, Error> {
    evidence::require_connection(anchor, connection)?;
    evidence::require_key(key, anchor.keys.observer)?;
    let checkout = Checkout::open(anchor)?.observe(anchor)?;
    let now = clock()?;
    let proof = M2BaselineProof {
        anchor_digest: anchor.digest(),
        preparation_digest: preparation.digest(),
        checkout,
        observed_at: now,
    };
    let signed = evidence::sign(super::M2_BASELINE_DOMAIN, &proof, key)?;
    super::verify_preparation(anchor, preparation, &signed)?;
    Ok(signed)
}

/// Performs an independent read of the authorized checkout. An unavailable read is
/// signed as unknown and cannot resolve the target hold.
pub fn observe_m2_target(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    delivery: M2Delivery<'_>,
    terminal: Option<&[u8]>,
    key: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2Envelope, Error> {
    evidence::require_connection(anchor, connection)?;
    evidence::require_key(key, anchor.keys.observer)?;
    let (start, binding) = evidence::verify_delivery(anchor, delivery)?;
    let terminal_at = terminal
        .map(|bytes| evidence::verify_terminal(anchor, &start, &binding, bytes))
        .transpose()?;
    let checkout = Checkout::open(anchor)
        .and_then(|checkout| checkout.observe(anchor))
        .ok();
    let now = clock()?;
    if now < start.issued_at || terminal_at.is_some_and(|terminal| now < terminal.recorded_at) {
        return Err(Error::M2RouteEvidenceMismatch);
    }
    let readback = M2Readback {
        binding,
        connection: connection.clone(),
        terminal_digest: terminal.map(sha256),
        observed_at: now,
        checkout,
    };
    evidence::sign(super::M2_READBACK_DOMAIN, &readback, key)
}

impl Ledger {
    /// Archives the signed read-back and any receiver terminal evidence in the same
    /// transaction as the target decision. The original start and cost records are retained.
    pub fn settle_m2_target(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        delivery: M2Delivery<'_>,
        observation: &M2Envelope,
        terminal: Option<&[u8]>,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<TargetSettlement, Error> {
        let (start, binding) = evidence::verify_delivery(anchor, delivery)?;
        let terminal_proof = terminal
            .map(|bytes| evidence::verify_terminal(anchor, &start, &binding, bytes))
            .transpose()?;
        let readback: M2Readback = anchor::open(
            super::M2_READBACK_DOMAIN,
            observation,
            &anchor.keys.observer,
        )?;
        if readback.binding != binding
            || readback.terminal_digest != terminal.map(sha256)
            || readback.connection != *connection
            || readback.observed_at < start.issued_at
            || terminal_proof
                .as_ref()
                .is_some_and(|proof| readback.observed_at < proof.recorded_at)
            || readback.checkout.as_ref().is_some_and(|checkout| {
                checkout.canonical_worktree != anchor.scope.checkout.canonical_worktree
                    || checkout.baseline_head != anchor.scope.checkout.baseline_head
            })
        {
            return Err(Error::M2ReceiverEvidenceMismatch);
        }
        let tx = self.write_transaction()?;
        super::require_origin(&tx, anchor, connection)?;
        let prepared = super::require_preparation(&tx, anchor)?;
        let request = anchor::open(
            super::M2_REQUEST_DOMAIN,
            delivery.request,
            &anchor.keys.executor,
        )?;
        super::validate_request(anchor, &prepared, &request)?;
        let archived = super::recover_on(&tx, anchor, &prepared, &request, delivery.request)?;
        if archived.as_deref() != Some(delivery.start) {
            return Err(Error::M2ReceiptUnavailable);
        }
        if readback.observed_at > clock()? {
            return Err(Error::M2RouteEvidenceMismatch);
        }
        let scope = &anchor.scope;
        let native = &scope.execution.native_target;
        let observer = FixtureCaller::from_trusted_adapter(&scope.actors.observer);
        let id = &scope.execution.id;
        let observation_digest = observation.digest();
        let decision =
            target_decision(anchor, &readback, terminal_proof.map(|proof| proof.outcome));
        let stored = tx.query_row(
            "SELECT readback, receiver_terminal FROM m2_origin_readbacks WHERE observation_digest = ?1",
            [observation_digest],
            |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, Option<Vec<u8>>>(1)?)),
        ).optional()?;
        let encoded = anchor::encode(observation)?;
        if let Some((old, old_terminal)) = stored {
            if old != encoded || old_terminal.as_deref() != terminal {
                return Err(Error::M2ReceiverEvidenceMismatch);
            }
            return Ok(decision);
        }
        if decision == TargetSettlement::Confirmed {
            execution::observe_effect_on(
                &tx,
                &observer,
                &EffectObservation {
                    execution_id: id.clone(),
                    device: native.device.clone(),
                    physical_id: native.physical_id.clone(),
                    target: TargetSnapshot {
                        id: scope.checkout.target_id.clone(),
                        digest: scope.checkout.after_digest,
                    },
                },
                readback.observed_at,
            )?;
        } else {
            let evidence_id = format!("m2-{observation_digest:02x?}");
            let finding = match (&decision, &readback.checkout) {
                (TargetSettlement::Absent, _) => {
                    EffectFinding::AuthoritativeAbsence(evidence_id.clone())
                }
                (TargetSettlement::Held(EffectUncertainty::Mismatch), Some(checkout)) => {
                    EffectFinding::Mismatch(checkout.digest)
                }
                _ => EffectFinding::Unknown("no attributable receiver effect".into()),
            };
            settlement::record_effect_report_on(
                &tx,
                &observer,
                &ExecutionEffectReport {
                    id: evidence_id,
                    execution_id: id.clone(),
                    device: native.device.clone(),
                    physical_id: native.physical_id.clone(),
                    target_id: scope.checkout.target_id.clone(),
                    finding,
                },
                readback.observed_at,
            )?;
        }
        tx.execute(
            "INSERT INTO m2_origin_readbacks (observation_digest, execution_id, readback, receiver_terminal)
             VALUES (?1, ?2, ?3, ?4)",
            params![observation_digest, id, encoded, terminal],
        )?;
        tx.commit()?;
        Ok(decision)
    }
}

fn target_decision(
    anchor: &VerifiedM2Anchor,
    readback: &M2Readback,
    terminal: Option<M2TerminalOutcome>,
) -> TargetSettlement {
    let checkout = &anchor.scope.checkout;
    let Some(observed) = &readback.checkout else {
        return TargetSettlement::Held(EffectUncertainty::Unknown);
    };
    match terminal {
        Some(M2TerminalOutcome::Applied) if observed.digest == checkout.after_digest => {
            TargetSettlement::Confirmed
        }
        Some(M2TerminalOutcome::SealedAbsent) if observed.digest == checkout.before_digest => {
            TargetSettlement::Absent
        }
        _ if observed.digest != checkout.after_digest
            && observed.digest != checkout.before_digest =>
        {
            TargetSettlement::Held(EffectUncertainty::Mismatch)
        }
        _ => TargetSettlement::Held(EffectUncertainty::Unknown),
    }
}

pub(crate) fn require_fixture_settlement(connection: &Connection, id: &str) -> Result<(), Error> {
    let enrolled: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM m2_origin_preparations WHERE execution_id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    if enrolled {
        return Err(Error::M2SignedSettlementRequired);
    }
    Ok(())
}

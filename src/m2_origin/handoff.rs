use super::{
    M2Connection, M2Delivery, M2Envelope, M2Readback, M2StartBinding, M2TerminalOutcome,
    VerifiedM2Anchor, anchor, evidence,
};
use crate::{
    AppointmentAuthority, CaseStartGrant, Error, FixtureCaller, Ledger, NativeTarget, Window,
    appointment, budget, decision, execution, sha256,
};
use ed25519_dalek::SigningKey;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

pub const M2_HANDOFF_DOMAIN: &str = "agentcottage/m2/handoff/v1";
pub const M2_ACCEPTANCE_DOMAIN: &str = "agentcottage/m2/handoff-acceptance/v1";

#[derive(Clone, Copy)]
pub struct M2HandoffSource<'a> {
    pub delivery: M2Delivery<'a>,
    pub readback: &'a M2Envelope,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2HandoffOffer {
    pub binding: M2StartBinding,
    pub readback_digest: [u8; 32],
    pub excerpt_digest: [u8; 32],
    pub case_id: String,
    pub target_id: String,
    pub native_target: NativeTarget,
    pub budget_id: String,
    pub remaining_units: i64,
    pub predecessor: AppointmentAuthority,
    pub successor: String,
    pub successor_authority: AppointmentAuthority,
    pub successor_grant: String,
    pub offered_at: i64,
    pub expires_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2HandoffAcceptance {
    pub offer_digest: [u8; 32],
    pub anchor_digest: [u8; 32],
    pub successor: String,
    pub excerpt_digest: [u8; 32],
    pub accepted_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct M2HandoffReceipts {
    pub offer: Vec<u8>,
    pub acceptance: Vec<u8>,
    pub authority: AppointmentAuthority,
    pub grant_id: String,
}

/// Acknowledges the exact owner offer and approved excerpt with the anchor's successor key.
/// The signature transfers no authority until the origin records it.
pub fn accept_m2_handoff(
    anchor: &VerifiedM2Anchor,
    offer_bytes: &[u8],
    excerpt: &[u8],
    key: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<Vec<u8>, Error> {
    evidence::require_key(key, anchor.keys.successor)?;
    let offer = verify_offer(anchor, offer_bytes)?;
    let now = clock()?;
    if !(offer.offered_at..offer.expires_at).contains(&now) {
        return Err(Error::M2RequestExpired);
    }
    if sha256(excerpt) != offer.excerpt_digest {
        return Err(Error::M2HandoffConflict);
    }
    let receipt = M2HandoffAcceptance {
        offer_digest: sha256(offer_bytes),
        anchor_digest: anchor.digest(),
        successor: offer.successor,
        excerpt_digest: offer.excerpt_digest,
        accepted_at: now,
    };
    anchor::encode(&evidence::sign(M2_ACCEPTANCE_DOMAIN, &receipt, key)?)
}

impl Ledger {
    /// Offers a continuation of the independently confirmed M2 execution.
    /// The incumbent retains authority until the origin commits a verified acceptance.
    pub fn offer_m2_handoff(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        source: M2HandoffSource<'_>,
        excerpt: &[u8],
        owner_key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<Vec<u8>, Error> {
        evidence::require_key(owner_key, anchor.keys.owner)?;
        if sha256(excerpt) != anchor.scope.handoff_digest {
            return Err(Error::M2HandoffConflict);
        }
        let tx = self.write_transaction()?;
        super::require_origin(&tx, anchor, connection)?;
        let (binding, observed_at) = require_confirmed(&tx, anchor, source)?;
        let scope = &anchor.scope;
        let id = &scope.execution.id;
        let now = clock()?;
        let inherited_until = require_live_predecessor(&tx, anchor, now)?;
        if now < observed_at {
            return Err(Error::M2HandoffUnverified);
        }
        if let Some(stored) = load_handoff(&tx, id)? {
            let offer = match_source(anchor, &stored, &binding, source)?;
            if !(offer.offered_at..offer.expires_at).contains(&now) {
                return Err(Error::M2RequestExpired);
            }
            return Ok(stored.offer);
        }
        let execution = execution::require_execution(&tx, id)?;
        let remaining = budget::remaining_units(&tx, &execution.budget_id)?;
        if remaining < 0 {
            return Err(Error::BudgetExceeded);
        }
        // The pilot has an approved zero-unit effect. Any unused general budget remains
        // available to its owner, outside the ceiling transferred by this handoff.
        let offer = M2HandoffOffer {
            binding,
            readback_digest: source.readback.digest(),
            excerpt_digest: scope.handoff_digest,
            case_id: scope.execution.case_id.clone(),
            target_id: scope.checkout.target_id.clone(),
            native_target: scope.execution.native_target.clone(),
            budget_id: execution.budget_id,
            remaining_units: remaining.min(execution.max_units),
            predecessor: scope.authority.clone(),
            successor: scope.actors.successor.clone(),
            successor_authority: successor_authority(anchor)?,
            successor_grant: successor_id(anchor, "grant"),
            offered_at: now,
            expires_at: inherited_until,
        };
        let bytes = anchor::encode(&evidence::sign(M2_HANDOFF_DOMAIN, &offer, owner_key)?)?;
        tx.execute(
            "INSERT INTO m2_handoffs
                (execution_id, case_id, predecessor, offer, offer_digest, remaining_units)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                id,
                offer.case_id,
                scope.actors.executor,
                bytes,
                sha256(&bytes),
                offer.remaining_units
            ],
        )?;
        tx.commit()?;
        Ok(bytes)
    }

    /// Commits both receipts and the authority cutoff together. Existing consumed starts
    /// can still be reconciled by their original observer and accountant.
    pub fn record_m2_handoff(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        source: M2HandoffSource<'_>,
        offer_bytes: &[u8],
        acceptance_bytes: &[u8],
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<M2HandoffReceipts, Error> {
        let tx = self.write_transaction()?;
        super::require_origin(&tx, anchor, connection)?;
        let (binding, _) = require_confirmed(&tx, anchor, source)?;
        let id = &anchor.scope.execution.id;
        let stored = load_handoff(&tx, id)?.ok_or(Error::M2HandoffConflict)?;
        let offer = match_source(anchor, &stored, &binding, source)?;
        if stored.offer != offer_bytes {
            return Err(Error::M2HandoffConflict);
        }
        let acceptance = verify_acceptance(anchor, &offer, offer_bytes, acceptance_bytes)?;
        if let Some(recorded) = stored.acceptance.as_deref() {
            if recorded != acceptance_bytes {
                return Err(Error::M2HandoffConflict);
            }
            return saved_receipts(stored, &offer, &acceptance);
        }
        let now = clock()?;
        if now < acceptance.accepted_at || now >= offer.expires_at {
            return Err(Error::M2RequestExpired);
        }
        let inherited_until = require_live_predecessor(&tx, anchor, now)?;
        if offer.expires_at > inherited_until {
            return Err(Error::M2HandoffConflict);
        }
        budget::check_budget_capacity(&tx, &offer.budget_id, offer.remaining_units)?;
        appointment::transfer_handoff_on(
            &tx,
            &FixtureCaller::from_trusted_adapter(&anchor.scope.actors.owner),
            &offer.predecessor,
            &offer.successor_authority,
            &CaseStartGrant {
                id: offer.successor_grant.clone(),
                case_id: offer.case_id.clone(),
                principal: offer.successor.clone(),
                window: Window {
                    from: now,
                    until: offer.expires_at,
                },
            },
            now,
        )?;
        tx.execute(
            "UPDATE m2_handoffs SET acceptance = ?2, acceptance_digest = ?3, accepted_at = ?4,
                successor_appointment = ?5, successor_grant = ?6 WHERE execution_id = ?1",
            params![
                id,
                acceptance_bytes,
                sha256(acceptance_bytes),
                now,
                offer.successor_authority.appointment_id,
                offer.successor_grant
            ],
        )?;
        let commit_at = clock()?;
        if !(now..offer.expires_at).contains(&commit_at) {
            return Err(Error::M2RequestExpired);
        }
        tx.commit()?;
        Ok(receipts(
            offer,
            offer_bytes.to_vec(),
            acceptance_bytes.to_vec(),
        ))
    }

    /// Verifies the archived receipt chain and returns the original pair, even after expiry.
    pub fn recover_m2_handoff(
        &self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        source: M2HandoffSource<'_>,
    ) -> Result<M2HandoffReceipts, Error> {
        let tx = self.connection.unchecked_transaction()?;
        super::require_origin(&tx, anchor, connection)?;
        let (binding, _) = require_confirmed(&tx, anchor, source)?;
        let stored =
            load_handoff(&tx, &anchor.scope.execution.id)?.ok_or(Error::M2HandoffUnaccepted)?;
        let offer = match_source(anchor, &stored, &binding, source)?;
        let bytes = stored
            .acceptance
            .as_deref()
            .ok_or(Error::M2HandoffUnaccepted)?;
        let acceptance = verify_acceptance(anchor, &offer, &stored.offer, bytes)?;
        saved_receipts(stored, &offer, &acceptance)
    }
}

fn require_confirmed(
    origin: &Connection,
    anchor: &VerifiedM2Anchor,
    source: M2HandoffSource<'_>,
) -> Result<(M2StartBinding, i64), Error> {
    super::require_archived_delivery(origin, anchor, source.delivery)?;
    let (start, binding) = evidence::verify_delivery(anchor, source.delivery)?;
    let proof: M2Readback = anchor::open(
        super::M2_READBACK_DOMAIN,
        source.readback,
        &anchor.keys.observer,
    )?;
    let (archived, terminal): (Vec<u8>, Option<Vec<u8>>) = origin
        .query_row(
            "SELECT readback, receiver_terminal FROM m2_origin_readbacks
         WHERE observation_digest = ?1 AND execution_id = ?2",
            params![source.readback.digest(), anchor.scope.execution.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(Error::M2HandoffUnverified)?;
    let terminal = terminal.ok_or(Error::M2HandoffUnverified)?;
    let effect = execution::effect_receipt(origin, &anchor.scope.execution.id)?
        .ok_or(Error::M2HandoffUnverified)?;
    if archived != anchor::encode(source.readback)?
        || proof.binding != binding
        || proof.connection != anchor.scope.connection
        || proof.terminal_digest != Some(sha256(&terminal))
        || effect.observer != anchor.scope.actors.observer
        || effect.observation.target.digest != anchor.scope.checkout.after_digest
        || proof.observed_at < effect.observed_at
    {
        return Err(Error::M2HandoffUnverified);
    }
    let receiver = evidence::verify_terminal(anchor, &start, &binding, &terminal)?;
    let checkout = proof.checkout.ok_or(Error::M2HandoffUnverified)?;
    if receiver.outcome != M2TerminalOutcome::Applied
        || proof.observed_at < receiver.recorded_at
        || checkout.canonical_worktree != anchor.scope.checkout.canonical_worktree
        || checkout.baseline_head != anchor.scope.checkout.baseline_head
        || checkout.digest != anchor.scope.checkout.after_digest
    {
        return Err(Error::M2HandoffUnverified);
    }
    Ok((binding, proof.observed_at))
}

fn require_live_predecessor(
    tx: &Connection,
    anchor: &VerifiedM2Anchor,
    now: i64,
) -> Result<i64, Error> {
    super::require_lease(anchor, now)?;
    let scope = &anchor.scope;
    let (grant, until): (String, i64) = tx
        .query_row(
            "SELECT g.id, MIN(c.valid_until, g.valid_until, a.valid_until)
         FROM case_approvals p JOIN decision_cases c ON c.id = p.case_id
         JOIN case_start_grants g ON g.id = p.grant_id
         JOIN appointment_grants ag ON ag.grant_id = g.id
         JOIN appointments a ON a.id = ag.appointment_id
         WHERE p.id = ?1 AND c.id = ?2 AND c.owner = ?3 AND c.target = ?4
           AND a.id = ?5 AND ag.epoch = ?6 AND c.valid_from <= ?7",
            params![
                scope.execution.approval_id,
                scope.execution.case_id,
                scope.actors.owner,
                scope.checkout.target_id,
                scope.authority.appointment_id,
                scope.authority.epoch,
                now
            ],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .ok_or(Error::M2HandoffConflict)?;
    let executor = FixtureCaller::from_trusted_adapter(&scope.actors.executor);
    decision::require_start_grant(tx, &scope.execution.case_id, &grant, Some(&executor), now)?;
    let until = until.min(scope.lease.until);
    if now >= until {
        return Err(Error::M2RequestExpired);
    }
    Ok(until)
}

fn successor_id(anchor: &VerifiedM2Anchor, kind: &str) -> String {
    let digest = anchor
        .digest()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    format!("m2-handoff-{kind}-{digest}")
}

fn successor_authority(anchor: &VerifiedM2Anchor) -> Result<AppointmentAuthority, Error> {
    Ok(AppointmentAuthority {
        appointment_id: successor_id(anchor, "appointment"),
        epoch: anchor
            .scope
            .authority
            .epoch
            .checked_add(1)
            .ok_or(Error::AuthorityEpochExhausted)?,
    })
}

fn verify_offer(anchor: &VerifiedM2Anchor, bytes: &[u8]) -> Result<M2HandoffOffer, Error> {
    let signed = anchor::decode_envelope(bytes)?;
    let offer: M2HandoffOffer = anchor::open(M2_HANDOFF_DOMAIN, &signed, &anchor.keys.owner)?;
    let scope = &anchor.scope;
    if offer.binding.anchor_digest != anchor.digest()
        || offer.binding.target_digest != scope.checkout.after_digest
        || offer.excerpt_digest != scope.handoff_digest
        || offer.case_id != scope.execution.case_id
        || offer.target_id != scope.checkout.target_id
        || offer.native_target != scope.execution.native_target
        || offer.predecessor != scope.authority
        || offer.successor != scope.actors.successor
        || offer.successor_authority != successor_authority(anchor)?
        || offer.successor_grant != successor_id(anchor, "grant")
        || offer.budget_id.is_empty()
        || offer.remaining_units != 0
        || offer.offered_at < scope.lease.from
        || offer.offered_at >= offer.expires_at
        || offer.expires_at > scope.lease.until
    {
        return Err(Error::M2HandoffConflict);
    }
    Ok(offer)
}

fn verify_acceptance(
    anchor: &VerifiedM2Anchor,
    offer: &M2HandoffOffer,
    offer_bytes: &[u8],
    bytes: &[u8],
) -> Result<M2HandoffAcceptance, Error> {
    let signed = anchor::decode_envelope(bytes)?;
    let receipt: M2HandoffAcceptance =
        anchor::open(M2_ACCEPTANCE_DOMAIN, &signed, &anchor.keys.successor)?;
    if receipt.offer_digest != sha256(offer_bytes)
        || receipt.anchor_digest != anchor.digest()
        || receipt.successor != offer.successor
        || receipt.excerpt_digest != offer.excerpt_digest
        || !(offer.offered_at..offer.expires_at).contains(&receipt.accepted_at)
    {
        return Err(Error::M2HandoffConflict);
    }
    Ok(receipt)
}

struct StoredHandoff {
    offer: Vec<u8>,
    offer_digest: [u8; 32],
    remaining_units: i64,
    acceptance: Option<Vec<u8>>,
    acceptance_digest: Option<[u8; 32]>,
    accepted_at: Option<i64>,
    successor_appointment: Option<String>,
    successor_grant: Option<String>,
}

fn load_handoff(connection: &Connection, id: &str) -> rusqlite::Result<Option<StoredHandoff>> {
    connection.query_row(
        "SELECT offer, offer_digest, remaining_units, acceptance, acceptance_digest, accepted_at,
                successor_appointment, successor_grant
         FROM m2_handoffs WHERE execution_id = ?1",
        [id],
        |row| Ok(StoredHandoff {
            offer: row.get(0)?, offer_digest: row.get(1)?, remaining_units: row.get(2)?,
            acceptance: row.get(3)?, acceptance_digest: row.get(4)?, accepted_at: row.get(5)?,
            successor_appointment: row.get(6)?, successor_grant: row.get(7)?,
        }),
    ).optional()
}

fn match_source(
    anchor: &VerifiedM2Anchor,
    stored: &StoredHandoff,
    binding: &M2StartBinding,
    source: M2HandoffSource<'_>,
) -> Result<M2HandoffOffer, Error> {
    let offer = verify_offer(anchor, &stored.offer)?;
    if sha256(&stored.offer) != stored.offer_digest
        || offer.binding != *binding
        || offer.readback_digest != source.readback.digest()
        || offer.remaining_units != stored.remaining_units
    {
        return Err(Error::M2HandoffConflict);
    }
    Ok(offer)
}

fn saved_receipts(
    stored: StoredHandoff,
    offer: &M2HandoffOffer,
    acceptance: &M2HandoffAcceptance,
) -> Result<M2HandoffReceipts, Error> {
    let bytes = stored.acceptance.ok_or(Error::M2HandoffUnaccepted)?;
    if stored.acceptance_digest != Some(sha256(&bytes))
        || !stored
            .accepted_at
            .is_some_and(|now| (acceptance.accepted_at..offer.expires_at).contains(&now))
        || stored.successor_appointment.as_ref() != Some(&offer.successor_authority.appointment_id)
        || stored.successor_grant.as_ref() != Some(&offer.successor_grant)
    {
        return Err(Error::M2HandoffConflict);
    }
    Ok(receipts(offer.clone(), stored.offer, bytes))
}

fn receipts(offer: M2HandoffOffer, bytes: Vec<u8>, acceptance: Vec<u8>) -> M2HandoffReceipts {
    M2HandoffReceipts {
        offer: bytes,
        acceptance,
        authority: offer.successor_authority,
        grant_id: offer.successor_grant,
    }
}

pub(crate) fn require_successor_case(
    tx: &Connection,
    appointment: &str,
    case_id: &str,
) -> Result<(), Error> {
    let outside: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM m2_handoffs WHERE successor_appointment = ?1 AND case_id <> ?2)",
        params![appointment, case_id],
        |row| row.get(0),
    )?;
    if outside {
        return Err(Error::AppointmentScopeMismatch);
    }
    Ok(())
}

pub(crate) fn require_successor_capacity(
    tx: &Connection,
    approval: &str,
    requested: i64,
) -> Result<(), Error> {
    let capacity: Option<(i64, i64)> = tx
        .query_row(
            "SELECT h.remaining_units, COALESCE((
            SELECT SUM(COALESCE(c.units, p.max_units))
            FROM appointment_grants g JOIN case_approvals a ON a.grant_id = g.grant_id
            JOIN execution_outbox e ON e.approval_id = a.id
            JOIN execution_plans p ON p.approval_id = a.id
            LEFT JOIN cost_receipts c ON c.execution_id = e.id
            WHERE g.appointment_id = h.successor_appointment AND e.cancelled_at IS NULL
         ), 0)
         FROM case_approvals a JOIN appointment_grants g ON a.grant_id = g.grant_id
         JOIN m2_handoffs h ON h.successor_appointment = g.appointment_id
         WHERE a.id = ?1",
            [approval],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if capacity.is_some_and(|(limit, committed)| requested > limit - committed) {
        return Err(Error::BudgetExceeded);
    }
    Ok(())
}

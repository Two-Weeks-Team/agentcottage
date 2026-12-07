//! Signed preparation and one-use start messages for the M2 pilot.
//!
//! Orca delivery is supplied by the caller. A delivered message can authorize
//! an effect only after the recipient verifies its signature and run binding.

use crate::{
    Application, AuthorityState, Origin, PilotError, Prepared, Receiver, Run, Start,
    VerifiedAnchor, anchor, digest, require_change,
};
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::UNIX_EPOCH,
};

const NAMESPACE: &str = "agentcottage-m2-start-wire-v1";
const START_SECONDS: u64 = 30;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub payload: String,
    pub signature: String,
}

#[derive(Debug, thiserror::Error)]
#[error("start denied by revocation")]
pub struct RevokedStart(Envelope);

impl RevokedStart {
    pub fn envelope(&self) -> &Envelope {
        &self.0
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RevocationDenial {
    kind: RevocationKind,
    prepared_digest: [u8; 32],
    pub requested_epoch: u32,
    pub current_epoch: i64,
    pub denied_at: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RevocationKind {
    StartDeniedByRevocation,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HandoffTransfer {
    pub handoff: Envelope,
    pub excerpt: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct HandoffEvidence {
    handoff: Envelope,
    accepted: Envelope,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Prepared,
    Baseline,
    Start,
    Observed,
    Handoff,
    Accepted,
}

impl Kind {
    fn signer(self) -> &'static str {
        match self {
            Self::Prepared => "executor",
            Self::Start | Self::Handoff => "owner",
            Self::Baseline | Self::Observed => "observer",
            Self::Accepted => "successor",
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    kind: Kind,
    manifest_digest: [u8; 32],
    signer_pin: [u8; 32],
    run_digest: [u8; 32],
    nonce: [u8; 32],
    grant_epoch: u32,
    issued_at: u64,
    expires_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    request_digest: Option<[u8; 32]>,
    evidence: Option<Evidence>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum RequestKind {
    StartRequest,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct StartRequest {
    kind: RequestKind,
    prepared_digest: [u8; 32],
    request_id: [u8; 32],
    issued_at: u64,
    expires_at: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Evidence {
    source_digest: [u8; 32],
    content_digest: [u8; 32],
}

fn now() -> Result<u64> {
    Ok(UNIX_EPOCH.elapsed()?.as_secs())
}

pub fn read_envelope(path: &Path) -> Result<Envelope> {
    Ok(serde_json::from_slice(&anchor::read_input(path)?)?)
}

pub fn read_handoff(path: &Path) -> Result<HandoffTransfer> {
    Ok(serde_json::from_slice(&anchor::read_input(path)?)?)
}

pub(crate) fn sign(payload: &str, key: &Path) -> Result<Envelope> {
    let mut child = Command::new("/usr/bin/ssh-keygen")
        .args(["-Y", "sign", "-q", "-n", NAMESPACE, "-f"])
        .arg(key)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let write = child
        .stdin
        .take()
        .expect("ssh-keygen stdin is piped")
        .write_all(payload.as_bytes());
    let output = child.wait_with_output()?;
    if write.is_err() || !output.status.success() {
        return Err("could not sign the M2 wire receipt".into());
    }
    Ok(Envelope {
        payload: payload.into(),
        signature: String::from_utf8(output.stdout)?,
    })
}

fn verify_signature(anchor: &VerifiedAnchor, envelope: &Envelope, role: &str) -> Result<()> {
    if envelope.payload.len() > 8_192 || envelope.signature.len() > 4_096 {
        return Err(PilotError::Denied.into());
    }
    let snapshot = tempfile::tempdir()?;
    let signers = snapshot.path().join("allowed_signers");
    let signature = snapshot.path().join("receipt.sig");
    fs::write(&signers, &anchor.signers)?;
    fs::write(&signature, &envelope.signature)?;
    if !anchor::signature_valid(
        NAMESPACE,
        role,
        &signers,
        &signature,
        envelope.payload.as_bytes(),
    )? {
        return Err(PilotError::Denied.into());
    }
    Ok(())
}

fn open_receipt(anchor: &VerifiedAnchor, envelope: &Envelope, kind: Kind) -> Result<Receipt> {
    verify_signature(anchor, envelope, kind.signer())?;
    let receipt: Receipt = serde_json::from_str(&envelope.payload)?;
    let run = Run::Wired(anchor, &receipt.nonce);
    if receipt.kind != kind
        || receipt.manifest_digest != anchor.manifest_digest
        || receipt.signer_pin != anchor.signers_digest
        || receipt.run_digest != run.fingerprint()
        || receipt.grant_epoch != anchor.intent.epoch
        || receipt.issued_at < anchor.valid_from
        || receipt.issued_at > now()?
        || receipt.expires_at > anchor.expires_at
        || receipt.request_digest.is_some()
            != (kind == Kind::Start && anchor.start_request_required)
    {
        return Err(PilotError::Denied.into());
    }
    let valid_kind = match (kind, &receipt.evidence) {
        (Kind::Prepared, None) => {
            receipt.expires_at == anchor.expires_at && receipt.issued_at < receipt.expires_at
        }
        (Kind::Start, None) => {
            receipt.issued_at < receipt.expires_at
                && receipt.expires_at - receipt.issued_at <= START_SECONDS
        }
        (Kind::Baseline, Some(proof)) => {
            receipt.expires_at == anchor.expires_at
                && receipt.issued_at < receipt.expires_at
                && proof.content_digest == anchor.intent.before
        }
        (Kind::Observed, Some(proof)) => proof.content_digest == anchor.intent.after,
        (Kind::Handoff | Kind::Accepted, Some(proof)) => {
            receipt.expires_at == anchor.expires_at
                && receipt.issued_at < receipt.expires_at
                && proof.content_digest == anchor.handoff_digest
        }
        _ => false,
    };
    if !valid_kind {
        return Err(PilotError::Denied.into());
    }
    Ok(receipt)
}

fn new_receipt(
    anchor: &VerifiedAnchor,
    nonce: [u8; 32],
    kind: Kind,
    issued_at: u64,
    expires_at: u64,
) -> Receipt {
    Receipt {
        kind,
        manifest_digest: anchor.manifest_digest,
        signer_pin: anchor.signers_digest,
        run_digest: Run::Wired(anchor, &nonce).fingerprint(),
        nonce,
        grant_epoch: anchor.intent.epoch,
        issued_at,
        expires_at,
        request_digest: None,
        evidence: None,
    }
}

fn make_receipt(anchor: &VerifiedAnchor, receipt: Receipt, key: &Path) -> Result<Envelope> {
    let payload = serde_json::to_string(&receipt)?;
    let envelope = sign(&payload, key)?;
    open_receipt(anchor, &envelope, receipt.kind)?;
    Ok(envelope)
}

fn receiver_nonce(receiver: &Receiver, anchor: &VerifiedAnchor) -> Result<[u8; 32]> {
    let binding = Run::Anchored(anchor).fingerprint();
    let bytes: Vec<u8> = receiver
        .0
        .query_row(
            "SELECT nonce FROM receiver_wire WHERE id = ?1 AND anchor_binding = ?2",
            params![anchor.intent.id, &binding[..]],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(PilotError::Denied)?;
    bytes.try_into().map_err(|_| PilotError::Denied.into())
}

pub fn prepare(
    receiver: &mut Receiver,
    anchor: &VerifiedAnchor,
    executor_key: &Path,
) -> Result<Envelope> {
    Run::Anchored(anchor).ensure_active()?;
    let mut candidate = [0_u8; 32];
    getrandom::fill(&mut candidate).map_err(|error| std::io::Error::other(error.to_string()))?;
    let binding = Run::Anchored(anchor).fingerprint();
    receiver.0.execute(
        "INSERT INTO receiver_wire (id, anchor_binding, nonce) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO NOTHING",
        params![anchor.intent.id, &binding[..], &candidate[..]],
    )?;
    let nonce = receiver_nonce(receiver, anchor)?;
    receiver.prepare_run(Run::Wired(anchor, &nonce))?;
    make_receipt(
        anchor,
        new_receipt(anchor, nonce, Kind::Prepared, now()?, anchor.expires_at),
        executor_key,
    )
}

fn source_digest(envelope: &Envelope) -> [u8; 32] {
    digest(envelope.payload.as_bytes())
}

fn observe_target(
    anchor: &VerifiedAnchor,
    source: &Envelope,
    source_kind: Kind,
    observation_kind: Kind,
    observer_key: &Path,
) -> Result<Envelope> {
    let parent = open_receipt(anchor, source, source_kind)?;
    let target = &anchor.intent.target;
    if target.canonicalize()? != *target {
        return Err(PilotError::Denied.into());
    }
    let target_digest = digest(&anchor::read_input(target)?);
    let mut observation = new_receipt(
        anchor,
        parent.nonce,
        observation_kind,
        now()?,
        parent.expires_at,
    );
    observation.evidence = Some(Evidence {
        source_digest: source_digest(source),
        content_digest: target_digest,
    });
    make_receipt(anchor, observation, observer_key)
}

pub fn observe_before(
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    observer_key: &Path,
) -> Result<Envelope> {
    observe_target(
        anchor,
        prepared,
        Kind::Prepared,
        Kind::Baseline,
        observer_key,
    )
}

pub fn observe_after(
    anchor: &VerifiedAnchor,
    start: &Envelope,
    observer_key: &Path,
) -> Result<Envelope> {
    observe_target(anchor, start, Kind::Start, Kind::Observed, observer_key)
}

fn relates_to(proof: &Receipt, source: &Receipt, source_envelope: &Envelope) -> bool {
    proof.nonce == source.nonce
        && proof.issued_at >= source.issued_at
        && proof.expires_at == source.expires_at
        && proof
            .evidence
            .as_ref()
            .is_some_and(|record| record.source_digest == source_digest(source_envelope))
}

pub fn reserve(
    origin: &mut Origin,
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    baseline: &Envelope,
) -> Result<()> {
    let receipt = open_receipt(anchor, prepared, Kind::Prepared)?;
    let baseline_proof = open_receipt(anchor, baseline, Kind::Baseline)?;
    if !relates_to(&baseline_proof, &receipt, prepared) {
        return Err(PilotError::Denied.into());
    }
    let run = Run::Wired(anchor, &receipt.nonce);
    let transaction = origin
        .0
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    Origin::reserve_on(&transaction, run, &Prepared(run.fingerprint()))?;
    require_change(transaction.execute(
        "INSERT INTO authority_wire (id, prepared_digest, baseline_digest) VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET id = excluded.id
         WHERE prepared_digest = excluded.prepared_digest AND baseline_digest = excluded.baseline_digest",
        params![anchor.intent.id, &source_digest(prepared)[..], &source_digest(baseline)[..]],
    )?)?;
    transaction.commit()?;
    Ok(())
}

pub fn sign_start_request(
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    executor_key: &Path,
) -> Result<Envelope> {
    if !anchor.start_request_required {
        return Err(PilotError::Denied.into());
    }
    let preparation = open_receipt(anchor, prepared, Kind::Prepared)?;
    let issued_at = now()?;
    let expires_at = anchor
        .expires_at
        .min(issued_at.saturating_add(START_SECONDS));
    let mut request_id = [0; 32];
    getrandom::fill(&mut request_id).map_err(|error| std::io::Error::other(error.to_string()))?;
    let request = sign(
        &serde_json::to_string(&StartRequest {
            kind: RequestKind::StartRequest,
            prepared_digest: source_digest(prepared),
            request_id,
            issued_at,
            expires_at,
        })?,
        executor_key,
    )?;
    open_start_request(anchor, prepared, &preparation, &request)?;
    Ok(request)
}

fn open_start_request(
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    preparation: &Receipt,
    envelope: &Envelope,
) -> Result<StartRequest> {
    verify_signature(anchor, envelope, "executor")?;
    let request: StartRequest = serde_json::from_str(&envelope.payload)?;
    if request.prepared_digest != source_digest(prepared)
        || request.issued_at < preparation.issued_at
        || request.issued_at > now()?
        || request.expires_at > anchor.expires_at
        || request.expires_at <= request.issued_at
        || request.expires_at - request.issued_at > START_SECONDS
    {
        return Err(PilotError::Denied.into());
    }
    check_request_fresh(request.expires_at)?;
    Ok(request)
}

fn check_request_fresh(deadline: u64) -> Result<()> {
    if now()? >= deadline {
        return Err(PilotError::ExpiredStartRequest.into());
    }
    Ok(())
}

pub fn issue(
    origin: Option<&mut Origin>,
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    owner_key: &Path,
) -> Result<Vec<u8>> {
    issue_bound(origin, anchor, prepared, None, owner_key)
}

pub fn issue_request(
    origin: Option<&mut Origin>,
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    request: &Envelope,
    owner_key: &Path,
) -> Result<Vec<u8>> {
    issue_bound(origin, anchor, prepared, Some(request), owner_key)
}

fn issue_bound(
    origin: Option<&mut Origin>,
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    request: Option<&Envelope>,
    owner_key: &Path,
) -> Result<Vec<u8>> {
    let origin = origin.ok_or(PilotError::Offline)?;
    if anchor.start_request_required != request.is_some() {
        return Err(PilotError::Denied.into());
    }
    let receipt = open_receipt(anchor, prepared, Kind::Prepared)?;
    let request_deadline = request
        .map(|envelope| open_start_request(anchor, prepared, &receipt, envelope))
        .transpose()?
        .map(|verified| verified.expires_at);
    let run = Run::Wired(anchor, &receipt.nonce);
    let prepared_digest = source_digest(prepared);
    let transaction = origin
        .0
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    if let Some(deadline) = request_deadline {
        check_request_fresh(deadline)?;
    }
    run.ensure_active()?;
    let current_epoch: i64 = transaction
        .query_row(
            "SELECT a.epoch FROM authority AS a JOIN authority_wire AS w USING (id)
             WHERE a.id = ?1 AND a.fingerprint = ?2 AND w.prepared_digest = ?3",
            params![
                anchor.intent.id,
                &run.fingerprint()[..],
                &prepared_digest[..]
            ],
            |row| row.get(0),
        )
        .optional()?
        .ok_or(PilotError::Denied)?;
    if current_epoch > i64::from(anchor.intent.epoch) {
        let denial = RevocationDenial {
            kind: RevocationKind::StartDeniedByRevocation,
            prepared_digest,
            requested_epoch: anchor.intent.epoch,
            current_epoch,
            denied_at: now()?,
        };
        let envelope = sign(&serde_json::to_string(&denial)?, owner_key)?;
        verify_revocation_denial(anchor, prepared, &envelope)?;
        if let Some(deadline) = request_deadline {
            check_request_fresh(deadline)?;
        }
        return Err(RevokedStart(envelope).into());
    }
    let issued_at = now()?;
    let deadline = request_deadline
        .unwrap_or(anchor.expires_at)
        .min(issued_at.saturating_add(START_SECONDS));
    let check_deadline: fn(u64) -> Result<()> = if request_deadline.is_some() {
        check_request_fresh
    } else {
        check_fresh
    };
    check_deadline(deadline)?;
    let mut start = new_receipt(anchor, receipt.nonce, Kind::Start, issued_at, deadline);
    start.request_digest = request.map(source_digest);
    let start = make_receipt(anchor, start, owner_key)?;
    let mut envelope_bytes = serde_json::to_vec(&start)?;
    envelope_bytes.push(b'\n');
    check_deadline(deadline)?;
    crate::request_start_on(&transaction, run)?;
    require_change(transaction.execute(
        "UPDATE authority_wire SET start_digest = ?1
         WHERE id = ?2 AND prepared_digest = ?3 AND start_digest IS NULL",
        params![
            &source_digest(&start)[..],
            anchor.intent.id,
            &prepared_digest[..]
        ],
    )?)?;
    transaction.execute(
        "INSERT INTO authority_wire_start (id, envelope, envelope_digest) VALUES (?1, ?2, ?3)",
        params![
            anchor.intent.id,
            &envelope_bytes,
            &digest(&envelope_bytes)[..]
        ],
    )?;
    check_deadline(deadline)?;
    transaction.commit()?;
    Ok(envelope_bytes)
}

/// Verify the owner's refusal of this exact preparation against its original lease.
pub fn verify_revocation_denial(
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
    envelope: &Envelope,
) -> Result<RevocationDenial> {
    let preparation = open_receipt(anchor, prepared, Kind::Prepared)?;
    verify_signature(anchor, envelope, "owner")?;
    let denial: RevocationDenial = serde_json::from_str(&envelope.payload)?;
    if denial.prepared_digest != source_digest(prepared)
        || denial.requested_epoch != anchor.intent.epoch
        || denial.current_epoch <= i64::from(denial.requested_epoch)
        || denial.denied_at < preparation.issued_at
        || denial.denied_at > now()?
        || denial.denied_at >= anchor.expires_at
    {
        return Err(PilotError::Denied.into());
    }
    Ok(denial)
}

/// Return the original signed bytes. Recovery neither mints a start nor extends its lease.
pub fn recover_start(
    origin: &Origin,
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
) -> Result<Vec<u8>> {
    let preparation = open_receipt(anchor, prepared, Kind::Prepared)?;
    let run = Run::Wired(anchor, &preparation.nonce);
    let (bytes, envelope_digest, start_digest): (Vec<u8>, Vec<u8>, Vec<u8>) = origin
        .0
        .query_row(
            "SELECT s.envelope, s.envelope_digest, w.start_digest
         FROM authority_wire_start AS s
         JOIN authority_wire AS w USING (id)
         JOIN authority AS a USING (id)
         WHERE a.id = ?1 AND a.fingerprint = ?2 AND a.started = 1 AND w.prepared_digest = ?3",
            params![
                anchor.intent.id,
                &run.fingerprint()[..],
                &source_digest(prepared)[..]
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or(PilotError::Denied)?;
    if digest(&bytes).as_slice() != envelope_digest {
        return Err(PilotError::Denied.into());
    }
    let envelope = serde_json::from_slice(&bytes)?;
    let issued = open_receipt(anchor, &envelope, Kind::Start)?;
    if issued.nonce != preparation.nonce || source_digest(&envelope).as_slice() != start_digest {
        return Err(PilotError::Denied.into());
    }
    Ok(bytes)
}

pub fn state(
    origin: &Origin,
    anchor: &VerifiedAnchor,
    prepared: &Envelope,
) -> Result<AuthorityState> {
    let receipt = open_receipt(anchor, prepared, Kind::Prepared)?;
    Ok(Origin::query_state(
        &origin.0,
        Run::Wired(anchor, &receipt.nonce),
    )?)
}

pub fn settle(
    origin: &mut Origin,
    anchor: &VerifiedAnchor,
    start: &Envelope,
    readback: &Envelope,
) -> Result<()> {
    let issued = open_receipt(anchor, start, Kind::Start)?;
    let observed = open_receipt(anchor, readback, Kind::Observed)?;
    if !relates_to(&observed, &issued, start) {
        return Err(PilotError::Denied.into());
    }
    let run = Run::Wired(anchor, &issued.nonce);
    let transaction = origin
        .0
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    require_change(transaction.execute(
        "UPDATE authority_wire SET observed_digest = ?1
         WHERE id = ?2 AND start_digest = ?3 AND (observed_digest IS NULL OR observed_digest = ?1)",
        params![
            &source_digest(readback)[..],
            anchor.intent.id,
            &source_digest(start)[..]
        ],
    )?)?;
    require_change(transaction.execute(
        "UPDATE authority SET settled = 1 WHERE id = ?1 AND fingerprint = ?2 AND started = 1",
        params![anchor.intent.id, &run.fingerprint()[..]],
    )?)?;
    transaction.commit()?;
    Ok(())
}

pub fn authorize_handoff(
    origin: &Origin,
    anchor: &VerifiedAnchor,
    observed: &Envelope,
    owner_key: &Path,
) -> Result<Envelope> {
    let proof = open_receipt(anchor, observed, Kind::Observed)?;
    let run = Run::Wired(anchor, &proof.nonce);
    let transaction = Transaction::new_unchecked(&origin.0, TransactionBehavior::Immediate)?;
    run.ensure_active()?;
    let settled: bool = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM authority_wire AS w JOIN authority AS a USING (id)
           WHERE a.id = ?1 AND a.fingerprint = ?2 AND a.settled = 1 AND w.observed_digest = ?3
             AND a.epoch = ?4
         )",
        params![
            anchor.intent.id,
            &run.fingerprint()[..],
            &source_digest(observed)[..],
            proof.grant_epoch
        ],
        |row| row.get(0),
    )?;
    if !settled {
        return Err(PilotError::Denied.into());
    }
    let handoff = handoff_receipt(anchor, proof.nonce, Kind::Handoff, observed, owner_key)?;
    run.ensure_active()?;
    transaction.commit()?;
    Ok(handoff)
}

pub fn export_handoff(
    origin: &Origin,
    anchor: &VerifiedAnchor,
    observed: &Envelope,
    excerpt: &Path,
    owner_key: &Path,
) -> Result<HandoffTransfer> {
    let excerpt = String::from_utf8(anchor::read_input(excerpt)?)?;
    if digest(excerpt.as_bytes()) != anchor.handoff_digest {
        return Err(PilotError::Denied.into());
    }
    Ok(HandoffTransfer {
        handoff: authorize_handoff(origin, anchor, observed, owner_key)?,
        excerpt,
    })
}

fn handoff_receipt(
    anchor: &VerifiedAnchor,
    nonce: [u8; 32],
    kind: Kind,
    source: &Envelope,
    key: &Path,
) -> Result<Envelope> {
    let mut receipt = new_receipt(anchor, nonce, kind, now()?, anchor.expires_at);
    receipt.evidence = Some(Evidence {
        source_digest: source_digest(source),
        content_digest: anchor.handoff_digest,
    });
    make_receipt(anchor, receipt, key)
}

pub fn accept_handoff(
    anchor: &VerifiedAnchor,
    handoff: &Envelope,
    excerpt: &[u8],
    successor_key: &Path,
) -> Result<Envelope> {
    let receipt = open_receipt(anchor, handoff, Kind::Handoff)?;
    check_fresh(receipt.expires_at)?;
    if digest(excerpt) != anchor.handoff_digest {
        return Err(PilotError::Denied.into());
    }
    handoff_receipt(
        anchor,
        receipt.nonce,
        Kind::Accepted,
        handoff,
        successor_key,
    )
}

pub fn record_handoff(
    origin: &mut Origin,
    anchor: &VerifiedAnchor,
    handoff: &Envelope,
    accepted: &Envelope,
) -> Result<()> {
    let delivery = open_receipt(anchor, handoff, Kind::Handoff)?;
    let read = open_receipt(anchor, accepted, Kind::Accepted)?;
    if !relates_to(&read, &delivery, handoff) {
        return Err(PilotError::Denied.into());
    }
    let run = Run::Wired(anchor, &delivery.nonce);
    let proof = delivery.evidence.as_ref().ok_or(PilotError::Denied)?;
    let mut bytes = serde_json::to_vec(&HandoffEvidence {
        handoff: handoff.clone(),
        accepted: accepted.clone(),
    })?;
    bytes.push(b'\n');
    let transaction = origin
        .0
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    require_change(transaction.execute(
        "UPDATE authority_wire SET handoff_digest = ?1, accepted_digest = ?2
         WHERE id = ?3 AND observed_digest = ?4
           AND (handoff_digest IS NULL OR (handoff_digest = ?1 AND accepted_digest = ?2))
           AND EXISTS(SELECT 1 FROM authority WHERE id = ?3 AND fingerprint = ?5 AND settled = 1)",
        params![
            &source_digest(handoff)[..],
            &source_digest(accepted)[..],
            anchor.intent.id,
            &proof.source_digest[..],
            &run.fingerprint()[..]
        ],
    )?)?;
    require_change(transaction.execute(
        "INSERT INTO authority_wire_handoff (id, receipt_pair, pair_digest)
         VALUES (?1, ?2, ?3)
         ON CONFLICT (id) DO UPDATE SET id = excluded.id
         WHERE receipt_pair = excluded.receipt_pair AND pair_digest = excluded.pair_digest",
        params![anchor.intent.id, &bytes, &digest(&bytes)[..]],
    )?)?;
    transaction.commit()?;
    Ok(())
}

pub fn recover_handoff(
    origin: &Origin,
    anchor: &VerifiedAnchor,
    observed: &Envelope,
) -> Result<Vec<u8>> {
    let observation = open_receipt(anchor, observed, Kind::Observed)?;
    let run = Run::Wired(anchor, &observation.nonce);
    let (bytes, stored_digest, handoff_digest, acceptance_digest): (
        Vec<u8>,
        Vec<u8>,
        Vec<u8>,
        Vec<u8>,
    ) = origin
        .0
        .query_row(
            "SELECT h.receipt_pair, h.pair_digest, w.handoff_digest, w.accepted_digest
             FROM authority_wire_handoff AS h
             JOIN authority_wire AS w USING (id)
             JOIN authority AS a USING (id)
             WHERE a.id = ?1 AND a.fingerprint = ?2 AND a.settled = 1 AND w.observed_digest = ?3",
            params![
                anchor.intent.id,
                &run.fingerprint()[..],
                &source_digest(observed)[..]
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?
        .ok_or(PilotError::Denied)?;
    if digest(&bytes).as_slice() != stored_digest {
        return Err(PilotError::Denied.into());
    }
    let pair: HandoffEvidence = serde_json::from_slice(&bytes)?;
    let delivery = open_receipt(anchor, &pair.handoff, Kind::Handoff)?;
    let receipt = open_receipt(anchor, &pair.accepted, Kind::Accepted)?;
    if source_digest(&pair.handoff).as_slice() != handoff_digest
        || source_digest(&pair.accepted).as_slice() != acceptance_digest
        || delivery.nonce != observation.nonce
        || delivery
            .evidence
            .as_ref()
            .is_none_or(|record| record.source_digest != source_digest(observed))
        || !relates_to(&receipt, &delivery, &pair.handoff)
    {
        return Err(PilotError::Denied.into());
    }
    Ok(bytes)
}

pub fn revoke(origin: &mut Origin, anchor: &VerifiedAnchor, prepared: &Envelope) -> Result<i64> {
    let receipt = open_receipt(anchor, prepared, Kind::Prepared)?;
    Ok(origin.revoke_run(Run::Wired(anchor, &receipt.nonce))?)
}

pub fn apply(
    receiver: &mut Receiver,
    anchor: &VerifiedAnchor,
    start: &Envelope,
) -> Result<Application> {
    let receipt = open_receipt(anchor, start, Kind::Start)?;
    let nonce = receiver_nonce(receiver, anchor)?;
    if receipt.nonce != nonce {
        return Err(PilotError::Denied.into());
    }
    let run = Run::Wired(anchor, &nonce);
    Ok(receiver.apply_run(run, &Start(run.fingerprint(), Some(receipt.expires_at)))?)
}

fn check_fresh(deadline: u64) -> Result<()> {
    if now()? >= deadline {
        return Err(PilotError::Denied.into());
    }
    Ok(())
}

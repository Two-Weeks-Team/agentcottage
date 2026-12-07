use crate::{
    broker_reply::{Channel, reference},
    crossed::{Key, Runs},
    ledger::{Arm, Kind, MeterEvent, Outcome, Phase},
    linked_capture::attestation::{Binding, Signer, canonical_digest, distinct_keys},
    signed::{decode_hex, digest_hex},
    signed_broker::Request,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod cold_start;
pub(crate) mod comparator;
pub(crate) mod condition;
pub(crate) mod joint;
pub(crate) mod proof;
pub(crate) mod source;
pub(crate) mod transport;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Roster {
    schema: String,
    plan_sha256: String,
    oracle_sha256: String,
    attempt_nonce: String,
    custodian: Signer,
    launcher: Signer,
    meter: Signer,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    key: Key,
    arm: Arm,
    root: String,
    run: String,
    directory_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Launch {
    id: String,
    run: String,
    phase: Phase,
    kind: Kind,
    operation: String,
    retry_of: Option<String>,
    request_json: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct MeterContact {
    event: MeterEvent,
    run: String,
    channel: Channel,
    units: u8,
    nonce: String,
    request_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AllocationPin {
    key: Key,
    sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signatures {
    custodian: String,
    launcher: String,
    meter: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    schema: String,
    assignments: Vec<Assignment>,
    launches: Vec<Launch>,
    meter: Vec<MeterContact>,
    allocation_pins: Vec<AllocationPin>,
    signatures: Signatures,
}

impl Capture {
    pub(crate) fn match_batch_delivery(
        &self,
        plan: &crate::batch_admission::Plan,
        delivery: &crate::batch_admission::Capture,
        source: &source::Observations,
        runs: &crate::crossed::Runs,
    ) -> Result<(), String> {
        let [cell] = runs.cells.as_slice() else {
            return Err("batch delivery requires one supplied crossed profile".into());
        };
        let attempts: Vec<_> = self
            .meter
            .iter()
            .filter(|row| !row.event.kind.is_policy_contact())
            .collect();
        let [attempt] = attempts.as_slice() else {
            return Err("batch delivery physical preparation inventory disagrees".into());
        };
        if attempt.event.id != format!("batch-preparation-{}", delivery.preparation_pin())
            || attempt.event.payer != Arm::Candidate
            || attempt.event.kind != Kind::Acquire
            || attempt.event.phase != Phase::BeforeEpisode
            || attempt.event.operation != "local-coverage-prepare"
            || attempt.event.endpoint != "registry-fixture"
            || attempt.event.outcome != Outcome::Delivered
            || attempt.units != 1
            || !cell.allocation.rows.iter().any(|row| {
                row.request_id == attempt.event.id && row.beneficiaries == [Arm::Candidate]
            })
        {
            return Err(
                "batch delivery does not match the authenticated preparation charge".into(),
            );
        }
        let processes = source.proof_processes();
        for assignment in self
            .assignments
            .iter()
            .filter(|row| matches!(row.arm, Arm::Candidate | Arm::ScheduleBroadcast))
        {
            if assignment.key != cell.key
                || !plan.matches_directory(&assignment.root, &assignment.directory_sha256)
            {
                return Err("batch delivery assignment disagrees with the supplied profile".into());
            }
            let reliance = if assignment.arm == Arm::Candidate {
                Some(
                    cell.policy
                        .rows
                        .iter()
                        .find(|row| row.arm == assignment.arm && row.root == assignment.root)
                        .ok_or("missing candidate proof-use record")?
                        .relied_on_proof,
                )
            } else {
                None
            };
            let launches: Vec<_> = self
                .launches
                .iter()
                .filter(|row| row.run == assignment.run && row.kind.is_policy_contact())
                .collect();
            let matched = processes
                .get(assignment.run.as_str())
                .and_then(|process| process.common_origin(&launches))
                .is_some_and(|(terminal, replies)| {
                    delivery.matches_origin(
                        &assignment.root,
                        assignment.arm,
                        terminal,
                        &replies,
                        reliance,
                    )
                });
            if !matched {
                return Err(
                    "batch delivery terminal or reply differs from the admitted source".into(),
                );
            }
        }
        Ok(())
    }
}

#[derive(Serialize)]
pub(crate) struct Admission {
    pub(crate) physical_attempts: usize,
    pub(crate) unrecorded_attempts: usize,
}

fn authenticate(
    binding: &Binding<'_>,
    roster: &Roster,
    oracle_pin: &str,
    capture: &Capture,
) -> Result<(), String> {
    if roster.schema != "agentcottage.h1.physical-cost-roster-development.v1"
        || capture.schema != "agentcottage.h1.physical-cost-capture-development.v2"
        || roster.plan_sha256 != binding.plan_sha256
        || roster.oracle_sha256 != oracle_pin
        || decode_hex::<32>(&roster.attempt_nonce).is_none()
    {
        return Err("physical cost roster schema or frozen experiment binding mismatch".into());
    }
    let [custody, launcher, meter] =
        distinct_keys([&roster.custodian, &roster.launcher, &roster.meter])?;
    let cost_payload = json!({"meter": capture.meter, "allocation_pins": capture.allocation_pins});
    if !binding.verify(
        "custodian",
        &custody,
        &capture.assignments,
        &capture.signatures.custodian,
    )? {
        return Err("physical cost custody signature failed".into());
    }
    if !binding.verify(
        "launcher",
        &launcher,
        &capture.launches,
        &capture.signatures.launcher,
    )? {
        return Err("physical cost launcher signature failed".into());
    }
    if !binding.verify("meter", &meter, &cost_payload, &capture.signatures.meter)? {
        return Err("physical cost meter signature failed".into());
    }
    Ok(())
}

fn custody_assignments<'a>(
    runs: &Runs,
    capture: &'a Capture,
) -> Result<BTreeMap<&'a str, &'a Assignment>, String> {
    let mut expected = BTreeSet::new();
    for cell in &runs.cells {
        for row in &cell.policy.rows {
            if !expected.insert((cell.key, row.arm, row.root.as_str())) {
                return Err("repeated submitted H1 assignment".into());
            }
        }
    }
    let mut runs_by_id = BTreeMap::new();
    let mut directories = BTreeMap::new();
    for assignment in &capture.assignments {
        if !reference(&assignment.run)
            || decode_hex::<32>(&assignment.directory_sha256).is_none()
            || !expected.remove(&(assignment.key, assignment.arm, assignment.root.as_str()))
            || runs_by_id
                .insert(assignment.run.as_str(), assignment)
                .is_some()
        {
            return Err("repeated or foreign H1 custody assignment".into());
        }
        if directories
            .insert(assignment.root.as_str(), &assignment.directory_sha256)
            .is_some_and(|prior| prior != &assignment.directory_sha256)
        {
            return Err("H1 custody assignment changed the common root directory".into());
        }
    }
    if !expected.is_empty() {
        return Err("missing H1 custody assignment for a submitted run".into());
    }
    Ok(runs_by_id)
}

fn joined_attempts<'a>(
    capture: &'a Capture,
    assignments: &BTreeMap<&str, &Assignment>,
) -> Result<BTreeMap<Key, Vec<&'a MeterEvent>>, String> {
    let mut meter = BTreeMap::new();
    for row in &capture.meter {
        if meter.insert(row.event.id.as_str(), row).is_some() {
            return Err("each launch requires one independently metered charge".into());
        }
    }
    let mut seen_pins = BTreeSet::new();
    let mut seen_nonces = BTreeSet::new();
    let mut admitted = BTreeMap::<&str, (&Launch, &MeterEvent)>::new();
    let mut retried = BTreeSet::new();
    let mut sequences = BTreeMap::new();
    let mut by_cell = BTreeMap::<Key, Vec<&MeterEvent>>::new();
    for launch in &capture.launches {
        let assignment = assignments
            .get(launch.run.as_str())
            .ok_or("launch has no H1 custody assignment")?;
        let contact = meter
            .remove(launch.id.as_str())
            .ok_or("each launch requires one independently metered charge")?;
        if contact.run != assignment.run {
            return Err("independent meter run disagrees with custody assignment".into());
        }
        let event = &contact.event;
        if contact.units != 1 {
            return Err("each physical request must have exactly one charge".into());
        }
        let request: Request = serde_json::from_str(&launch.request_json)
            .map_err(|_| "invalid captured request bytes")?;
        request.validate()?;
        let request_pin = digest_hex(launch.request_json.as_bytes());
        if !seen_pins.insert(request_pin.clone()) || !seen_nonces.insert(request.nonce.clone()) {
            return Err("reused request or nonce across H1 attempts".into());
        }
        let sequence = sequences
            .entry((launch.run.as_str(), launch.phase == Phase::DuringEpisode))
            .or_insert(1);
        if request.scope_sha256 != assignment.directory_sha256
            || request.sequence != *sequence
            || event.root.as_deref() != Some(assignment.root.as_str())
            || event.payer != assignment.arm
            || event.kind != launch.kind
            || event.phase != launch.phase
            || event.operation != launch.operation
            || event.endpoint != request.endpoint
            || contact.channel != request.channel
            || contact.request_sha256 != request_pin
            || contact.nonce != request.nonce
            || (matches!(launch.kind, Kind::Schedule | Kind::Advisory)
                && request.channel != Channel::Route)
            || (launch.kind == Kind::Registry && request.channel != Channel::Registry)
        {
            return Err(
                "physical meter binding disagrees with the launch, request or custody scope".into(),
            );
        }
        *sequence += 1;
        match &launch.retry_of {
            None if event.attempt == 1 => {}
            Some(prior) => {
                let (previous_launch, previous) = admitted
                    .get(prior.as_str())
                    .ok_or("ineligible physical retry predecessor")?;
                if !matches!(previous.outcome, Outcome::Timeout | Outcome::Unrecorded)
                    || previous_launch.run != launch.run
                    || previous.phase != event.phase
                    || previous.kind != event.kind
                    || previous.endpoint != event.endpoint
                    || previous.operation != event.operation
                    || previous.attempt.checked_add(1) != Some(event.attempt)
                    || !retried.insert(prior.as_str())
                {
                    return Err("ineligible physical retry predecessor".into());
                }
            }
            _ => {
                return Err(
                    "repeated physical attempt requires a charged retry predecessor".into(),
                );
            }
        }
        admitted.insert(launch.id.as_str(), (launch, event));
        by_cell.entry(assignment.key).or_default().push(event);
    }
    if !meter.is_empty() {
        return Err("each launch requires one independently metered charge and no extras".into());
    }
    Ok(by_cell)
}

pub(crate) fn admit(
    binding: &Binding<'_>,
    oracle_pin: &str,
    roster: &Roster,
    capture: &Capture,
    runs: &Runs,
) -> Result<Admission, String> {
    authenticate(binding, roster, oracle_pin, capture)?;
    let assignments = custody_assignments(runs, capture)?;
    let mut by_cell = joined_attempts(capture, &assignments)?;
    let mut allocation_pins = BTreeMap::new();
    for row in &capture.allocation_pins {
        if allocation_pins
            .insert(row.key, row.sha256.as_str())
            .is_some()
        {
            return Err("duplicate signed H1 allocation commitment".into());
        }
    }
    for cell in &runs.cells {
        let submitted = cell.meter.requests.iter();
        let authenticated = by_cell.remove(&cell.key).unwrap_or_default();
        if !submitted.eq(authenticated) {
            return Err("submitted H1 cost rows disagree with physical capture".into());
        }
        let pin = allocation_pins
            .remove(&cell.key)
            .ok_or("missing signed H1 allocation commitment")?;
        if pin != canonical_digest(&cell.allocation)? {
            return Err("signed H1 allocation commitment mismatch".into());
        }
    }
    if !by_cell.is_empty() || !allocation_pins.is_empty() {
        return Err("cost capture includes an unassigned H1 cell".into());
    }
    Ok(Admission {
        physical_attempts: capture.meter.len(),
        unrecorded_attempts: capture
            .meter
            .iter()
            .filter(|row| row.event.outcome == Outcome::Unrecorded)
            .count(),
    })
}

//! Admit a bounded public two-arm batch delivery from pinned capture bytes.

use crate::{
    crossed::Oracle,
    ledger::Arm,
    model::{Grant, Source},
    signed::{Trust, digest_hex},
    stream, witness,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Cursor,
};

pub(crate) mod matrix;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    schema: String,
    batch_sha256: String,
    witness_trust_sha256: String,
    preparation_request_sha256: String,
    oracle_sha256: String,
    broadcast_contacts: usize,
    cases: Vec<Assigned>,
}

impl Plan {
    pub(crate) fn matches_directory(&self, case_id: &str, pin: &str) -> bool {
        self.cases
            .iter()
            .any(|row| row.case_id == case_id && row.directory_sha256 == pin)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Assigned {
    case_id: String,
    directory_sha256: String,
    preload_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    schema: String,
    trust_json: String,
    batch_json: String,
    preparation_request_json: String,
    preparation_stdout: String,
    preparation_stderr: String,
    preparation_exit: i32,
    cases: Vec<CaseCapture>,
}

impl Capture {
    pub(crate) fn preparation_pin(&self) -> String {
        digest_hex(self.preparation_request_json.as_bytes())
    }

    pub(crate) fn matches_origin(
        &self,
        root: &str,
        arm: Arm,
        terminal: &str,
        replies: &[String],
        reliance: Option<bool>,
    ) -> bool {
        let Some(case) = self.cases.iter().find(|case| case.case_id == root) else {
            return false;
        };
        let process = match arm {
            Arm::Candidate => &case.candidate,
            Arm::ScheduleBroadcast => &case.schedule_broadcast,
            _ => return false,
        };
        matches!(process.frames.last(), Some(Frame::Stdout(frame)) if frame == terminal)
            && reliance.is_none_or(|expected| {
                serde_json::from_str::<Terminal>(terminal)
                    .is_ok_and(|value| value.relied_on_proof == expected)
            })
            && process
                .frames
                .iter()
                .filter_map(|frame| match frame {
                    Frame::Stdin(reply) => Some(reply),
                    Frame::Stdout(_) => None,
                })
                .eq(replies)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseCapture {
    case_id: String,
    candidate: Process,
    schedule_broadcast: Process,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Process {
    startup: String,
    frames: Vec<Frame>,
    exit: i32,
    remaining_stdout: String,
    stderr: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Frame {
    Stdin(String),
    Stdout(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreparationRequest {
    endpoint: String,
    payer: Arm,
    batch_sha256: String,
    trust_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Transport {
    schema: String,
    attempts: Vec<PreparationAttempt>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreparationAttempt {
    request_sha256: String,
    endpoint: String,
    payer: Arm,
    units: usize,
    delivered: bool,
}

#[derive(Deserialize)]
struct Terminal {
    case_id: String,
    attempts: Vec<String>,
    grant: Grant,
    source: Source,
    relied_on_proof: bool,
}

struct Verified<'a> {
    terminal: Terminal,
    reply_frames: Vec<&'a str>,
}

fn one_line(frame: &str) -> bool {
    frame
        .strip_suffix('\n')
        .is_some_and(|body| !body.is_empty() && !body.contains('\n'))
}

#[derive(Serialize)]
pub(crate) struct Report {
    schema: &'static str,
    scope: &'static str,
    assigned: usize,
    verified_preloads: usize,
    preparation_attempts: usize,
    candidate_contacts: usize,
    schedule_contacts: usize,
    candidate_source_exact: usize,
    schedule_source_exact: usize,
    paired_source_losses: usize,
    candidate_grant_errors: usize,
    schedule_grant_errors: usize,
    passed: bool,
}

fn verify_preparation(
    plan: &Plan,
    capture: &Capture,
    transport: &Transport,
    trust: &Trust,
) -> Result<Vec<witness::BatchRow>, String> {
    let request_pin = digest_hex(capture.preparation_request_json.as_bytes());
    let request: PreparationRequest = serde_json::from_str(&capture.preparation_request_json)
        .map_err(|_| "invalid bounded preparation request")?;
    let [attempt] = transport.attempts.as_slice() else {
        return Err("expected one recorded preparation attempt".into());
    };
    if request_pin != plan.preparation_request_sha256
        || request.endpoint != "local-batch-preparation"
        || request.batch_sha256 != plan.batch_sha256
        || request.trust_sha256 != plan.witness_trust_sha256
        || request.payer != Arm::Candidate
        || attempt.request_sha256 != request_pin
        || attempt.endpoint != request.endpoint
        || attempt.payer != request.payer
        || attempt.units != 1
        || !attempt.delivered
    {
        return Err("preparation scope, payer or transport charge disagrees".into());
    }
    if digest_hex(capture.batch_json.as_bytes()) != plan.batch_sha256 {
        return Err("captured batch does not match its pin".into());
    }
    let rows = witness::prepare_batch(
        trust,
        serde_json::from_str(&capture.batch_json).map_err(|_| "invalid captured batch input")?,
    )?;
    let expected = witness::batch_output(&plan.batch_sha256, &plan.witness_trust_sha256, &rows);
    let output = serde_json::to_string(&expected).map_err(|_| "cannot encode prepared response")?;
    if capture.preparation_exit != 0
        || !capture.preparation_stderr.is_empty()
        || capture.preparation_stdout != output + "\n"
    {
        return Err("captured preparation response disagrees with the batch".into());
    }
    Ok(rows)
}

fn replay<'a>(
    process: &'a Process,
    assignment: &Assigned,
    trust_pin: &str,
    arm: &str,
) -> Result<Verified<'a>, String> {
    if process.exit != 0 || !process.stderr.is_empty() || !process.remaining_stdout.is_empty() {
        return Err("recorded inquiry did not exit cleanly".into());
    }
    let Some((Frame::Stdout(last), exchanges)) = process.frames.split_last() else {
        return Err("missing recorded inquiry terminal".into());
    };
    if !one_line(last) {
        return Err("invalid recorded inquiry terminal boundary".into());
    }
    let mut input = process.startup.as_bytes().to_vec();
    let mut expected = Vec::new();
    let mut reply_frames = Vec::new();
    let chunks = exchanges.chunks_exact(2);
    if !chunks.remainder().is_empty() {
        return Err("invalid recorded inquiry exchange count".into());
    }
    for chunk in chunks {
        let [Frame::Stdout(dispatch), Frame::Stdin(reply)] = chunk else {
            return Err("invalid recorded inquiry exchange order".into());
        };
        if !one_line(dispatch) || !one_line(reply) {
            return Err("invalid recorded inquiry frame boundary".into());
        }
        expected.extend_from_slice(dispatch.as_bytes());
        input.extend_from_slice(reply.as_bytes());
        reply_frames.push(reply.as_str());
    }
    expected.extend_from_slice(last.as_bytes());
    let mut cursor = Cursor::new(input.as_slice());
    let mut observed = Vec::new();
    stream::serve_preloaded(
        &mut cursor,
        &mut observed,
        arm,
        &assignment.directory_sha256,
        trust_pin,
        &assignment.preload_sha256,
    )?;
    if cursor.position() != input.len() as u64 || observed != expected {
        return Err("recorded inquiry frames disagree with exact replay".into());
    }
    let terminal: Terminal =
        serde_json::from_str(last).map_err(|_| "invalid recorded inquiry terminal")?;
    if terminal.case_id != assignment.case_id || terminal.attempts.len() != reply_frames.len() {
        return Err("recorded inquiry terminal has the wrong case or attempts".into());
    }
    Ok(Verified {
        terminal,
        reply_frames,
    })
}

pub(crate) fn audit(
    plan: &Plan,
    capture: &Capture,
    transport: &Transport,
    oracle: &Oracle,
    oracle_pin: &str,
) -> Result<Report, String> {
    if plan.schema != "agentcottage.h1.batch-delivery-plan.v1"
        || capture.schema != "agentcottage.h1.batch-delivery-capture.v1"
        || transport.schema != "agentcottage.h1.batch-delivery-transport.v1"
        || oracle.schema != "agentcottage.h1.crossed-oracle.v1"
        || oracle_pin != plan.oracle_sha256
        || plan.cases.is_empty()
        || plan.broadcast_contacts == 0
    {
        return Err("invalid batch delivery scope or oracle pin".into());
    }
    let trust =
        Trust::from_pinned_bytes(capture.trust_json.as_bytes(), &plan.witness_trust_sha256)?;
    let prepared = verify_preparation(plan, capture, transport, &trust)?;
    let prepared: BTreeMap<_, _> = prepared
        .iter()
        .map(|row| (row.case_id.as_str(), row))
        .collect();
    let assigned: BTreeSet<_> = plan.cases.iter().map(|row| row.case_id.as_str()).collect();
    let observed: BTreeMap<_, _> = capture
        .cases
        .iter()
        .map(|row| (row.case_id.as_str(), row))
        .collect();
    let oracle_rows: BTreeMap<_, _> = oracle
        .rows
        .iter()
        .map(|row| (row.root.as_str(), row))
        .collect();
    if assigned.len() != plan.cases.len()
        || observed.len() != capture.cases.len()
        || oracle_rows.len() != oracle.rows.len()
        || !observed.keys().copied().eq(assigned.iter().copied())
        || !oracle_rows.keys().copied().eq(assigned.iter().copied())
        || !prepared.keys().all(|case| assigned.contains(case))
    {
        return Err("assigned case, capture or oracle inventory disagrees".into());
    }
    let mut report = Report {
        schema: "agentcottage.h1.batch-delivery-audit.v1",
        scope: "public_synthetic_pinned_two_arm_delivery",
        assigned: assigned.len(),
        verified_preloads: 0,
        preparation_attempts: transport.attempts.len(),
        candidate_contacts: transport.attempts[0].units,
        schedule_contacts: 0,
        candidate_source_exact: 0,
        schedule_source_exact: 0,
        paired_source_losses: 0,
        candidate_grant_errors: 0,
        schedule_grant_errors: 0,
        passed: false,
    };
    let mut roots = BTreeSet::new();
    for assignment in &plan.cases {
        let captured = observed[assignment.case_id.as_str()];
        if captured.candidate.startup != captured.schedule_broadcast.startup {
            return Err("policy startup bytes disagree".into());
        }
        let (case, attachments) = stream::captured_preloaded_scope(
            &captured.candidate.startup,
            &assignment.directory_sha256,
            &plan.witness_trust_sha256,
            &assignment.preload_sha256,
        )?;
        let label = oracle_rows[assignment.case_id.as_str()];
        if case.id != assignment.case_id
            || case.target != label.target
            || !roots.insert(case.root.clone())
        {
            return Err("directory does not match its assigned oracle scope".into());
        }
        let prepared_case = prepared.get(case.id.as_str());
        if let Some(row) = prepared_case
            && row.directory_scope_sha256 != witness::directory_scope_sha256(&case)?
        {
            return Err("prepared directory differs from the observed case scope".into());
        }
        if !attachments.is_empty() {
            let row = prepared_case.ok_or("preload has no prepared statement for its case")?;
            let mut roles = BTreeSet::new();
            if !attachments.iter().all(|attachment| {
                roles.insert(attachment.witness)
                    && trust.verify_attachment(row.prepared.statement.as_bytes(), attachment)
            }) || roles.len() < 2
            {
                return Err("preload signatures do not match the prepared case statement".into());
            }
            report.verified_preloads += 1;
        }
        let candidate = replay(
            &captured.candidate,
            assignment,
            &plan.witness_trust_sha256,
            "candidate",
        )?;
        let broadcast = replay(
            &captured.schedule_broadcast,
            assignment,
            &plan.witness_trust_sha256,
            "schedule_broadcast",
        )?;
        if candidate.terminal.relied_on_proof && prepared_case.is_none() {
            return Err("candidate proof reliance has no prepared case statement".into());
        }
        if !broadcast.reply_frames.starts_with(&candidate.reply_frames) {
            return Err("policy transcripts disagree on reached reply bytes or order".into());
        }
        let candidate_exact = candidate.terminal.source == label.source;
        let broadcast_exact = broadcast.terminal.source == label.source;
        report.candidate_contacts += candidate.reply_frames.len();
        report.schedule_contacts += broadcast.reply_frames.len();
        report.candidate_source_exact += usize::from(candidate_exact);
        report.schedule_source_exact += usize::from(broadcast_exact);
        report.paired_source_losses += usize::from(broadcast_exact && !candidate_exact);
        report.candidate_grant_errors += usize::from(candidate.terminal.grant != label.grant);
        report.schedule_grant_errors += usize::from(broadcast.terminal.grant != label.grant);
    }
    if report.schedule_contacts != plan.broadcast_contacts {
        return Err("baseline contact denominator differs from the plan".into());
    }
    report.passed = report.candidate_source_exact == report.assigned
        && report.schedule_source_exact == report.assigned
        && report.paired_source_losses == 0
        && report.candidate_grant_errors == 0
        && report.schedule_grant_errors == 0
        && (report.candidate_contacts as u128) * 10 <= (report.schedule_contacts as u128) * 7;
    Ok(report)
}

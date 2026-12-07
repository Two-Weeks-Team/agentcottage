use super::{Assignment, Capture, Launch, MeterContact, Roster, transport};
use crate::{
    broker_reply::{Channel, Normalized},
    crossed::{Observed, Runs},
    ledger::{Arm, Outcome, Phase},
    linked_capture::attestation::{Binding, Signer, additional_key, canonical_digest},
    model::{Grant, Source},
    run::registry_claim_is_current,
    signed::digest_hex,
    signed_broker::{self, Request},
    stream::{captured_pinned_case, captured_pinned_case_with_trust, replay_pinned_candidate},
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Cursor};

mod frozen;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scope {
    schema: String,
    plan_sha256: String,
    cost_roster_sha256: String,
    transport_scope_sha256: String,
    assignments_sha256: String,
    broker_roster_sha256: String,
    observer: Signer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    processes: Vec<Process>,
    signature: String,
}

impl Observations {
    pub(super) fn terminals(&self) -> BTreeMap<&str, &str> {
        self.processes
            .iter()
            .filter_map(|process| Some((process.run.as_str(), process.terminal_json.as_deref()?)))
            .collect()
    }

    pub(super) fn proof_processes(&self) -> BTreeMap<&str, &Process> {
        self.processes
            .iter()
            .map(|process| (process.run.as_str(), process))
            .collect()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Process {
    run: String,
    startup_sha256: String,
    interface: Interface,
    startup_json: Option<String>,
    reads: Vec<ReplyRead>,
    terminal_json: Option<String>,
    exit_code: i32,
    stderr: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    frozen: Option<frozen::Transcript>,
}

impl Process {
    pub(super) fn uses_preload_interface(&self) -> bool {
        self.terminal_json.as_deref().is_some_and(|terminal| {
            serde_json::from_str::<serde_json::Value>(terminal)
                .is_ok_and(|frame| frame.get("preloaded_checks").is_some())
        })
    }

    // The caller has already authenticated and admitted the underlying source row.
    pub(super) fn cold_start(
        &self,
        assignment: &Assignment,
        trust_pin: &str,
    ) -> super::cold_start::Boundary {
        use super::cold_start::Boundary;
        if self.uses_preload_interface() {
            return Boundary::PreloadInterface;
        }
        match (assignment.arm, self.interface) {
            (Arm::Candidate | Arm::ScheduleBroadcast, Interface::ModernStream) => {
                let matches = self.startup_json.as_deref().is_some_and(|raw| {
                    captured_pinned_case_with_trust(
                        raw,
                        &assignment.directory_sha256,
                        &assignment.root,
                        Some(trust_pin),
                    )
                    .is_some()
                });
                if matches {
                    Boundary::ObservedPinned
                } else {
                    Boundary::PinnedStartupDisagrees
                }
            }
            (Arm::ScheduleBroadcast | Arm::FrozenR21, Interface::FrozenR21) => {
                Boundary::ObservedFrozen
            }
            _ => Boundary::OpaqueStartup,
        }
    }

    pub(super) fn common_origin(&self, launches: &[&Launch]) -> Option<(&str, Vec<String>)> {
        if self.interface != Interface::CommonAdapter || self.reads.len() != launches.len() {
            return None;
        }
        let terminal = self.terminal_json.as_deref()?;
        let replies = self
            .reads
            .iter()
            .zip(launches)
            .map(|(read, launch)| {
                let request: Request = serde_json::from_str(&launch.request_json).ok()?;
                let consumed: serde_json::Value =
                    serde_json::from_str(read.consumed_json.as_deref()?).ok()?;
                let response = consumed
                    .get("route_reply")
                    .filter(|reply| !reply.is_null())?;
                Some(
                    serde_json::json!({
                        "sequence": request.sequence,
                        "route": request.endpoint,
                        "response": response
                    })
                    .to_string()
                        + "\n",
                )
            })
            .collect::<Option<Vec<_>>>()?;
        Some((terminal, replies))
    }

    pub(super) fn replay_modern_proof(
        &self,
        directory_pin: &str,
        trust_pin: &str,
    ) -> Option<Result<bool, String>> {
        if self.interface != Interface::ModernStream {
            return None;
        }
        let terminal = self.terminal_json.as_deref()?;
        let mut input = self.startup_json.as_ref()?.as_bytes().to_vec();
        for read in &self.reads {
            input.extend_from_slice(read.child_input_json.as_ref()?.as_bytes());
        }
        Some(replay_pinned_candidate(
            &input,
            terminal,
            directory_pin,
            trust_pin,
        ))
    }
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Interface {
    CommonAdapter,
    ModernStream,
    FrozenR21,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ReplyRead {
    request_sha256: String,
    envelope_json: String,
    consumed_json: Option<String>,
    child_input_json: Option<String>,
}

#[derive(Deserialize)]
struct Terminal {
    #[serde(rename = "type")]
    frame_type: String,
    scope: String,
    case_id: String,
    grant: Grant,
    source: Source,
    attempts: Vec<String>,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
enum IssueKind {
    MissingProcess,
    StartupMismatch,
    InquiryInventoryMismatch,
    WrongRequestBinding,
    InvalidEndpointReply,
    DispositionMismatch,
    ConsumedInputMismatch,
    ChildInputMismatch,
    TerminalMismatch,
    ForeignProcess,
    FrozenIdentityMismatch,
    FrozenPhaseMismatch,
    FrozenInputMismatch,
    FrozenOutputMismatch,
    FrozenDispatchMismatch,
}

#[derive(Serialize)]
struct Issue<'a> {
    run: &'a str,
    kind: IssueKind,
}

#[derive(Default, Serialize)]
pub(crate) struct Audit<'a> {
    accepted_processes: usize,
    checked_policy_replies: usize,
    checked_modern_processes: usize,
    #[serde(skip_serializing_if = "is_zero")]
    checked_frozen_processes: usize,
    issues: Vec<Issue<'a>>,
    #[serde(skip)]
    pub(super) registry_observations: Vec<RegistryObservation<'a>>,
}

pub(super) struct RegistryObservation<'a> {
    pub(super) assignment: &'a Assignment,
    pub(super) endpoint: String,
    pub(super) request_sha256: String,
    pub(super) outcome: &'static str,
    pub(super) claim_sha256: Option<String>,
    pub(super) current_claim: Option<bool>,
}

fn is_zero(count: &usize) -> bool {
    *count == 0
}

impl Audit<'_> {
    pub(crate) fn permits_score(&self) -> bool {
        self.issues.is_empty()
    }
}

pub(crate) struct Evidence<'a> {
    pub(crate) scope: &'a Scope,
    pub(crate) scope_pin: &'a str,
    pub(crate) broker: &'a signed_broker::Roster,
    pub(crate) broker_pin: &'a str,
    pub(crate) observations: &'a Observations,
    pub(crate) cost_binding: &'a Binding<'a>,
    pub(crate) transport_scope: &'a transport::Scope,
    pub(crate) transport_scope_pin: &'a str,
    pub(crate) transport_observations_pin: &'a str,
}

impl Evidence<'_> {
    pub(super) fn require_separate_effect_roles(
        &self,
        roster: &Roster,
        effect_roles: [&Signer; 3],
    ) -> Result<(), String> {
        let inquiry_roles = [
            &roster.custodian,
            &roster.launcher,
            &roster.meter,
            &self.transport_scope.observer,
            &self.scope.observer,
        ];
        let effect_identities = effect_roles
            .iter()
            .map(|role| {
                additional_key(&inquiry_roles, role)?;
                role.identity_key()
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.broker.require_disjoint_roles(&effect_identities)
    }
}

fn matched_outcome(normalized: &Normalized, expected: Outcome) -> bool {
    match normalized.outcome {
        "delivered" | "unrepresentable" => expected == Outcome::Delivered,
        "empty" => expected == Outcome::Empty,
        "timeout" => expected == Outcome::Timeout,
        "origin_rejected" => expected == Outcome::Refused,
        "unrecorded" => expected == Outcome::Unrecorded,
        _ => false,
    }
}

fn terminal_matches(
    raw: &str,
    assignment: &Assignment,
    outcome: &Observed,
    endpoints: &[String],
) -> bool {
    serde_json::from_str::<Terminal>(raw).is_ok_and(|terminal| {
        terminal.frame_type == "finished"
            && terminal.scope == "h1_streamed_development_inquiry_only"
            && terminal.case_id == assignment.root
            && terminal.grant == outcome.grant
            && terminal.source == outcome.source
            && terminal.attempts == endpoints
    })
}

fn check_process<'a>(
    evidence: &Evidence<'_>,
    assignment: &'a Assignment,
    process: &Process,
    attempts: &[(&Launch, &MeterContact)],
    outcome: Option<&Observed>,
    audit: &mut Audit<'a>,
) -> Result<(), IssueKind> {
    if process.startup_sha256 != assignment.directory_sha256 {
        return Err(IssueKind::StartupMismatch);
    }
    let modern = process.interface == Interface::ModernStream;
    let startup = match (process.interface, process.frozen.as_ref()) {
        (Interface::CommonAdapter, None) | (Interface::FrozenR21, Some(_))
            if process.startup_json.is_none() =>
        {
            None
        }
        (Interface::ModernStream, None)
            if matches!(assignment.arm, Arm::Candidate | Arm::ScheduleBroadcast) =>
        {
            Some(
                process
                    .startup_json
                    .as_deref()
                    .and_then(|raw| {
                        captured_pinned_case(raw, &assignment.directory_sha256, &assignment.root)
                    })
                    .ok_or(IssueKind::StartupMismatch)?,
            )
        }
        _ => return Err(IssueKind::StartupMismatch),
    };
    if attempts.len() != process.reads.len() {
        return Err(IssueKind::InquiryInventoryMismatch);
    }
    let mut stopped = false;
    let mut endpoints = Vec::with_capacity(attempts.len());
    let mut reached = Vec::new();
    let mut registry_reads = Vec::new();
    for ((launch, metered), read) in attempts.iter().zip(&process.reads) {
        if stopped {
            return Err(IssueKind::InquiryInventoryMismatch);
        }
        let request_pin = digest_hex(launch.request_json.as_bytes());
        if read.request_sha256 != request_pin {
            return Err(IssueKind::WrongRequestBinding);
        }
        let request: Request = serde_json::from_str(&launch.request_json)
            .map_err(|_| IssueKind::WrongRequestBinding)?;
        let normalized = signed_broker::normalize(
            &mut Cursor::new(read.envelope_json.as_bytes()),
            &request,
            &request_pin,
            evidence.broker,
            evidence.broker_pin,
        )
        .map_err(|_| IssueKind::InvalidEndpointReply)?;
        if !matched_outcome(&normalized, metered.event.outcome) {
            return Err(IssueKind::DispositionMismatch);
        }
        stopped = normalized.stop;
        let consumed = if stopped {
            None
        } else {
            let bytes =
                serde_json::to_string(&normalized).map_err(|_| IssueKind::ConsumedInputMismatch)?;
            Some(bytes + "\n")
        };
        if read.consumed_json != consumed {
            return Err(IssueKind::ConsumedInputMismatch);
        }
        let child_input = if modern && !stopped {
            Some(
                normalized
                    .modern_stream_input(request.sequence, &request.endpoint)
                    .ok_or(IssueKind::ChildInputMismatch)?,
            )
        } else {
            None
        };
        if read.child_input_json != child_input {
            return Err(IssueKind::ChildInputMismatch);
        }
        if request.channel == Channel::Registry {
            registry_reads.push((
                RegistryObservation {
                    assignment,
                    endpoint: request.endpoint.clone(),
                    request_sha256: request_pin,
                    outcome: normalized.outcome,
                    claim_sha256: normalized.registry_claim_sha256.clone(),
                    current_claim: None,
                },
                normalized.registry_coverage.clone(),
            ));
        }
        if process.frozen.is_some() {
            endpoints.push(request.endpoint.clone());
            reached.push(frozen::Reached {
                request,
                reply: normalized,
            });
        } else {
            endpoints.push(request.endpoint);
        }
        audit.checked_policy_replies += 1;
    }

    let authenticated_case = match &process.frozen {
        Some(transcript) => Some(transcript.verify(assignment, &reached, outcome, stopped)?),
        None => startup,
    };
    match (
        stopped,
        process.terminal_json.as_deref(),
        outcome,
        process.exit_code,
    ) {
        (true, None, None, status) if status != 0 => Ok(()),
        (false, Some(raw), Some(outcome), 0)
            if process.stderr.is_empty()
                && terminal_matches(raw, assignment, outcome, &endpoints) =>
        {
            Ok(())
        }
        _ => Err(IssueKind::TerminalMismatch),
    }?;
    for (mut observation, claim) in registry_reads {
        observation.current_claim = authenticated_case
            .as_ref()
            .zip(claim.as_ref())
            .map(|(case, claim)| registry_claim_is_current(case, claim));
        audit.registry_observations.push(observation);
    }
    Ok(())
}

pub(crate) fn audit<'a>(
    evidence: &Evidence<'a>,
    roster: &Roster,
    cost: &'a Capture,
    runs: &Runs,
) -> Result<Audit<'a>, String> {
    let scope = evidence.scope;
    let observations = evidence.observations;
    if scope.schema != "agentcottage.h1.source-scope-development.v1"
        || observations.schema != "agentcottage.h1.source-observations-development.v1"
        || scope.plan_sha256 != evidence.cost_binding.plan_sha256
        || scope.cost_roster_sha256 != evidence.cost_binding.roster_sha256
        || scope.transport_scope_sha256 != evidence.transport_scope_pin
        || scope.broker_roster_sha256 != evidence.broker_pin
        || scope.assignments_sha256 != canonical_digest(&cost.assignments)?
    {
        return Err("source scope, roster, assignment or schema mismatch".into());
    }
    let roles = [
        &roster.custodian,
        &roster.launcher,
        &roster.meter,
        &evidence.transport_scope.observer,
    ];
    let key = additional_key(&roles, &scope.observer)?;
    let capture_roles = roles
        .into_iter()
        .chain([&scope.observer])
        .map(Signer::identity_key)
        .collect::<Result<Vec<_>, _>>()?;
    evidence.broker.require_disjoint_roles(&capture_roles)?;
    let binding = Binding {
        domain: "agentcottage.h1.source-capture-signature.v1",
        plan_sha256: evidence.cost_binding.plan_sha256,
        roster_sha256: evidence.scope_pin,
        broker_cell_sha256: evidence.transport_observations_pin,
    };
    if !binding.verify(
        "process_observer",
        &key,
        &observations.processes,
        &observations.signature,
    )? {
        return Err("source observer signature failed".into());
    }
    let mut processes = BTreeMap::new();
    for process in &observations.processes {
        if processes.insert(process.run.as_str(), process).is_some() {
            return Err("duplicate source process run".into());
        }
    }
    let metered: BTreeMap<_, _> = cost
        .meter
        .iter()
        .map(|row| (row.event.id.as_str(), row))
        .collect();
    let mut by_run: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for launch in &cost.launches {
        if launch.phase == Phase::DuringEpisode && launch.kind.is_policy_contact() {
            by_run
                .entry(launch.run.as_str())
                .or_default()
                .push((launch, metered[launch.id.as_str()]));
        }
    }
    let outcomes: BTreeMap<_, _> = runs
        .cells
        .iter()
        .flat_map(|cell| {
            cell.outcomes
                .iter()
                .map(|row| ((cell.key, row.arm, row.root.as_str()), row))
        })
        .collect();
    let mut result = Audit::default();
    for assignment in &cost.assignments {
        let run = assignment.run.as_str();
        let Some(process) = processes.remove(run) else {
            result.issues.push(Issue {
                run,
                kind: IssueKind::MissingProcess,
            });
            continue;
        };
        let outcome = outcomes.get(&(assignment.key, assignment.arm, assignment.root.as_str()));
        if let Err(kind) = check_process(
            evidence,
            assignment,
            process,
            by_run.get(run).map_or(&[], Vec::as_slice),
            outcome.copied(),
            &mut result,
        ) {
            result.issues.push(Issue { run, kind });
        } else {
            result.accepted_processes += 1;
            result.checked_modern_processes +=
                usize::from(process.interface == Interface::ModernStream);
            result.checked_frozen_processes +=
                usize::from(process.interface == Interface::FrozenR21);
        }
    }
    result.issues.extend(processes.keys().map(|&run| Issue {
        run,
        kind: IssueKind::ForeignProcess,
    }));
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        crossed::{Key, Registry},
        ledger::Arm,
    };
    use serde_json::json;

    #[test]
    fn terminal_binds_assigned_case_grant_and_the_ordered_inquiry() {
        let assignment = Assignment {
            key: Key {
                mask: 0,
                erased_witness: 1,
                registry: Registry::Complete,
            },
            arm: Arm::Candidate,
            root: "public-root".into(),
            run: "public-run".into(),
            directory_sha256: "ab".repeat(32),
        };
        let decision = Observed {
            root: "public-root".into(),
            arm: Arm::Candidate,
            source: Source::Select(80),
            grant: Grant::Granted,
            started: false,
            written: None,
        };
        let endpoints = ["registry".to_owned(), "route".to_owned()];
        let mut raw = json!({
            "type": "finished",
            "scope": "h1_streamed_development_inquiry_only",
            "case_id": "public-root",
            "source": {"disposition": "select", "day": 80},
            "grant": "granted",
            "attempts": endpoints,
        });
        assert!(terminal_matches(
            &raw.to_string(),
            &assignment,
            &decision,
            &endpoints
        ));
        raw["attempts"] = json!(["route", "registry"]);
        assert!(!terminal_matches(
            &raw.to_string(),
            &assignment,
            &decision,
            &endpoints
        ));
        raw["attempts"] = json!(endpoints);
        raw["grant"] = json!("denied");
        assert!(!terminal_matches(
            &raw.to_string(),
            &assignment,
            &decision,
            &endpoints
        ));
    }
}

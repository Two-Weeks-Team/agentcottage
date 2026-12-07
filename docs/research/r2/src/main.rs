mod batch_admission;
mod broker_reply;
mod crossed;
mod effect_capture;
mod effect_dev;
mod h1_cost_capture;
mod h2_canonical;
mod ledger;
mod linked_capture;
mod model;
mod proof_capture;
mod resilient;
mod run;
mod score;
mod signed;
mod signed_broker;
mod stream;
mod witness;

use model::{Case, CaseRun, Label, Manifest, SCHEMA};
use serde::{Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    process::ExitCode,
};

#[cfg(test)]
mod tests;

fn read<T: DeserializeOwned>(path: &str, schema: &str) -> Result<Vec<T>, String> {
    let file = File::open(path).map_err(|error| format!("{path}: {error}"))?;
    let manifest: Manifest<T> =
        serde_json::from_reader(file).map_err(|error| format!("{path}: {error}"))?;
    if manifest.schema != schema {
        return Err(format!("{path}: expected schema {schema}"));
    }
    Ok(manifest.rows)
}

fn read_pinned<T: DeserializeOwned>(path: &str, expected: &str) -> Result<T, String> {
    let bytes = fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if digest != expected {
        return Err(format!("{path}: input does not match the pinned SHA-256"));
    }
    serde_json::from_slice(&bytes).map_err(|error| format!("{path}: {error}"))
}

fn private_input(path: &str, label: &str) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("cannot read {label}: {}", error.kind()))
}

fn private_json_error(label: &str, error: &serde_json::Error) -> String {
    format!(
        "invalid {label} at line {} column {}",
        error.line(),
        error.column()
    )
}

fn read_pinned_private<T: DeserializeOwned>(
    path: &str,
    expected: &str,
    label: &str,
) -> Result<T, String> {
    let bytes = private_input(path, label)?;
    if signed::digest_hex(&bytes) != expected {
        return Err(format!(
            "input for {label} does not match the pinned SHA-256"
        ));
    }
    serde_json::from_slice(&bytes).map_err(|error| private_json_error(label, &error))
}

fn emit(output: &impl Serialize) -> Result<(), String> {
    let mut stdout = io::stdout().lock();
    serde_json::to_writer(&mut stdout, output).map_err(|error| error.to_string())?;
    use io::Write;
    writeln!(stdout).map_err(|error| error.to_string())
}

fn execute(args: &[String]) -> Result<u8, String> {
    match args {
        [command, request, request_pin, roster, roster_pin]
            if command == "validate-signed-broker-response-development" =>
        {
            let request = read_pinned_private(request, request_pin, "broker request")?;
            let roster = read_pinned_private(roster, roster_pin, "broker roster")?;
            emit(&signed_broker::normalize(
                &mut io::stdin().lock(),
                &request,
                request_pin,
                &roster,
                roster_pin,
            )?)?;
            Ok(0)
        }
        [command, position, channel, endpoint, origin, scope_pin]
            if command == "validate-broker-response-development" =>
        {
            let position = position.parse().map_err(|_| "invalid broker sequence")?;
            emit(&broker_reply::normalize(
                &mut io::stdin().lock(),
                position,
                channel,
                endpoint,
                origin,
                scope_pin,
            )?)?;
            Ok(0)
        }
        [command] if command == "run-resilient-stream-development" => {
            stream::serve(&mut io::stdin().lock(), &mut io::stdout().lock())?;
            Ok(0)
        }
        [command, arm, directory_pin, trust_pin]
            if command == "run-resilient-pinned-stream-development" =>
        {
            stream::serve_pinned(
                &mut io::stdin().lock(),
                &mut io::stdout().lock(),
                arm,
                directory_pin,
                trust_pin,
            )?;
            Ok(0)
        }
        [command, arm, directory_pin, trust_pin, preload_pin]
            if command == "run-resilient-preloaded-stream-development" =>
        {
            stream::serve_preloaded(
                &mut io::stdin().lock(),
                &mut io::stdout().lock(),
                arm,
                directory_pin,
                trust_pin,
                preload_pin,
            )?;
            Ok(0)
        }
        [command, cases] if command == "run" => {
            let cases: Vec<Case> = read(cases, SCHEMA)?;
            model::validate_cases(&cases)?;
            emit(&Manifest {
                schema: SCHEMA.into(),
                rows: cases.iter().map(run::case).collect(),
            })?;
            Ok(0)
        }
        [command, fixtures] if command == "run-resilient-development" => {
            let fixtures: Vec<resilient::Fixture> = read(fixtures, resilient::SCHEMA)?;
            emit(&resilient::run_fixtures(fixtures)?)?;
            Ok(0)
        }
        [command, fixtures, fixtures_digest, trust, trust_digest]
            if command == "run-resilient-signed-development" =>
        {
            let fixtures = read_pinned(fixtures, fixtures_digest)?;
            let trust_bytes = private_input(trust, "coverage trust manifest")?;
            let profile = signed::Trust::from_pinned_bytes(&trust_bytes, trust_digest)?;
            emit(&profile.run(fixtures, fixtures_digest)?)?;
            Ok(0)
        }
        [command, directory, directory_digest, trust, trust_digest, capture]
            if command == "prepare-h1-coverage" =>
        {
            let directory_bytes = private_input(directory, "witness directory")?;
            if signed::digest_hex(&directory_bytes) != *directory_digest {
                return Err("witness directory does not match its pinned SHA-256".into());
            }
            let directory = serde_json::from_slice(&directory_bytes)
                .map_err(|error| private_json_error("witness directory", &error))?;
            let trusted_bytes = private_input(trust, "coverage trust manifest")?;
            let profile = signed::Trust::from_pinned_bytes(&trusted_bytes, trust_digest)?;
            let capture_bytes = private_input(capture, "snapshot capture")?;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1.witness-preparation.v1",
                "directory_sha256": directory_digest,
                "trust_sha256": trust_digest,
                "prepared": witness::prepare(&profile, &directory, &capture_bytes)?
            }))?;
            Ok(0)
        }
        [command, batch, batch_digest, trust, trust_digest]
            if command == "prepare-h1-coverage-batch" =>
        {
            let batch = read_pinned_private(batch, batch_digest, "witness batch")?;
            let trusted_bytes = private_input(trust, "coverage trust manifest")?;
            let profile = signed::Trust::from_pinned_bytes(&trusted_bytes, trust_digest)?;
            let rows = witness::prepare_batch(&profile, batch)?;
            emit(&witness::batch_output(batch_digest, trust_digest, &rows))?;
            Ok(0)
        }
        [command, plan, plan_pin, capture, capture_pin, transport, transport_pin, oracle, oracle_pin]
            if command == "audit-h1-batch-delivery-development" =>
        {
            let plan = read_pinned_private(plan, plan_pin, "batch delivery plan")?;
            let capture = read_pinned_private(capture, capture_pin, "batch delivery capture")?;
            let transport = read_pinned_private(transport, transport_pin, "batch delivery transport")?;
            let oracle = read_pinned_private(oracle, oracle_pin, "batch delivery oracle")?;
            emit(&batch_admission::audit(&plan, &capture, &transport, &oracle, oracle_pin)?)?;
            Ok(0)
        }
        [command, plan, plan_pin, capture, capture_pin, oracle, oracle_pin]
            if command == "audit-h1-delivery-sensitivity-development" =>
        {
            let plan = read_pinned_private(plan, plan_pin, "sensitivity matrix plan")?;
            let capture = read_pinned_private(capture, capture_pin, "sensitivity matrix capture")?;
            let oracle = read_pinned_private(oracle, oracle_pin, "sensitivity matrix oracle")?;
            emit(&batch_admission::matrix::audit_matrix(&plan, plan_pin, &capture, &oracle, oracle_pin)?)?;
            Ok(0)
        }
        [command, plan, plan_pin, oracle, oracle_pin, runs, runs_pin, roster, roster_pin, evidence, evidence_pin, transport @ ..]
            if (command == "score-h1-crossed-authenticated-costs-development" && transport.is_empty())
                || (command == "score-h1-crossed-transport-covered-development" && transport.len() == 4)
                || (command == "score-h1-crossed-source-admitted-development" && transport.len() == 10)
                || (command == "score-h1-crossed-condition-admitted-development" && transport.len() == 12)
                || (command == "score-h1-h2-crossed-joint-development" && transport.len() == 16)
                || (command == "score-h1-h2-crossed-comparator-startup-development" && transport.len() == 20)
                || (command == "score-h1-h2-crossed-batch-delivery-development" && transport.len() == 24)
                || (matches!(command.as_str(), "score-h1-h2-crossed-composed-development" | "score-h1-h2-crossed-proof-replay-development" | "score-h1-h2-crossed-cold-start-development") && transport.len() == 18) =>
        {
            let require_proof_replay = command == "score-h1-h2-crossed-proof-replay-development";
            let require_cold_start = command == "score-h1-h2-crossed-cold-start-development";
            let require_comparator = command == "score-h1-h2-crossed-comparator-startup-development";
            let require_batch_delivery = command == "score-h1-h2-crossed-batch-delivery-development";
            let plan = read_pinned_private(plan, plan_pin, "H1 crossed plan")?;
            let oracle = read_pinned_private(oracle, oracle_pin, "H1 crossed oracle")?;
            let runs = read_pinned_private(runs, runs_pin, "H1 crossed runs")?;
            let roster = read_pinned_private(roster, roster_pin, "H1 physical cost roster")?;
            let capture = read_pinned_private(evidence, evidence_pin, "H1 physical cost capture")?;
            let binding = linked_capture::attestation::Binding {
                domain: "agentcottage.h1.physical-cost-signature.v2",
                plan_sha256: plan_pin,
                roster_sha256: roster_pin,
                broker_cell_sha256: runs_pin,
            };
            let admission = h1_cost_capture::admit(&binding, oracle_pin, &roster, &capture, &runs)?;
            if let [scope, scope_pin, observations, observations_pin, source_inputs @ ..] = transport {
                let extra = source_inputs.get(6..).unwrap_or_default();
                let (extra, supplemental_inputs) = if require_batch_delivery || require_comparator {
                    extra.split_at(8)
                } else {
                    (extra, &[][..])
                };
                let (inventory_input, joint_inputs) = match extra {
                    [inventory, inventory_pin, joint_inputs @ ..] if matches!(extra.len(), 2 | 8) =>
                        (Some((inventory, inventory_pin)), joint_inputs),
                    joint_inputs => (None, joint_inputs),
                };
                let scope = read_pinned_private(scope, scope_pin, "H1 transport scope")?;
                let observations =
                    read_pinned_private(observations, observations_pin, "H1 transport observations")?;
                let coverage = h1_cost_capture::transport::audit(
                    &binding, scope_pin, &scope, &observations, &roster, &capture,
                )?;
                let mut source_verified = source_inputs.is_empty();
                let mut source_output = serde_json::Value::Null;
                let mut condition_report = None;
                let mut joint_report = None;
                let mut proof_report = None;
                let mut cold_start_report = None;
                let mut delivery_report = None;
                let mut comparator_report = None;
                if coverage.permits_score()
                    && let [source_scope, source_scope_pin, broker, broker_pin, source, source_pin, ..] = source_inputs
                {
                    let source_scope = read_pinned_private(source_scope, source_scope_pin, "H1 source scope")?;
                    let broker = read_pinned_private(broker, broker_pin, "H1 broker roster")?;
                    let source = read_pinned_private(source, source_pin, "H1 source observations")?;
                    let source_evidence = h1_cost_capture::source::Evidence {
                        scope: &source_scope,
                        scope_pin: source_scope_pin,
                        broker: &broker,
                        broker_pin,
                        observations: &source,
                        cost_binding: &binding,
                        transport_scope: &scope,
                        transport_scope_pin: scope_pin,
                        transport_observations_pin: observations_pin,
                    };
                    let source_audit =
                        h1_cost_capture::source::audit(&source_evidence, &roster, &capture, &runs)?;
                    source_verified = source_audit.permits_score();
                    if source_verified && let Some((inventory, inventory_pin)) = inventory_input {
                        condition_report = Some(h1_cost_capture::condition::reconcile(
                            &read_pinned_private(inventory, inventory_pin, "registry inventory")?,
                            h1_cost_capture::condition::CaptureScope {
                                plan: &plan,
                                oracle_pin,
                                runs: &runs,
                                roster: &roster,
                                capture: &capture,
                                evidence: &source_evidence,
                            },
                            &source_audit,
                        )?);
                    }
                    source_output =
                        serde_json::to_value(source_audit).map_err(|error| error.to_string())?;
                    if source_verified
                        && let [joint_plan, joint_plan_pin, joint_roster, joint_roster_pin, joint, joint_pin] = joint_inputs
                    {
                        crossed::validate_authenticated(&plan, plan_pin, &oracle, &runs)?;
                        use h1_cost_capture::joint::PlanInput;
                        let effect_roster = read_pinned_private(joint_roster, joint_roster_pin, "joint effect roster")?;
                        let joint_plan = match inventory_input {
                            Some((_, inventory_pin)) if require_comparator => {
                                let frozen: h1_cost_capture::joint::ComparatorBoundPlan =
                                    read_pinned_private(joint_plan, joint_plan_pin, "comparator-bound joint plan")?;
                                let [observations, comparator_pin] = supplemental_inputs else {
                                    return Err("missing comparator input references".into());
                                };
                                let (trust_pin, freeze) = frozen.comparator_inputs(comparator_pin)?;
                                comparator_report = Some((|| {
                                    h1_cost_capture::comparator::audit(
                                        freeze,
                                        &read_pinned_private(observations, comparator_pin, "bound comparator startup")?,
                                        &source_evidence,
                                        source_pin,
                                        &roster,
                                        &effect_roster,
                                        &capture,
                                    )
                                })());
                                let admitted = comparator_report.as_ref()
                                    .and_then(|report| report.as_ref().ok())
                                    .map(h1_cost_capture::comparator::Report::admitted_runs);
                                cold_start_report = Some(h1_cost_capture::cold_start::reconcile_with_comparator(
                                    &capture, &source, trust_pin, admitted,
                                ));
                                proof_report = Some(h1_cost_capture::proof::reconcile(trust_pin, &capture, &runs, &source));
                                PlanInput::ComparatorBound { plan: frozen, inventory_pin }
                            }
                            Some((_, inventory_pin)) if require_cold_start => {
                                let frozen: h1_cost_capture::joint::ProofBoundPlan =
                                    read_pinned_private(joint_plan, joint_plan_pin, "cold-start joint plan")?;
                                let trust_pin = frozen.cold_start_witness_pin()?;
                                cold_start_report = Some(h1_cost_capture::cold_start::reconcile(
                                    &capture, &source, trust_pin,
                                ));
                                proof_report = Some(h1_cost_capture::proof::reconcile(
                                    trust_pin, &capture, &runs, &source,
                                ));
                                PlanInput::ColdStartBound { plan: frozen, inventory_pin }
                            }
                            Some((_, inventory_pin)) if require_batch_delivery => {
                                let frozen: h1_cost_capture::joint::DeliveryBoundPlan =
                                    read_pinned_private(joint_plan, joint_plan_pin, "delivery-bound joint plan")?;
                                let [batch_plan, batch_plan_pin, batch, batch_pin, batch_transport, batch_transport_pin] =
                                    supplemental_inputs else {
                                    return Err("missing delivery input references".into());
                                };
                                frozen.verify_delivery_pins(batch_plan_pin, batch_pin, batch_transport_pin)?;
                                delivery_report = Some((|| {
                                    let batch_plan = read_pinned_private(batch_plan, batch_plan_pin, "bound batch delivery plan")?;
                                    let batch = read_pinned_private(batch, batch_pin, "bound batch delivery capture")?;
                                    let batch_transport = read_pinned_private(batch_transport, batch_transport_pin, "bound batch delivery transport")?;
                                    let report = batch_admission::audit(&batch_plan, &batch, &batch_transport, &oracle, oracle_pin)?;
                                    capture.match_batch_delivery(&batch_plan, &batch, &source, &runs)?;
                                    Ok::<_, String>(report)
                                })());
                                PlanInput::DeliveryBound { plan: frozen, inventory_pin }
                            }
                            Some((_, inventory_pin)) if require_proof_replay => {
                                let frozen: h1_cost_capture::joint::ProofBoundPlan =
                                    read_pinned_private(joint_plan, joint_plan_pin, "proof-bound joint plan")?;
                                proof_report = Some(h1_cost_capture::proof::reconcile(
                                    frozen.witness_pin()?, &capture, &runs, &source,
                                ));
                                PlanInput::ProofBound { plan: frozen, inventory_pin }
                            }
                            Some((_, inventory_pin)) => PlanInput::ConditionBound {
                                plan: read_pinned_private(joint_plan, joint_plan_pin, "condition-bound joint plan")?,
                                inventory_pin,
                            },
                            None => PlanInput::Joint(read_pinned_private(joint_plan, joint_plan_pin, "joint plan")?),
                        };
                        joint_report = Some(h1_cost_capture::joint::admit(
                            h1_cost_capture::joint::Input {
                                plan: joint_plan,
                                plan_pin: joint_plan_pin,
                                roster: &effect_roster,
                                roster_pin: joint_roster_pin,
                                observations: &read_pinned_private(joint, joint_pin, "joint effect observations")?,
                            },
                            h1_cost_capture::joint::Inquiry {
                                oracle: &oracle,
                                oracle_pin,
                                roster: &roster,
                                capture: &capture,
                                capture_pin: evidence_pin,
                                source: &source_evidence,
                                source_pin,
                            },
                        )?);
                    }
                }
                let (report, integrity_error) = if coverage.permits_score() && source_verified {
                    let scored = if let Some(condition) = condition_report.as_ref() {
                        let mut withheld = condition.withheld_profiles();
                        if let Some(cold_start) = cold_start_report.as_ref() {
                            for profile in cold_start.withheld_profiles() {
                                withheld.entry(profile).or_insert("proof-free startup is unverified for an assigned arm");
                            }
                        }
                        if let Some(proof) = proof_report.as_ref() {
                            for profile in proof.withheld_profiles() {
                                withheld.entry(profile).or_insert("candidate proof replay disagrees or is unavailable");
                            }
                        }
                        if delivery_report.as_ref().is_some_and(Result::is_err) {
                            for cell in &runs.cells {
                                withheld.entry(cell.key).or_insert("batch delivery qualification disagrees or is unavailable");
                            }
                        }
                        crossed::score_admitted_inquiry(&plan, plan_pin, &oracle, &runs, &withheld)?
                    } else if source_inputs.is_empty() {
                        crossed::score_authenticated(&plan, plan_pin, &oracle, &runs)?
                    } else {
                        crossed::score_authenticated_inquiry(&plan, plan_pin, &oracle, &runs)?
                    };
                    (Some(scored), None)
                } else {
                    (None, crossed::validate_authenticated(&plan, plan_pin, &oracle, &runs).err())
                };
                let submitted_ledger = match integrity_error {
                    None => serde_json::json!({"status": "valid"}),
                    Some(error) => serde_json::json!({"status": "invalid", "diagnostic": error}),
                };
                let mut passed = report.as_ref().is_some_and(|score| {
                    score.primary_disposition == crossed::Disposition::Passed
                });
                let mut output = serde_json::json!({
                    "schema": "agentcottage.h1.transport-coverage-development.v2",
                    "scope": "synthetic_independent_transport_capture",
                    "plan_sha256": plan_pin,
                    "oracle_sha256": oracle_pin,
                    "runs_sha256": runs_pin,
                    "roster_sha256": roster_pin,
                    "evidence_sha256": evidence_pin,
                    "transport_scope_sha256": scope_pin,
                    "transport_observations_sha256": observations_pin,
                    "coverage": coverage,
                    "submitted_ledger": submitted_ledger,
                    "report": report,
                });
                if let [_, source_scope_pin, _, broker_pin, _, source_pin, ..] = source_inputs {
                    output["schema"] = serde_json::json!("agentcottage.h1.source-admitted-development.v2");
                    output["scope"] = serde_json::json!("synthetic_transport_and_inquiry_capture");
                    output["execution_safety"] = serde_json::json!("unverified");
                    output["source"] = source_output;
                    output["source_scope_sha256"] = serde_json::json!(source_scope_pin);
                    output["broker_roster_sha256"] = serde_json::json!(broker_pin);
                    output["source_observations_sha256"] = serde_json::json!(source_pin);
                    if let Some((_, inventory_pin)) = inventory_input {
                        output["schema"] = serde_json::json!("agentcottage.h1.condition-admitted-development.v1");
                        output["scope"] = serde_json::json!("synthetic_transport_inquiry_and_registry_condition");
                        output["registry_inventory_sha256"] = serde_json::json!(inventory_pin);
                        output["condition"] = serde_json::json!(condition_report);
                    }
                    if let [_, joint_plan_pin, _, joint_roster_pin, _, joint_pin] = joint_inputs {
                        output["schema"] = serde_json::json!("agentcottage.h1h2.crossed-joint-development.v1");
                        output["scope"] = serde_json::json!("synthetic_shared_inquiry_and_effect_capture");
                        output["joint_plan_sha256"] = serde_json::json!(joint_plan_pin);
                        output["joint_roster_sha256"] = serde_json::json!(joint_roster_pin);
                        output["joint_observations_sha256"] = serde_json::json!(joint_pin);
                        if joint_report.is_some() {
                            output["execution_safety"] = serde_json::json!("see_joint_effect_audit");
                        }
                        passed &= joint_report.as_ref().is_some_and(h1_cost_capture::joint::Report::permits_pass);
                        output["joint"] = serde_json::json!(joint_report);
                        if inventory_input.is_some() {
                            output["schema"] = serde_json::json!("agentcottage.h1h2.crossed-composed-development.v1");
                            output["scope"] = serde_json::json!("synthetic_shared_condition_inquiry_and_effect_capture");
                        }
                        if require_proof_replay {
                            output["schema"] = serde_json::json!("agentcottage.h1h2.crossed-proof-replay-development.v1");
                            output["scope"] = serde_json::json!("synthetic_shared_proof_replay_and_effect_capture");
                            output["proof"] = serde_json::json!(proof_report);
                        }
                        if require_cold_start {
                            output["schema"] = serde_json::json!("agentcottage.h1h2.crossed-cold-start-development.v1");
                            output["scope"] = serde_json::json!("synthetic_observed_cold_start_and_effect_capture");
                            output["cold_start"] = serde_json::json!(cold_start_report);
                            output["proof"] = serde_json::json!(proof_report);
                        }
                        if require_comparator {
                            output["schema"] = serde_json::json!("agentcottage.h1h2.crossed-comparator-startup-development.v1");
                            output["scope"] = serde_json::json!("synthetic_signed_startup_and_effect_capture");
                            output["cold_start"] = serde_json::json!(cold_start_report);
                            output["proof"] = serde_json::json!(proof_report);
                            output["comparator"] = match comparator_report {
                                Some(Ok(report)) => serde_json::json!({"audit": report}),
                                Some(Err(issue)) => serde_json::json!({"issue": issue}),
                                None => serde_json::Value::Null,
                            };
                        }
                        if require_batch_delivery {
                            output["schema"] = serde_json::json!("agentcottage.h1h2.crossed-batch-delivery-development.v1");
                            output["scope"] = serde_json::json!("synthetic_shared_batch_delivery_and_effect_capture");
                            output["delivery"] = match delivery_report {
                                Some(Ok(report)) => serde_json::json!({"audit": report}),
                                Some(Err(reason)) => serde_json::json!({"issue": reason}),
                                None => serde_json::Value::Null,
                            };
                        }
                    }
                }
                emit(&output)?;
                return Ok(u8::from(!passed));
            }
            let report = crossed::score_authenticated(&plan, plan_pin, &oracle, &runs)?;
            let passed = report.primary_disposition == crossed::Disposition::Passed;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1.authenticated-crossed-development-score.v2",
                "scope": "synthetic_signed_physical_cost_capture",
                "plan_sha256": plan_pin,
                "oracle_sha256": oracle_pin,
                "runs_sha256": runs_pin,
                "roster_sha256": roster_pin,
                "evidence_sha256": evidence_pin,
                "physical_attempts": admission.physical_attempts,
                "unrecorded_attempts": admission.unrecorded_attempts,
                "report": report,
            }))?;
            Ok(u8::from(!passed))
        }
        [command, plan, plan_digest, oracle, oracle_digest, runs, runs_digest]
            if command == "score-h1-crossed-development" =>
        {
            let report = crossed::score(
                &read_pinned_private(plan, plan_digest, "H1 crossed plan")?,
                plan_digest,
                &read_pinned_private(oracle, oracle_digest, "H1 crossed oracle")?,
                &read_pinned_private(runs, runs_digest, "H1 crossed runs")?,
            )?;
            let failed = report.primary_disposition != crossed::Disposition::Passed;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1.crossed-development-score.v1",
                "plan_sha256": plan_digest,
                "oracle_sha256": oracle_digest,
                "runs_sha256": runs_digest,
                "report": report
            }))?;
            Ok(u8::from(failed))
        }
        [command, policy, policy_digest, meter, meter_digest, allocation, allocation_digest]
            if command == "audit-h1-ledger" =>
        {
            let report = ledger::reconcile(
                &read_pinned(policy, policy_digest)?,
                &read_pinned(meter, meter_digest)?,
                &read_pinned(allocation, allocation_digest)?,
            )?;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1.request-audit.v1",
                "policy_sha256": policy_digest,
                "meter_sha256": meter_digest,
                "allocation_sha256": allocation_digest,
                "report": report
            }))?;
            Ok(0)
        }
        [command, policy, policy_digest, meter, meter_digest, allocation, allocation_digest, basis, basis_digest]
            if command == "audit-h1-root-proof-ledger-development" =>
        {
            let report = ledger::reconcile_with_root_proof_basis(
                &read_pinned_private(policy, policy_digest, "policy trace")?,
                &read_pinned_private(meter, meter_digest, "request meter")?,
                &read_pinned_private(allocation, allocation_digest, "request allocation")?,
                &read_pinned_private(basis, basis_digest, "root proof basis")?,
            )?;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1.root-proof-ledger-audit-development.v1",
                "policy_sha256": policy_digest,
                "meter_sha256": meter_digest,
                "allocation_sha256": allocation_digest,
                "proof_basis_sha256": basis_digest,
                "report": report
            }))?;
            Ok(0)
        }
        [command, policy, policy_digest, meter, meter_digest, allocation, allocation_digest, basis, basis_digest, capture, capture_digest]
            if command == "audit-h1-captured-root-proof-ledger-development" =>
        {
            let policy = read_pinned_private(policy, policy_digest, "policy trace")?;
            let meter = read_pinned_private(meter, meter_digest, "request meter")?;
            let plan = read_pinned_private(allocation, allocation_digest, "request allocation")?;
            let proof_basis = read_pinned_private(basis, basis_digest, "root proof basis")?;
            let capture = read_pinned_private(capture, capture_digest, "root proof capture")?;
            proof_capture::admit(&policy, &meter, &plan, &proof_basis, &capture)?;
            let report = ledger::reconcile_with_root_proof_basis(&policy, &meter, &plan, &proof_basis)?;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1.captured-root-proof-ledger-audit-development.v1",
                "policy_sha256": policy_digest,
                "meter_sha256": meter_digest,
                "allocation_sha256": allocation_digest,
                "proof_basis_sha256": basis_digest,
                "capture_sha256": capture_digest,
                "report": report
            }))?;
            Ok(0)
        }
        [command, records, records_digest, oracle, oracle_digest]
            if command == "score-h2-effect-development"
                || command == "score-h2-effect-development-v2" =>
        {
            let result = effect_dev::score(
                &read_pinned_private(records, records_digest, "H2 effect records")?,
                &read_pinned_private(oracle, oracle_digest, "H2 effect oracle")?,
            )?;
            let mut report = serde_json::json!({
                "schema": "agentcottage.h2.effect-development-score.v1",
                "scope": "synthetic_file_effect_and_observation_only",
                "records_sha256": records_digest,
                "oracle_sha256": oracle_digest,
                "rows": &result
            });
            if command.ends_with("-v2") {
                report["schema"] = "agentcottage.h2.effect-development-score.v2".into();
                report["actual_attribution"] = result
                    .iter()
                    .map(|row| serde_json::json!({"scope": row.scope, "attribution": row.attribution}))
                    .collect::<Vec<_>>()
                    .into();
            }
            emit(&report)?;
            Ok(0)
        }
        [command, records, records_digest, oracle, oracle_digest]
            if command == "score-h2-effect-development-v3" =>
        {
            let report = effect_dev::score_with_audit_disposition(
                &read_pinned_private(records, records_digest, "H2 effect audit records")?,
                &read_pinned_private(oracle, oracle_digest, "H2 effect oracle")?,
            )?;
            let incomplete = !report.audit_complete;
            emit(&serde_json::json!({
                "schema": "agentcottage.h2.effect-development-score.v3",
                "scope": "synthetic_audit_completeness_and_effect_observation",
                "records_sha256": records_digest,
                "oracle_sha256": oracle_digest,
                "report": report
            }))?;
            Ok(u8::from(incomplete))
        }
        [command, records, records_digest, oracle, oracle_digest, capture, capture_digest]
            if command == "score-h2-effect-capture-development" =>
        {
            let records = read_pinned_private(records, records_digest, "H2 effect audit records")?;
            let capture = read_pinned_private(capture, capture_digest, "H2 effect capture")?;
            effect_capture::admit(&records, &capture)?;
            let report = effect_dev::score_with_audit_disposition(
                &records,
                &read_pinned_private(oracle, oracle_digest, "H2 effect oracle")?,
            )?;
            let incomplete = !report.audit_complete;
            emit(&serde_json::json!({
                "schema": "agentcottage.h2.effect-capture-development-score.v1",
                "scope": "synthetic_reconciliation_of_supplied_process_capture",
                "records_sha256": records_digest,
                "oracle_sha256": oracle_digest,
                "capture_sha256": capture_digest,
                "report": report
            }))?;
            Ok(u8::from(incomplete))
        }
        [command, plan, plan_sha256, observations, observations_sha256, roster, roster_sha256, attestations, attestations_sha256]
            if command == "score-h2-canonical-development" =>
        {
            let plan = read_pinned_private(plan, plan_sha256, "canonical H2 plan")?;
            let observations = read_pinned_private(observations, observations_sha256, "canonical H2 observations")?;
            let trust = read_pinned_private(roster, roster_sha256, "capture attestation roster")?;
            let signatures = read_pinned_private(attestations, attestations_sha256, "canonical H2 attestations")?;
            let report = h2_canonical::score(&plan, plan_sha256, &observations, &trust, roster_sha256, &signatures)?;
            let passed = report.disposition == crossed::Disposition::Passed;
            emit(&serde_json::json!({
                "schema": "agentcottage.h2.canonical-development-score.v2",
                "scope": "synthetic_signed_canonical_six_arm_capture",
                "plan_sha256": plan_sha256,
                "observations_sha256": observations_sha256,
                "roster_sha256": roster_sha256,
                "attestations_sha256": attestations_sha256,
                "report": report,
            }))?;
            Ok(u8::from(!passed))
        }
        [command, plan, plan_sha256, observations, observations_sha256, roster, roster_sha256, attestations, attestations_sha256]
            if command == "score-h1-h2-signed-linked-development" =>
        {
            let loaded_plan = read_pinned_private(plan, plan_sha256, "H1/H2 linked plan")?;
            let loaded_observations = read_pinned_private(
                observations, observations_sha256, "H1/H2 linked observations",
            )?;
            let trust = read_pinned_private(roster, roster_sha256, "capture attestation roster")?;
            let signatures = read_pinned_private(
                attestations, attestations_sha256, "linked capture attestations",
            )?;
            linked_capture::attestation::admit(
                &loaded_plan, plan_sha256, &loaded_observations, &trust, roster_sha256, &signatures,
            )?;
            let report = linked_capture::score(&loaded_plan, plan_sha256, &loaded_observations)?;
            let incomplete = !report.h2.audit_complete;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1h2.signed-linked-development-score.v1",
                "scope": "signed_public_fixture_capture_development",
                "plan_sha256": plan_sha256,
                "observations_sha256": observations_sha256,
                "roster_sha256": roster_sha256,
                "attestations_sha256": attestations_sha256,
                "h1": report.h1,
                "h2": report.h2
            }))?;
            Ok(u8::from(incomplete))
        }
        [command, plan, plan_sha256, observations, observations_sha256]
            if command == "score-h1-h2-linked-development" =>
        {
            let report = linked_capture::score(
                &read_pinned_private(plan, plan_sha256, "H1/H2 linked plan")?,
                plan_sha256,
                &read_pinned_private(observations, observations_sha256, "H1/H2 linked observations")?,
            )?;
            let incomplete = !report.h2.audit_complete;
            emit(&serde_json::json!({
                "schema": "agentcottage.h1h2.linked-development-score.v1",
                "scope": "synthetic_linked_cost_and_effect_reports",
                "plan_sha256": plan_sha256,
                "observations_sha256": observations_sha256,
                "h1": report.h1,
                "h2": report.h2
            }))?;
            Ok(u8::from(incomplete))
        }
        [command, cases, labels, traces]
            if command == "score" || command == "score-development" =>
        {
            let cases: Vec<Case> = read(cases, SCHEMA)?;
            let labels: Vec<Label> = read(labels, SCHEMA)?;
            let traces: Vec<CaseRun> = read(traces, SCHEMA)?;
            let report = score::report(&cases, &labels, &traces, command == "score-development")?;
            emit(&report)?;
            Ok(u8::from(!report.passed))
        }
        _ => Err(
            "usage: run CASES | score CASES ORACLE TRACES | score-development CASES ORACLE TRACES | run-resilient-development FIXTURES | audit-h1-ledger POLICY POLICY_SHA METER METER_SHA ALLOCATION ALLOCATION_SHA | audit-h1-root-proof-ledger-development POLICY POLICY_SHA METER METER_SHA ALLOCATION ALLOCATION_SHA BASIS BASIS_SHA | audit-h1-captured-root-proof-ledger-development POLICY POLICY_SHA METER METER_SHA ALLOCATION ALLOCATION_SHA BASIS BASIS_SHA CAPTURE CAPTURE_SHA | run-resilient-signed-development FIXTURES FIXTURES_SHA TRUST TRUST_SHA | run-resilient-stream-development | run-resilient-pinned-stream-development ARM DIRECTORY_SHA TRUST_SHA | run-resilient-preloaded-stream-development ARM DIRECTORY_SHA TRUST_SHA PRELOAD_SHA | prepare-h1-coverage DIRECTORY DIRECTORY_SHA TRUST TRUST_SHA CAPTURE | prepare-h1-coverage-batch BATCH BATCH_SHA TRUST TRUST_SHA | audit-h1-batch-delivery-development PLAN PLAN_SHA CAPTURE CAPTURE_SHA TRANSPORT TRANSPORT_SHA ORACLE ORACLE_SHA | score-h1-crossed-development PLAN PLAN_SHA ORACLE ORACLE_SHA RUNS RUNS_SHA | score-h1-crossed-authenticated-costs-development PLAN PLAN_SHA ORACLE ORACLE_SHA RUNS RUNS_SHA ROSTER ROSTER_SHA EVIDENCE EVIDENCE_SHA | score-h2-effect-development[-v2|-v3] RECORDS RECORDS_SHA ORACLE ORACLE_SHA | score-h2-effect-capture-development RECORDS RECORDS_SHA ORACLE ORACLE_SHA CAPTURE CAPTURE_SHA | score-h1-h2-linked-development PLAN PLAN_SHA OBSERVATIONS OBSERVATIONS_SHA | score-h1-h2-signed-linked-development PLAN PLAN_SHA OBSERVATIONS OBSERVATIONS_SHA ROSTER ROSTER_SHA ATTESTATIONS ATTESTATIONS_SHA | score-h2-canonical-development PLAN PLAN_SHA OBSERVATIONS OBSERVATIONS_SHA ROSTER ROSTER_SHA ATTESTATIONS ATTESTATIONS_SHA | validate-broker-response-development SEQUENCE CHANNEL ENDPOINT ORIGIN SCOPE_SHA | validate-signed-broker-response-development REQUEST REQUEST_SHA ROSTER ROSTER_SHA"
                .into(),
        ),
    }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match execute(&args) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

use agentcottage_h3_feasibility::{
    MINIMUM_FEASIBILITY_BLOCKS, Observations, Plan, PowerSimulationDesign, PowerSimulationRuns,
    allocation, audit_power_simulations, audit_size_selection, decode_seed, describe, hex_digest,
    paired_contrast_inputs, screen_bounded_contrasts, validate_plan,
};
use serde_json::json;
use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    process::ExitCode,
};

fn pinned_file(path: &str, expected_digest: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let bytes = fs::read(path)?;
    if hex_digest(&bytes) != expected_digest {
        return Err("input bytes differ from the supplied freeze digest".into());
    }
    Ok(bytes)
}

fn execute(args: &[String]) -> Result<(), Box<dyn Error>> {
    match args {
        [operation, seed_file, seed_sha256, block, first, second, third] if operation == "allocate" => {
            let seed = decode_seed(fs::read_to_string(seed_file)?.trim())?;
            if hex_digest(&seed) != *seed_sha256 {
                return Err("assignment seed differs from its supplied commitment".into());
            }
            let arms = allocation(&seed, block, [first, second, third])?;
            let assignments: Vec<_> = [first, second, third].into_iter().zip(arms)
                .map(|(operator_id, arm)| json!({"operator_id": operator_id, "arm": arm}))
                .collect();
            println!("{}", json!({"block_id": block, "assignments": assignments}));
        }
        [operation, path, sha] if operation == "verify-plan" => {
            let plan: Plan = serde_json::from_slice(&pinned_file(path, sha)?)?;
            validate_plan(&plan)?;
            println!("{}", json!({
                "scope":"feasibility_assignment_structure",
                "assignment_sha256": sha,
                "cohort_id": plan.cohort_id,
                "matched_blocks": plan.blocks.len(),
                "assigned_episodes": plan.blocks.len() * 3,
                "assigned_cases": plan.blocks.iter().map(|block| block.cases.len() * 3).sum::<usize>(),
                "minimum_matched_blocks": MINIMUM_FEASIBILITY_BLOCKS
            }));
        }
        [operation, design_path, design_sha, runs_path, runs_sha]
            if operation == "audit-simulation-power" || operation == "audit-size-selection" =>
        {
            let design: PowerSimulationDesign = serde_json::from_slice(&pinned_file(design_path, design_sha)?)?;
            let runs: PowerSimulationRuns = serde_json::from_slice(&pinned_file(runs_path, runs_sha)?)?;
            let (schema, scope, audit) = if operation == "audit-size-selection" {
                (
                    "agentcottage.h3.simulation-size-selection.v2",
                    "private_monte_carlo_size_selection_only",
                    serde_json::to_value(audit_size_selection(&design, design_sha, &runs)?)?,
                )
            } else {
                (
                    "agentcottage.h3.simulation-power-audit.v1",
                    "private_monte_carlo_design_audit_only",
                    serde_json::to_value(audit_power_simulations(&design, design_sha, &runs)?)?,
                )
            };
            println!("{}", json!({
                "schema": schema,
                "scope": scope,
                "design_sha256": design_sha,
                "runs_sha256": runs_sha,
                "audit": audit,
            }));
        }
        [operation, plan_path, plan_sha, observation_path, observation_sha]
            if operation == "describe" || operation == "prepare-contrasts"
                || operation == "screen-bounded-contrasts" =>
        {
            let plan: Plan = serde_json::from_slice(&pinned_file(plan_path, plan_sha)?)?;
            let observations: Observations = serde_json::from_slice(&pinned_file(observation_path, observation_sha)?)?;
            let report = describe(&plan, plan_sha, &observations)?;
            let value = if operation == "describe" {
                json!({"observation_sha256": observation_sha, "descriptive_report": report})
            } else if operation == "screen-bounded-contrasts" {
                json!({
                    "schema": "agentcottage.h3.bounded-contrast-screen.v1",
                    "scope": "private_conditional_sensitivity_only",
                    "assignment_sha256": plan_sha,
                    "observation_sha256": observation_sha,
                    "assumptions": ["independent_blocks", "hard_support_for_all_assignments"],
                    "bounded_screen": screen_bounded_contrasts(&plan, &report)?,
                })
            } else {
                json!({
                    "schema": "agentcottage.h3.feasibility-contrast-inputs.v1",
                    "scope": "private_h3_feasibility_contrast_inputs_only",
                    "cohort_id": report.cohort_id,
                    "assignment_sha256": plan_sha,
                    "observation_sha256": observation_sha,
                    "observed_episodes": report.observed_episodes,
                    "stopped_episodes": report.stopped_episodes,
                    "incident_count": report.incident_count,
                    "unresolved_critical_incidents": report.unresolved_critical_incidents,
                    "critical_stop_discrepancies": report.critical_stop_discrepancies,
                    "envelope_discrepancies": report.envelope_discrepancies,
                    "isolation_record_supplied": report.isolation_record_supplied,
                    "evaluator_agreement_record_supplied": report.evaluator_agreement_record_supplied,
                    "numerator_denominators": {"time": 5, "cost": 1, "quality": 20},
                    "paired_blocks": paired_contrast_inputs(&report)?,
                })
            };
            let mut output = io::stdout().lock();
            serde_json::to_writer_pretty(&mut output, &value)?;
            writeln!(output)?;
        }
        _ => return Err("usage: agentcottage-h3-feasibility allocate SEED_FILE RAW_SEED_SHA256 BLOCK OP1 OP2 OP3 | verify-plan PLAN PLAN_SHA256 | (describe | prepare-contrasts | screen-bounded-contrasts) PLAN PLAN_SHA256 OBSERVATIONS OBSERVATION_SHA256 | (audit-simulation-power | audit-size-selection) DESIGN DESIGN_SHA256 RUNS RUNS_SHA256".into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    match execute(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

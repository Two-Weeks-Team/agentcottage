//! Join an independent operator's witnessed startup to admitted source evidence.

use super::{Capture, Roster, source};
use crate::{
    crossed::Key,
    ledger::Arm,
    linked_capture::attestation::{self, Binding, Signer, additional_key, canonical_digest},
    signed::{decode_hex, digest_hex},
    stream::captured_neutral_directory,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Freeze {
    roster_sha256: String,
    policy_sha256: String,
    adapter_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    roles: Roles,
    rows: Vec<SignedStartup>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Roles {
    candidate_owner: Signer,
    operator: Signer,
    launch_observer: Signer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedStartup {
    startup: Startup,
    operator_signature_hex: String,
    launch_observer_signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Startup {
    run: String,
    profile: Key,
    case_id: String,
    directory_json: String,
    policy_sha256: String,
    adapter_sha256: String,
    source_terminal_sha256: String,
    isolation: Isolation,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Isolation {
    ProofFreeDirectoryAndBrokerOnly,
}

#[derive(Serialize)]
struct Issue<'a> {
    run: &'a str,
    reason: &'static str,
}

#[derive(Serialize)]
pub(crate) struct Report<'a> {
    scope: &'static str,
    assigned: usize,
    admitted_runs: BTreeSet<&'a str>,
    issues: Vec<Issue<'a>>,
}

impl Report<'_> {
    pub(crate) fn admitted_runs(&self) -> &BTreeSet<&str> {
        &self.admitted_runs
    }
}

pub(crate) fn audit<'a>(
    freeze: &Freeze,
    observations: &Observations,
    inquiry: &source::Evidence<'_>,
    source_pin: &str,
    cost_roster: &Roster,
    effect_roster: &attestation::Roster,
    capture: &'a Capture,
) -> Result<Report<'a>, String> {
    if observations.schema != "agentcottage.h1.comparator-startup-observations-development.v1"
        || freeze.roster_sha256 != canonical_digest(&observations.roles)?
        || decode_hex::<32>(&freeze.policy_sha256).is_none()
        || decode_hex::<32>(&freeze.adapter_sha256).is_none()
    {
        return Err("comparator roster or executable commitments disagree".into());
    }
    let roles = &observations.roles;
    let comparators = [
        &roles.candidate_owner,
        &roles.operator,
        &roles.launch_observer,
    ];
    let [_, operator_key, observer_key] = attestation::distinct_keys(comparators)?;
    inquiry.require_separate_effect_roles(cost_roster, comparators)?;
    for role in comparators {
        additional_key(&effect_roster.signers(), role)?;
    }
    let binding = Binding {
        domain: "agentcottage.h1.comparator-startup-signature.v1",
        plan_sha256: inquiry.cost_binding.plan_sha256,
        roster_sha256: &freeze.roster_sha256,
        broker_cell_sha256: source_pin,
    };
    let assignments: BTreeMap<_, _> = capture
        .assignments
        .iter()
        .filter(|row| row.arm == Arm::IndependentComparator)
        .map(|row| (row.run.as_str(), row))
        .collect();
    let mut rows = BTreeMap::new();
    for row in &observations.rows {
        let run = row.startup.run.as_str();
        if !assignments.contains_key(run) || rows.insert(run, row).is_some() {
            return Err("foreign or duplicate comparator startup run".into());
        }
    }
    let terminals = inquiry.observations.terminals();
    let processes = inquiry.observations.proof_processes();
    let mut result = Report {
        scope: "synthetic_signed_comparator_startup_declaration",
        assigned: assignments.len(),
        admitted_runs: BTreeSet::new(),
        issues: Vec::new(),
    };
    for (run, assigned) in assignments {
        let Some(row) = rows.get(run) else {
            result.issues.push(Issue {
                run,
                reason: "missing_startup",
            });
            continue;
        };
        let start = &row.startup;
        let reason = if !binding.verify(
            "comparator_operator",
            &operator_key,
            start,
            &row.operator_signature_hex,
        )? || !binding.verify(
            "comparator_launch_observer",
            &observer_key,
            start,
            &row.launch_observer_signature_hex,
        )? {
            "signature_mismatch"
        } else if start.profile != assigned.key
            || start.case_id != assigned.root
            || !captured_neutral_directory(
                &start.directory_json,
                &assigned.directory_sha256,
                &assigned.root,
            )
        {
            "assignment_or_directory_mismatch"
        } else if start.policy_sha256 != freeze.policy_sha256
            || start.adapter_sha256 != freeze.adapter_sha256
        {
            "executable_commitment_mismatch"
        } else if !terminals
            .get(run)
            .is_some_and(|raw| digest_hex(raw.as_bytes()) == start.source_terminal_sha256)
        {
            "source_terminal_mismatch"
        } else if processes
            .get(run)
            .is_some_and(|process| process.uses_preload_interface())
        {
            "preload_interface_conflict"
        } else {
            result.admitted_runs.insert(run);
            continue;
        };
        result.issues.push(Issue { run, reason });
    }
    Ok(result)
}

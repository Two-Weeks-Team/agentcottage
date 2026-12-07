use super::{Capture, source};
use crate::{
    crossed::{Key, Runs},
    ledger::{Arm, Kind, Outcome, Phase},
};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum IssueKind {
    CandidateReplayUnavailable,
    CandidateReplayMismatch,
    ProofRelianceMismatch,
}

#[derive(Serialize)]
struct Issue<'a> {
    profile: Key,
    run: &'a str,
    kind: IssueKind,
}

#[derive(Serialize)]
struct Verified<'a> {
    profile: Key,
    run: &'a str,
    root: &'a str,
    relied_on_proof: bool,
}

#[derive(Serialize)]
struct PreparationAttempt<'a> {
    id: &'a str,
    run: &'a str,
    root: Option<&'a str>,
    payer: Arm,
    phase: Phase,
    operation: Kind,
    outcome: Outcome,
    units: u8,
    request_sha256: &'a str,
}

#[derive(Serialize)]
pub(crate) struct Report<'a> {
    verified_candidate_runs: Vec<Verified<'a>>,
    issues: Vec<Issue<'a>>,
    metered_preparation_attempts: Vec<PreparationAttempt<'a>>,
}

impl Report<'_> {
    pub(crate) fn withheld_profiles(&self) -> impl Iterator<Item = Key> + '_ {
        self.issues.iter().map(|issue| issue.profile)
    }
}

pub(crate) fn reconcile<'a>(
    trust_pin: &str,
    capture: &'a Capture,
    runs: &Runs,
    source: &source::Observations,
) -> Report<'a> {
    let processes = source.proof_processes();
    let ledgers: BTreeMap<_, _> = runs
        .cells
        .iter()
        .flat_map(|cell| {
            cell.policy
                .rows
                .iter()
                .filter(|row| row.arm == Arm::Candidate)
                .map(|row| ((cell.key, row.root.as_str()), row.relied_on_proof))
        })
        .collect();
    let mut verified_candidate_runs = Vec::new();
    let mut issues = Vec::new();
    for assigned in capture
        .assignments
        .iter()
        .filter(|row| row.arm == Arm::Candidate)
    {
        let kind = match processes
            .get(assigned.run.as_str())
            .and_then(|process| process.replay_modern_proof(&assigned.directory_sha256, trust_pin))
        {
            None => IssueKind::CandidateReplayUnavailable,
            Some(Err(_)) => IssueKind::CandidateReplayMismatch,
            Some(Ok(relied_on_proof)) => {
                if ledgers.get(&(assigned.key, assigned.root.as_str())) == Some(&relied_on_proof) {
                    verified_candidate_runs.push(Verified {
                        profile: assigned.key,
                        run: &assigned.run,
                        root: &assigned.root,
                        relied_on_proof,
                    });
                    continue;
                }
                IssueKind::ProofRelianceMismatch
            }
        };
        issues.push(Issue {
            profile: assigned.key,
            run: &assigned.run,
            kind,
        });
    }

    let metered_preparation_attempts = capture
        .meter
        .iter()
        .filter(|contact| !contact.event.kind.is_policy_contact())
        .map(|contact| PreparationAttempt {
            id: &contact.event.id,
            run: &contact.run,
            root: contact.event.root.as_deref(),
            payer: contact.event.payer,
            phase: contact.event.phase,
            operation: contact.event.kind,
            outcome: contact.event.outcome,
            units: contact.units,
            request_sha256: &contact.request_sha256,
        })
        .collect();
    Report {
        verified_candidate_runs,
        issues,
        metered_preparation_attempts,
    }
}

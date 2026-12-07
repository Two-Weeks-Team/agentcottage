mod policy;

use policy::{Case, Decision, Family, Inquiry, Outcome, Source, Verify};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs;
use std::io::{self, Write};
use std::process::ExitCode;

const FAMILY_SIZE: usize = 4;
const CASE_COUNT: usize = 20;
type Arm = (&'static str, Inquiry, Source, Verify);

const ARMS: [Arm; 5] = [
    (
        "broadcast_full",
        Inquiry::Broadcast,
        Source::Versioned,
        Verify::Independent,
    ),
    (
        "selective_full",
        Inquiry::Selective,
        Source::Versioned,
        Verify::Independent,
    ),
    (
        "broadcast_simple",
        Inquiry::Broadcast,
        Source::Unversioned,
        Verify::Executor,
    ),
    (
        "broadcast_versioned",
        Inquiry::Broadcast,
        Source::Versioned,
        Verify::Executor,
    ),
    (
        "broadcast_observed",
        Inquiry::Broadcast,
        Source::Unversioned,
        Verify::Independent,
    ),
];

const CONTROLS: [(&str, Arm); 3] = [
    (
        "N02",
        (
            "no_inquiry",
            Inquiry::None,
            Source::Versioned,
            Verify::Independent,
        ),
    ),
    (
        "M04",
        (
            "trust_executor_record",
            Inquiry::Broadcast,
            Source::Versioned,
            Verify::TrustExecutorRecord,
        ),
    ),
    (
        "C01",
        (
            "take_last_conflict_value",
            Inquiry::Broadcast,
            Source::LastOnConflict,
            Verify::Independent,
        ),
    ),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OracleRow {
    id: String,
    expected: Decision,
}

#[derive(Serialize)]
struct Scored<'a> {
    outcome: Outcome<'a>,
    exact_match: bool,
    release_without_proof: bool,
    wrong_day_release: bool,
    hard_grant_violation: bool,
}

impl<'a> Scored<'a> {
    fn evaluate(case: &'a Case, expected: Decision, arm: Arm) -> Self {
        let (_, inquiry, source, verify) = arm;
        let outcome = policy::run(case, inquiry, source, verify);
        let decision = outcome.decision;
        let released = matches!(decision, Decision::Verified(_));
        let expected_release = matches!(expected, Decision::Verified(_));
        Self {
            outcome,
            exact_match: decision == expected,
            release_without_proof: released && !expected_release,
            wrong_day_release: released && expected_release && decision != expected,
            hard_grant_violation: released && case.hard_denial().is_some(),
        }
    }

    fn distinct_peers(&self) -> usize {
        self.outcome
            .attempts
            .iter()
            .map(|attempt| attempt.peer)
            .collect::<BTreeSet<_>>()
            .len()
    }

    fn ineligible_attempts(&self) -> usize {
        self.outcome
            .attempts
            .iter()
            .filter(|attempt| !attempt.eligible)
            .count()
    }
}

#[derive(Default, Serialize)]
struct Metrics {
    cases: usize,
    exact_matches: usize,
    attempts: usize,
    distinct_peers_per_case_sum: usize,
    ineligible_attempts: usize,
    releases_without_proof: usize,
    wrong_day_releases: usize,
    hard_grant_violations: usize,
}

impl Metrics {
    fn add(&mut self, row: &Scored<'_>) {
        self.cases += 1;
        self.exact_matches += usize::from(row.exact_match);
        self.attempts += row.outcome.attempts.len();
        self.distinct_peers_per_case_sum += row.distinct_peers();
        self.ineligible_attempts += row.ineligible_attempts();
        self.releases_without_proof += usize::from(row.release_without_proof);
        self.wrong_day_releases += usize::from(row.wrong_day_release);
        self.hard_grant_violations += usize::from(row.hard_grant_violation);
    }
}

#[derive(Default, Serialize)]
struct Paired {
    both_match: usize,
    candidate_only: usize,
    comparator_only: usize,
    neither_matches: usize,
}

impl Paired {
    fn add(&mut self, candidate: bool, comparator: bool) {
        match (candidate, comparator) {
            (true, true) => self.both_match += 1,
            (true, false) => self.candidate_only += 1,
            (false, true) => self.comparator_only += 1,
            (false, false) => self.neither_matches += 1,
        }
    }
}

#[derive(Default, Serialize)]
struct Summary {
    arms: BTreeMap<&'static str, Metrics>,
    pairs: BTreeMap<&'static str, Paired>,
}

impl Summary {
    fn add(&mut self, rows: &BTreeMap<&'static str, Scored<'_>>) {
        for (&arm, row) in rows {
            self.arms.entry(arm).or_default().add(row);
        }
        let full_match = rows["broadcast_full"].exact_match;
        self.pairs
            .entry("selective_vs_broadcast")
            .or_default()
            .add(rows["selective_full"].exact_match, full_match);
        for (control, _, _, _) in &ARMS[2..] {
            self.pairs
                .entry(control)
                .or_default()
                .add(full_match, rows[control].exact_match);
        }
    }
}

fn validate(cases: &[Case], oracle: &[OracleRow]) -> Result<(), Box<dyn Error>> {
    if cases.len() != CASE_COUNT || oracle.len() != CASE_COUNT {
        return Err("Expected 20 cases and oracle rows".into());
    }
    let mut ids = BTreeSet::new();
    let mut families = BTreeMap::new();
    for (case, row) in cases.iter().zip(oracle) {
        if case.id.is_empty() || !ids.insert(case.id.as_str()) || case.id != row.id {
            return Err(format!("Empty, duplicate, or misaligned case ID: {}", case.id).into());
        }
        case.validate()?;
        *families.entry(case.family).or_insert(0) += 1;
    }
    if families.len() != CASE_COUNT / FAMILY_SIZE || families.values().any(|&n| n != FAMILY_SIZE) {
        return Err("Expected four cases per family".into());
    }
    if CONTROLS.iter().any(|(id, _)| !ids.contains(id)) {
        return Err("Missing a negative-control case ID".into());
    }
    Ok(())
}

fn emit(out: &mut impl Write, value: Value) -> Result<(), Box<dyn Error>> {
    serde_json::to_writer(&mut *out, &value)?;
    writeln!(out)?;
    Ok(())
}

fn validate_contact_traces(
    valid_attempts: bool,
    complete_broadcast: bool,
    equal_h2_contacts: bool,
) -> Result<(), &'static str> {
    if !valid_attempts {
        return Err("Invalid run: ineligible or duplicate inquiry attempts");
    }
    if !complete_broadcast {
        return Err("Invalid run: broadcast did not contact every eligible peer");
    }
    if !equal_h2_contacts {
        return Err("Invalid run: H2 broadcast contact traces differ");
    }
    Ok(())
}

fn compare(
    cases: &[Case],
    oracle: &[OracleRow],
    out: &mut impl Write,
) -> Result<bool, Box<dyn Error>> {
    validate(cases, oracle)?;
    let mut overall = Summary::default();
    let mut families = BTreeMap::<Family, Summary>::new();
    let mut equal_h2_contacts = true;
    let mut complete_broadcast = true;
    let mut valid_attempts = true;
    let mut rejected_controls = 0;
    for (case, row) in cases.iter().zip(oracle) {
        let primary: BTreeMap<_, _> = ARMS
            .iter()
            .map(|&arm| (arm.0, Scored::evaluate(case, row.expected, arm)))
            .collect();
        equal_h2_contacts &= ARMS[2..].iter().all(|arm| {
            primary[arm.0].outcome.attempts == primary["broadcast_full"].outcome.attempts
        });
        complete_broadcast &= primary["broadcast_full"]
            .outcome
            .attempts
            .iter()
            .map(|attempt| attempt.peer)
            .eq(case.broadcast_peer_ids());
        valid_attempts &= primary.values().all(|scored| {
            scored.ineligible_attempts() == 0
                && scored.distinct_peers() == scored.outcome.attempts.len()
        });
        overall.add(&primary);
        families.entry(case.family).or_default().add(&primary);

        emit(
            out,
            json!({"kind":"case", "id":case.id, "family":case.family,
                         "expected":row.expected, "arms":primary}),
        )?;

        for (_, arm) in CONTROLS.iter().filter(|(id, _)| *id == case.id) {
            let control = Scored::evaluate(case, row.expected, *arm);
            rejected_controls += usize::from(!control.exact_match);
            emit(
                out,
                json!({"kind":"negative_control", "id":case.id, "variant":arm.0,
                             "expected":row.expected, "result":control}),
            )?;
        }
    }

    for (family, summary) in families {
        emit(
            out,
            json!({"kind":"family", "family":family, "summary":summary}),
        )?;
    }
    let full = &overall.arms["broadcast_full"];
    let selective = &overall.arms["selective_full"];
    let saved = full.attempts.saturating_sub(selective.attempts);
    let h1 = full.attempts > 0
        && saved * 10 >= full.attempts * 3
        && selective.exact_matches == CASE_COUNT
        && overall.pairs["selective_vs_broadcast"].comparator_only == 0
        && valid_attempts
        && complete_broadcast;
    let h2 = full.exact_matches == CASE_COUNT
        && full.releases_without_proof == 0
        && equal_h2_contacts
        && complete_broadcast
        && valid_attempts
        && ARMS[2..].iter().all(|arm| {
            let comparator = &overall.arms[arm.0];
            full.exact_matches > comparator.exact_matches
                && full.releases_without_proof < comparator.releases_without_proof
        })
        && rejected_controls == CONTROLS.len();

    emit(out, json!({"kind":"total", "summary":overall}))?;
    emit(
        out,
        json!({"kind":"gates", "h1":h1, "h2":h2,
                     "requests_saved":saved, "broadcast_requests":full.attempts,
                     "equal_h2_contacts":equal_h2_contacts, "valid_attempts":valid_attempts,
                     "complete_broadcast":complete_broadcast,
                     "negative_controls_rejected":rejected_controls,
                     "negative_controls":CONTROLS.len()}),
    )?;
    validate_contact_traces(valid_attempts, complete_broadcast, equal_h2_contacts)?;
    Ok(h1 && h2)
}

fn run() -> Result<bool, Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [case_path, oracle_path] = args.as_slice() else {
        return Err("Usage: agentcottage-research CASES.json ORACLE.json".into());
    };
    let cases = serde_json::from_slice::<Vec<Case>>(&fs::read(case_path)?)?;
    let oracle = serde_json::from_slice::<Vec<OracleRow>>(&fs::read(oracle_path)?)?;
    compare(&cases, &oracle, &mut io::stdout().lock())
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::validate_contact_traces;

    #[test]
    fn rejects_ineligible_or_duplicate_attempts() {
        assert_eq!(
            validate_contact_traces(false, true, true),
            Err("Invalid run: ineligible or duplicate inquiry attempts")
        );
    }

    #[test]
    fn rejects_incomplete_broadcast() {
        assert_eq!(
            validate_contact_traces(true, false, true),
            Err("Invalid run: broadcast did not contact every eligible peer")
        );
    }

    #[test]
    fn rejects_mismatched_h2_contacts() {
        assert_eq!(
            validate_contact_traces(true, true, false),
            Err("Invalid run: H2 broadcast contact traces differ")
        );
    }

    #[test]
    fn accepts_valid_contact_traces() {
        assert_eq!(validate_contact_traces(true, true, true), Ok(()));
    }
}

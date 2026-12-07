use super::*;

const MINUTE_MS: u64 = 60_000;
const CONTROLS: [Arm; 2] = [Arm::HistoryMatched, Arm::CurrentContext];

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

fn totals(report: &Report, arm: Arm, value: impl Fn(&EpisodeSummary) -> u64) -> u64 {
    report
        .blocks
        .iter()
        .flat_map(|block| &block.episodes)
        .filter(|episode| episode.arm == arm)
        .map(value)
        .sum()
}

fn minutes_and_cost_gates(report: &Report) -> bool {
    let staffed_time = totals(report, Arm::Staffed, |entry| entry.active.high);
    let staffed_cost = totals(report, Arm::Staffed, |entry| entry.cost.high);
    // Equal assignment counts let the conditional fixture guard compare integer totals.
    // This intentionally omits confirmatory interval estimation from actual episodes.
    CONTROLS.into_iter().all(|control| {
        assert_eq!(
            report.arm_summaries[&Arm::Staffed].assigned_cases,
            report.arm_summaries[&control].assigned_cases
        );
        5 * staffed_time <= 4 * totals(report, control, |entry| entry.active.low)
            && staffed_cost <= totals(report, control, |entry| entry.cost.low)
    })
}

fn quality_gates(report: &Report) -> bool {
    let staffed = totals(report, Arm::Staffed, |entry| {
        entry.verified_acceptable as u64
    });
    let assigned = report.arm_summaries[&Arm::Staffed].assigned_cases as u64;
    CONTROLS.into_iter().all(|control| {
        assert_eq!(
            assigned,
            report.arm_summaries[&control].assigned_cases as u64
        );
        20 * staffed + assigned
            >= 20 * totals(report, control, |entry| entry.verified_acceptable as u64)
    })
}

fn modeled_report(
    n: usize,
    staffed_proofs_missing: usize,
    known_staffed_overhead: u64,
    missing_staffed_cost_upper: u64,
) -> Report {
    let mut plan = roster();
    plan.cohort_id = format!("synthetic-staffing-{n}");
    for block in &mut plan.blocks {
        block.window_end_unix_ms = block.window_start_unix_ms + 180 * MINUTE_MS;
        block.cases = (0..n)
            .map(|slot| Case {
                slot: format!("modeled-case-{slot}"),
                expected: if slot == 0 {
                    Outcome::Held
                } else {
                    Outcome::Acceptable
                },
                deadline_unix_ms: block.window_end_unix_ms,
            })
            .collect();
        for episode in &mut block.episodes {
            episode.active_bound_ms = 180 * MINUTE_MS;
            episode.cost_bound_minor = 50_000;
        }
    }
    let mut measured = observations(&plan);
    for ((block, episode), measurement) in plan
        .blocks
        .iter()
        .flat_map(|block| block.episodes.iter().map(move |episode| (block, episode)))
        .zip(&mut measured.episodes)
    {
        let (setup, per_case, overhead, missing_cost) = match episode.arm {
            Arm::Staffed => (
                12,
                2,
                300 + known_staffed_overhead,
                missing_staffed_cost_upper,
            ),
            Arm::HistoryMatched => (0, 4, 0, 0),
            Arm::CurrentContext => (0, 6, 0, 0),
        };
        let mut clock = block.window_start_unix_ms;
        let mut event = |category, minutes| {
            let start = clock;
            clock += minutes * MINUTE_MS;
            Event {
                actor_id: episode.operator_id.clone(),
                category,
                start_unix_ms: start,
                end_unix_ms: clock,
                evidence_ref: "synthetic-clock".into(),
            }
        };
        measurement.events.clear();
        measurement.cases.clear();
        if setup != 0 {
            measurement.events.push(event(TimeCategory::Setup, setup));
        }
        let proofs_missing = if episode.arm == Arm::Staffed {
            staffed_proofs_missing
        } else {
            0
        };
        for (index, case) in block.cases.iter().enumerate() {
            let intervention = event(TimeCategory::Intervention, per_case);
            measurement.cases.push(ScoredCase {
                slot: case.slot.clone(),
                outcome: case.expected,
                completion_unix_ms: Some(intervention.end_unix_ms),
                proof_ref: (index < n - proofs_missing).then(|| "synthetic-verification".into()),
            });
            measurement.events.push(intervention);
        }
        let person_minutes: u64 = measurement
            .events
            .iter()
            .map(|entry| (entry.end_unix_ms - entry.start_unix_ms) / MINUTE_MS)
            .sum();
        measurement.events.push(event(TimeCategory::PassiveWait, 1));
        measurement.charges = [
            ("labor", CostCategory::Labor, person_minutes * 100),
            ("qualification", CostCategory::Qualification, 200),
            ("usage", CostCategory::BilledUsage, n as u64 * 25),
            ("setup", CostCategory::SetupOverhead, overhead),
        ]
        .map(|(label, category, minor_units)| Charge {
            allocation_id: format!("synthetic-{}-{label}", episode.id),
            category,
            minor_units,
            evidence_ref: format!("synthetic-{label}"),
        })
        .into();
        measurement.missing_cost_upper_minor = missing_cost;
    }
    assert_eq!(measured.evidence_kind, EvidenceKind::DevelopmentFixture);
    assert!(describe(&plan, &measured.assignment_sha256, &measured).is_err());
    build_report(&plan, &measured).unwrap()
}

#[test]
fn setup_overhead_changes_the_synthetic_staffing_threshold_with_workload_size() {
    for n in 1..=24 {
        let report = modeled_report(n, 0, 0, 0);
        let staffed = &report.arm_summaries[&Arm::Staffed];
        let history = &report.arm_summaries[&Arm::HistoryMatched];
        let current = &report.arm_summaries[&Arm::CurrentContext];
        close(staffed.active_minutes_per_case[0], 2.0 + 12.0 / n as f64);
        close(history.active_minutes_per_case[0], 4.0);
        close(current.active_minutes_per_case[0], 6.0);
        close(staffed.cost_minor_per_case[0], 225.0 + 1_700.0 / n as f64);
        close(history.cost_minor_per_case[0], 425.0 + 200.0 / n as f64);
        close(current.cost_minor_per_case[0], 625.0 + 200.0 / n as f64);
        assert_eq!(report.assigned_cases, 18 * n);
        assert_eq!(report.verified_acceptable, report.assigned_cases);
        assert_eq!(report.envelope_discrepancies, 0);
        assert_eq!(
            minutes_and_cost_gates(&report),
            n >= 10,
            "the assumed joint threshold first passes at ten cases per episode"
        );
        println!(
            "H3_WORKLOAD\t{n}\t{:.6}\t{:.6}\t{:.6}",
            staffed.active_minutes_per_case[0],
            history.active_minutes_per_case[0],
            current.active_minutes_per_case[0]
        );
    }
}

#[test]
fn one_missing_proof_per_staffed_episode_changes_the_synthetic_quality_gate() {
    for (n, expected) in [(19, false), (20, true), (21, true)] {
        let report = modeled_report(n, 1, 0, 0);
        assert_eq!(report.assigned_cases, 18 * n);
        assert_eq!(report.verified_acceptable, 18 * n - 6);
        assert_eq!(report.uncredited_positive_claims, 6);
        assert!(minutes_and_cost_gates(&report));
        assert_eq!(quality_gates(&report), expected);
    }
}

#[test]
fn a_faster_staffed_episode_can_fail_the_synthetic_cost_gate() {
    let report = modeled_report(10, 0, 600, 0);
    let staffed = &report.arm_summaries[&Arm::Staffed];
    let history = &report.arm_summaries[&Arm::HistoryMatched];
    assert_eq!(staffed.active_minutes_per_case, [3.2, 3.2]);
    assert_eq!(staffed.cost_minor_per_case, [455.0, 455.0]);
    assert_eq!(history.cost_minor_per_case, [445.0, 445.0]);
    assert!(!minutes_and_cost_gates(&report));
    assert!(quality_gates(&report));
    println!(
        "H3_COST\tknown_overhead\t{}\t{}\t{}",
        staffed.cost_minor_per_case[0],
        staffed.cost_minor_per_case[1],
        history.cost_minor_per_case[0]
    );
}

#[test]
fn missing_cost_can_straddle_the_synthetic_gate_without_changing_assigned_cases() {
    let report = modeled_report(10, 0, 0, 600);
    let staffed = &report.arm_summaries[&Arm::Staffed];
    let history = &report.arm_summaries[&Arm::HistoryMatched];
    assert_eq!(staffed.cost_minor_per_case, [395.0, 455.0]);
    assert!(staffed.cost_minor_per_case[0] <= history.cost_minor_per_case[0]);
    assert!(staffed.cost_minor_per_case[1] > history.cost_minor_per_case[0]);
    assert!(!minutes_and_cost_gates(&report));
    assert_eq!(report.assigned_cases, 180);
    assert!(report.moments.is_none());
    println!(
        "H3_COST\tmissing_overhead\t{}\t{}\t{}",
        staffed.cost_minor_per_case[0],
        staffed.cost_minor_per_case[1],
        history.cost_minor_per_case[0]
    );
}

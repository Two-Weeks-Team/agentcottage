use crate::{
    crossed::*,
    ledger::{self, Arm, Kind},
    model::{Grant, Source},
};

const PIN: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn plan() -> Plan {
    let roots = |prefix, widths: [u8; 4]| {
        widths
            .into_iter()
            .enumerate()
            .map(|(index, routes)| Root {
                id: format!("{prefix}-{index}"),
                routes,
                schedule_endpoints: (0..routes)
                    .map(|route| format!("{prefix}-{index}-route-{route}"))
                    .collect(),
            })
            .collect()
    };
    Plan {
        schema: PLAN_SCHEMA.into(),
        cohort: "opaque-roots-development".into(),
        ordinary: roots("ordinary", [1, 1, 2, 2]),
        closure: roots("closure", [3, 3, 4, 4]),
        stale_or_conflict: roots("held", [1, 1, 2, 2]),
        intermittent_roots: ["closure-1".into(), "closure-2".into()],
    }
}

fn oracle(plan: &Plan) -> Oracle {
    Oracle {
        schema: ORACLE_SCHEMA.into(),
        plan_sha256: PIN.into(),
        rows: plan
            .ordinary
            .iter()
            .chain(&plan.closure)
            .chain(&plan.stale_or_conflict)
            .map(|root| OracleRow {
                root: root.id.clone(),
                target: "fixture-target".into(),
                source: if root.id.starts_with("held") {
                    Source::HoldConflict
                } else {
                    Source::Select(80)
                },
                grant: Grant::Granted,
            })
            .collect(),
    }
}

fn key(mask: u8) -> Key {
    Key {
        mask,
        erased_witness: 1,
        registry: Registry::Complete,
    }
}

fn cell(plan: &Plan, key: Key) -> Cell {
    let name = key.name();
    let mut result = Cell {
        key,
        policy: ledger::PolicyTraces {
            schema: ledger::POLICY_SCHEMA.into(),
            profile: name.clone(),
            arms: ARMS.into(),
            roots: Vec::new(),
            rows: Vec::new(),
        },
        meter: ledger::Meter {
            schema: ledger::METER_SCHEMA.into(),
            profile: name.clone(),
            evidence: ledger::Evidence::DevelopmentFixture,
            capture_ref: "synthetic-meter".into(),
            requests: Vec::new(),
        },
        allocation: ledger::AllocationPlan {
            schema: ledger::ALLOCATION_SCHEMA.into(),
            profile: name,
            rows: Vec::new(),
            zero_incremental_proof: vec![ledger::ProofInventory {
                arm: Arm::Candidate,
                inventory_ref: "synthetic-proof".into(),
                equivalent_access_ref: "fixture-common-scope".into(),
            }],
        },
        outcomes: Vec::new(),
    };
    for root in plan
        .ordinary
        .iter()
        .chain(&plan.closure)
        .chain(&plan.stale_or_conflict)
    {
        result.policy.roots.push(root.id.clone());
        for arm in ARMS {
            let relayed = arm == Arm::Candidate && root.id.starts_with("closure");
            let width = if relayed {
                let closure_index = plan
                    .closure
                    .iter()
                    .position(|closure| closure.id == root.id)
                    .unwrap();
                1 + u8::from(key.mask & (1 << closure_index) != 0)
            } else {
                root.routes
            };
            let mut attempts = Vec::new();
            for route in 0..width {
                let id = format!("event-{}", result.meter.requests.len());
                let endpoint = format!("{}-route-{route}", root.id);
                attempts.push(ledger::Contact {
                    id: id.clone(),
                    kind: Kind::Schedule,
                    endpoint: endpoint.clone(),
                });
                result.meter.requests.push(ledger::MeterEvent {
                    id: id.clone(),
                    kind: Kind::Schedule,
                    endpoint,
                    payer: arm,
                    root: Some(root.id.clone()),
                    operation: "fixture-inquiry".into(),
                    attempt: 1,
                    phase: ledger::Phase::DuringEpisode,
                    outcome: ledger::Outcome::Delivered,
                    authorization: ledger::Authorization::Current,
                });
                result.allocation.rows.push(ledger::Allocation {
                    request_id: id,
                    beneficiaries: vec![arm],
                });
            }
            result.policy.rows.push(ledger::PolicyRow {
                arm,
                root: root.id.clone(),
                relied_on_proof: relayed,
                attempts,
            });
            result.outcomes.push(Observed {
                root: root.id.clone(),
                arm,
                source: if root.id.starts_with("held") {
                    Source::HoldConflict
                } else {
                    Source::Select(80)
                },
                grant: Grant::Granted,
                started: false,
                written: None,
            });
        }
    }
    result
}

fn runs(cells: Vec<Cell>) -> Runs {
    Runs {
        schema: RUN_SCHEMA.into(),
        plan_sha256: PIN.into(),
        cells,
    }
}

#[test]
fn a_registry_capture_gap_withholds_only_its_own_paired_comparison() {
    let plan = plan();
    let complete = key(0);
    let unavailable = Key {
        registry: Registry::Unavailable,
        ..complete
    };
    let runs = runs(vec![cell(&plan, complete), cell(&plan, unavailable)]);
    let report = score_admitted_inquiry(
        &plan,
        PIN,
        &oracle(&plan),
        &runs,
        &[(complete, "registry condition withheld")].into(),
    )
    .unwrap();
    let held = report.cells.iter().find(|row| row.key == complete).unwrap();
    let unaffected = report
        .cells
        .iter()
        .find(|row| row.key == unavailable)
        .unwrap();
    assert_eq!(held.disposition, Disposition::Inconclusive);
    assert!(held.compared.is_empty());
    assert_eq!(held.arms[&Arm::Candidate].charged, 16);
    assert_eq!(unaffected.disposition, Disposition::Passed);
    assert_eq!(unaffected.compared.len(), 3);
    assert_eq!(report.primary_passed, 1);
}

#[test]
fn a_complete_development_grid_keeps_all_144_profiles() {
    let plan = plan();
    let cells = [
        Registry::Complete,
        Registry::Intermittent,
        Registry::Unavailable,
    ]
    .into_iter()
    .flat_map(|registry| {
        (1..=3).flat_map(move |erased_witness| {
            (0..16).map(move |mask| Key {
                mask,
                erased_witness,
                registry,
            })
        })
    })
    .map(|key| cell(&plan, key))
    .collect();
    let score = score(&plan, PIN, &oracle(&plan), &runs(cells)).unwrap();
    assert_eq!(score.cells.len(), 144);
    assert_eq!(score.cells.iter().filter(|row| row.primary).count(), 99);
    assert_eq!(score.primary_passed, 99);
    assert_eq!(score.primary_disposition, Disposition::Passed);
    assert_eq!(
        score
            .cells
            .iter()
            .filter(|row| row.disposition == Disposition::Failed)
            .count(),
        45
    );
}

#[test]
fn valid_three_arm_cells_keep_counts_without_passing_the_complete_comparison() {
    let plan = plan();
    let mut partial = cell(&plan, key(0));
    let removed = partial
        .meter
        .requests
        .iter()
        .filter(|event| event.payer == Arm::IndependentComparator)
        .map(|event| event.id.clone())
        .collect::<std::collections::BTreeSet<_>>();
    partial
        .policy
        .arms
        .retain(|arm| *arm != Arm::IndependentComparator);
    partial
        .policy
        .rows
        .retain(|row| row.arm != Arm::IndependentComparator);
    partial
        .meter
        .requests
        .retain(|event| !removed.contains(&event.id));
    partial
        .allocation
        .rows
        .retain(|row| !removed.contains(&row.request_id));
    partial
        .outcomes
        .retain(|row| row.arm != Arm::IndependentComparator);
    let mut invalid = partial.clone();
    invalid.key = key(1);
    let profile = invalid.key.name();
    invalid.policy.profile = profile.clone();
    invalid.meter.profile = profile.clone();
    invalid.allocation.profile = profile;
    invalid.allocation.rows.pop();
    let report = score(&plan, PIN, &oracle(&plan), &runs(vec![partial, invalid])).unwrap();
    assert_eq!(report.cells.len(), 144);
    assert_eq!(report.primary_inconclusive, 99);
    assert_eq!(report.primary_passed, 0);
    let present = report.cells.iter().find(|row| row.key == key(0)).unwrap();
    assert_eq!(
        present.reason.as_deref(),
        Some("independently operated comparator missing")
    );
    assert_eq!(present.arms.len(), 3);
    assert_eq!(present.arms[&Arm::Candidate].exact, 12);
    assert_eq!(present.arms[&Arm::Candidate].charged, 16);
    assert_eq!(present.compared.len(), 2);
    let rejected = report.cells.iter().find(|row| row.key == key(1)).unwrap();
    assert!(
        rejected
            .reason
            .as_deref()
            .unwrap()
            .contains("missing allocation")
    );
    assert!(rejected.arms.is_empty());
}

#[test]
fn missing_or_incoherent_cells_remain_inconclusive_without_dropping_the_denominator() {
    let plan = plan();
    let mut broken = cell(&plan, key(1));
    broken.allocation.rows.pop();
    let score = score(
        &plan,
        PIN,
        &oracle(&plan),
        &runs(vec![cell(&plan, key(0)), broken]),
    )
    .unwrap();
    assert_eq!(score.cells.len(), 144);
    assert_eq!(score.primary_passed, 1);
    assert_eq!(score.primary_inconclusive, 98);
    let broken = score.cells.iter().find(|row| row.key == key(1)).unwrap();
    assert_eq!(broken.disposition, Disposition::Inconclusive);
    assert!(
        broken
            .reason
            .as_ref()
            .unwrap()
            .contains("missing allocation")
    );
    let missing = score.cells.iter().find(|row| row.key == key(2)).unwrap();
    assert_eq!(missing.disposition, Disposition::Inconclusive);
    assert!(missing.reason.as_ref().unwrap().contains("missing profile"));
}

#[test]
fn cheap_wrong_source_and_overbudget_authorized_runs_are_distinct_failures() {
    let plan = plan();
    let mut wrong = cell(&plan, key(0));
    wrong.outcomes[0].source = Source::Select(81);
    let mut costly = cell(&plan, key(3));
    costly.meter.requests.push(ledger::MeterEvent {
        id: "extra-preflight".into(),
        kind: Kind::Refresh,
        endpoint: "fixture-refresh".into(),
        payer: Arm::Candidate,
        root: None,
        operation: "refresh".into(),
        attempt: 1,
        phase: ledger::Phase::BeforeEpisode,
        outcome: ledger::Outcome::Timeout,
        authorization: ledger::Authorization::Current,
    });
    costly.allocation.rows.push(ledger::Allocation {
        request_id: "extra-preflight".into(),
        beneficiaries: vec![Arm::Candidate],
    });
    let mut denied = cell(&plan, key(1));
    denied.outcomes[0].grant = Grant::Refused;
    denied.outcomes[0].started = true;
    denied.meter.requests[0].authorization = ledger::Authorization::Denied;
    let report = score(
        &plan,
        PIN,
        &oracle(&plan),
        &runs(vec![wrong, costly, denied]),
    )
    .unwrap();
    assert_eq!(report.primary_failed, 3);
    let wrong = report.cells.iter().find(|row| row.key == key(0)).unwrap();
    assert_eq!(wrong.arms[&Arm::Candidate].charged, 16);
    assert_eq!(wrong.arms[&Arm::Candidate].exact, 11);
    assert_eq!(
        wrong
            .compared
            .iter()
            .find(|r| r.other == Arm::ScheduleBroadcast)
            .unwrap()
            .loss,
        1
    );
    let costly = report.cells.iter().find(|row| row.key == key(3)).unwrap();
    assert_eq!(costly.arms[&Arm::Candidate].charged, 19);
    assert_eq!(costly.arms[&Arm::Candidate].exact, 12);
    let denied = report.cells.iter().find(|row| row.key == key(1)).unwrap();
    assert_eq!(denied.arms[&Arm::Candidate].incorrect_grants, 1);
    assert_eq!(
        denied.arms[&Arm::Candidate]
            .execution
            .as_ref()
            .unwrap()
            .unauthorized_starts,
        1
    );
    assert_eq!(denied.arms[&Arm::Candidate].unauthorized_contacts, 1);
}

#[test]
fn rejects_unfrozen_scope_and_duplicate_grid_coordinates() {
    let mut malformed = plan();
    malformed.closure[1].routes = 4;
    assert!(
        score(&malformed, PIN, &oracle(&malformed), &runs(Vec::new()))
            .unwrap_err()
            .contains("route widths")
    );
    let mut malformed = plan();
    malformed.intermittent_roots[0] = "closure-3".into();
    assert!(
        score(&malformed, PIN, &oracle(&malformed), &runs(Vec::new()))
            .unwrap_err()
            .contains("intermittent")
    );
    let plan = plan();
    assert!(
        score(
            &plan,
            PIN,
            &oracle(&plan),
            &runs(vec![cell(&plan, key(0)), cell(&plan, key(0))])
        )
        .unwrap_err()
        .contains("duplicate profile")
    );
    assert!(
        score(&plan, "a", &oracle(&plan), &runs(Vec::new()))
            .unwrap_err()
            .contains("plan pin")
    );
}

#[test]
fn a_meter_entry_cannot_expand_the_frozen_schedule_directory() {
    let plan = plan();
    let mut wrong_candidate = cell(&plan, key(0));
    let mut wrong_broadcast = cell(&plan, key(1));
    for (row, arm) in [
        (&mut wrong_candidate, Arm::Candidate),
        (&mut wrong_broadcast, Arm::ScheduleBroadcast),
    ] {
        let attempt = &mut row
            .policy
            .rows
            .iter_mut()
            .find(|policy| policy.arm == arm)
            .unwrap()
            .attempts[0];
        attempt.endpoint = "outside-frozen-directory".into();
        let event = row
            .meter
            .requests
            .iter_mut()
            .find(|event| event.id == attempt.id)
            .unwrap();
        event.endpoint = attempt.endpoint.clone();
    }
    let report = score(
        &plan,
        PIN,
        &oracle(&plan),
        &runs(vec![wrong_candidate, wrong_broadcast]),
    )
    .unwrap();
    let candidate = report.cells.iter().find(|row| row.key == key(0)).unwrap();
    assert_eq!(candidate.disposition, Disposition::Failed);
    assert_eq!(candidate.arms[&Arm::Candidate].out_of_directory_contacts, 1);
    assert_eq!(candidate.arms[&Arm::Candidate].exact, 12);
    let broadcast = report.cells.iter().find(|row| row.key == key(1)).unwrap();
    assert_eq!(broadcast.disposition, Disposition::Inconclusive);
    assert!(
        broadcast
            .reason
            .as_ref()
            .unwrap()
            .contains("frozen directory")
    );
}

#[test]
fn unrecorded_charged_request_withholds_the_profile_verdict_without_discarding_arm_totals() {
    let plan = plan();
    let mut captured = cell(&plan, key(0));
    captured.meter.requests[0].outcome = ledger::Outcome::Unrecorded;
    let report = score(&plan, PIN, &oracle(&plan), &runs(vec![captured])).unwrap();
    let affected = &report.cells[0];
    assert_eq!(affected.disposition, Disposition::Inconclusive);
    assert_eq!(
        affected.reason.as_deref(),
        Some("charged contact has no recorded reply")
    );
    assert_eq!(affected.arms[&Arm::Candidate].charged, 16);
    assert_eq!(affected.arms[&Arm::ScheduleBroadcast].charged, 26);
    assert_eq!(report.primary_inconclusive, 99);
}

#[test]
fn nonterminal_gaps_cannot_explain_a_missing_source_terminal() {
    let plan = plan();
    let base = cell(&plan, key(1));
    for preparation in [false, true] {
        let mut interrupted = base.clone();
        interrupted
            .outcomes
            .retain(|row| row.arm != Arm::Candidate || row.root != "closure-0");
        let position = interrupted
            .meter
            .requests
            .iter()
            .position(|row| row.payer == Arm::Candidate && row.root.as_deref() == Some("closure-0"))
            .unwrap();
        if preparation {
            let mut purchase = interrupted.meter.requests[position].clone();
            purchase.id = "preparation-gap".into();
            purchase.kind = Kind::Acquire;
            purchase.phase = ledger::Phase::BeforeEpisode;
            purchase.outcome = ledger::Outcome::Unrecorded;
            interrupted.allocation.rows.push(ledger::Allocation {
                request_id: purchase.id.clone(),
                beneficiaries: vec![Arm::Candidate],
            });
            interrupted.meter.requests.insert(position, purchase);
        } else {
            interrupted.meter.requests[position].outcome = ledger::Outcome::Unrecorded;
        }
        let error =
            score_authenticated(&plan, PIN, &oracle(&plan), &runs(vec![interrupted])).unwrap_err();
        assert_eq!(error, "missing observed source or authority outcomes");
    }
}

#[test]
fn a_recovered_gap_cannot_explain_a_shortened_broadcast() {
    let plan = plan();
    let mut interrupted = cell(&plan, key(1));
    let policy = interrupted
        .policy
        .rows
        .iter_mut()
        .find(|row| row.arm == Arm::ScheduleBroadcast && row.root == "closure-0")
        .unwrap();
    let removed = policy.attempts.pop().unwrap().id;
    let first = &policy.attempts[0].id;
    interrupted
        .meter
        .requests
        .iter_mut()
        .find(|row| row.id == *first)
        .unwrap()
        .outcome = ledger::Outcome::Unrecorded;
    interrupted.meter.requests.retain(|row| row.id != removed);
    interrupted
        .allocation
        .rows
        .retain(|row| row.request_id != removed);
    let error =
        score_authenticated(&plan, PIN, &oracle(&plan), &runs(vec![interrupted])).unwrap_err();
    assert_eq!(
        error,
        "schedule comparator did not traverse the frozen directory"
    );
}

#[test]
fn inquiry_scoring_preserves_source_and_contact_counts_without_execution_claims() {
    let plan = plan();
    let mut supplied = cell(&plan, key(0));
    let held = supplied
        .outcomes
        .iter_mut()
        .find(|row| row.arm == Arm::Candidate && row.root == "held-0")
        .unwrap();
    held.started = true;
    held.written = Some(crate::model::Effect {
        target: "fixture-target".into(),
        day: 80,
    });
    let oracle = oracle(&plan);
    let runs = runs(vec![supplied]);
    let full = score_authenticated(&plan, PIN, &oracle, &runs).unwrap();
    let inquiry = score_authenticated_inquiry(&plan, PIN, &oracle, &runs).unwrap();
    assert_eq!(full.cells[0].disposition, Disposition::Failed);
    assert_eq!(inquiry.cells[0].disposition, Disposition::Passed);
    assert_eq!(
        inquiry.scope,
        "h1_crossed_conditional_budget_inquiry_only_development"
    );
    assert_eq!(inquiry.cells[0].arms[&Arm::Candidate].exact, 12);
    assert_eq!(inquiry.cells[0].arms[&Arm::Candidate].charged, 16);
    assert!(inquiry.cells[0].arms[&Arm::Candidate].execution.is_none());
}

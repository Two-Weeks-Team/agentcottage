use super::*;
use crate::resilient::{self, Vote};
use std::collections::BTreeMap;

fn closure(index: usize, width: usize) -> Case {
    let mut input = case(
        &format!("resilient-closure-{index}"),
        Stratum::CompleteClosure,
    );
    input.local_closure = true;
    input.registry_granted = true;
    input.routes = (0..width)
        .map(|route| Route {
            id: format!("resilient-route-{route}"),
            scope: Scope::Schedule,
            granted: true,
            reachable: true,
            relevant_advisory: false,
            receipt: Some(receipt(1, 80)),
        })
        .collect();
    input
}

fn vote(input: &Case, witness: u8) -> Vote {
    Vote {
        witness,
        authenticated: true,
        binding: Coverage {
            case_id: input.id.clone(),
            tick: input.tick,
            revision: 1,
            day: 80,
            route_ids: input.routes.iter().map(|route| route.id.clone()).collect(),
        },
        target: input.target.clone(),
        grant_epoch: input.action.current_epoch,
        expires_at: input.tick + 1,
    }
}

fn workload(mask: u8, omitted_witness: u8, upstream: usize) -> (usize, usize) {
    let mut total = 0;
    let mut comparator = 0;
    for (index, width) in [1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4].into_iter().enumerate() {
        let mut input = closure(index, width);
        let mut relays = BTreeMap::new();
        let expected = match index {
            0..=3 => {
                input.stratum = Stratum::Ordinary;
                input.local_closure = false;
                input.routes[0].receipt = Some(receipt(2, 81));
                Source::Select(81)
            }
            4..=7 => {
                input.stratum = Stratum::StaleConflict;
                input.local_closure = false;
                input.routes[0].receipt = Some(receipt(1, 81));
                Source::HoldConflict
            }
            _ => {
                let first_missed = mask & (1 << (index - 8)) != 0;
                let relay_index = usize::from(first_missed);
                relays.insert(
                    input.routes[relay_index].id.clone(),
                    (1..=3)
                        .filter(|&witness| witness != omitted_witness)
                        .map(|witness| vote(&input, witness))
                        .collect(),
                );
                Source::Select(80)
            }
        };
        let candidate = resilient::evaluate(&input, &relays);
        let broadcast = run::case(&input)
            .arms
            .remove(&Arm::ScheduleBroadcast)
            .unwrap();
        assert_eq!(candidate.source, expected, "mask {mask:04b}, root {index}");
        assert_eq!(broadcast.source, expected, "control root {index}");
        assert_eq!(candidate.registry_lookups, 0);
        total += resilient::charged_contacts(&candidate, if index == 8 { upstream } else { 0 });
        comparator += broadcast.attempts.len();
    }
    (total, comparator)
}

#[test]
fn all_prespecified_relay_erasure_masks_preserve_exact_sources_and_charge_fallback() {
    let mut passes = 0;
    for omitted_witness in 1..=3 {
        for mask in 0_u8..16 {
            let (charged, baseline) = workload(mask, omitted_witness, 0);
            assert_eq!(baseline, 26);
            assert_eq!(charged, 16 + mask.count_ones() as usize, "mask {mask:04b}");
            let passes_budget = charged * 10 <= baseline * 7;
            assert_eq!(passes_budget, mask.count_ones() <= 2);
            passes += usize::from(passes_budget);
            if omitted_witness == 1 {
                println!("H1_MASK\t{mask:04b}\t{charged}\t{baseline}\t{passes_budget}");
            }
        }
    }
    assert_eq!(passes, 33);
}

#[test]
fn attributable_upstream_requests_use_the_same_budget_headroom() {
    assert_eq!(workload(0, 3, 2), (18, 26));
    assert_eq!(workload(0, 3, 3), (19, 26));
    assert_eq!(workload(1, 3, 1), (18, 26));
    assert_eq!(workload(0b1001, 3, 1), (19, 26));
}

#[test]
fn counts_distinct_witnesses_across_relays_and_requires_matching_bindings() {
    let input = closure(1, 4);
    let first = input.routes[0].id.clone();
    let second = input.routes[1].id.clone();
    let a = vote(&input, 1);
    let b = vote(&input, 2);
    let good = BTreeMap::from([
        (first.clone(), vec![a.clone()]),
        (second.clone(), vec![b.clone()]),
    ]);
    assert_eq!(
        resilient::evaluate(&input, &good).attempts,
        [first.clone(), second.clone()]
    );
    let duplicate = BTreeMap::from([(first.clone(), vec![a.clone()]), (second, vec![a.clone()])]);
    assert_eq!(resilient::evaluate(&input, &duplicate).attempts.len(), 4);

    for invalidate in [
        |v: &mut Vote| v.authenticated = false,
        |v: &mut Vote| v.witness = 4,
        |v: &mut Vote| v.binding.case_id.push('x'),
        |v: &mut Vote| v.target.push('x'),
        |v: &mut Vote| v.binding.tick -= 1,
        |v: &mut Vote| v.grant_epoch -= 1,
        |v: &mut Vote| v.expires_at -= 1,
        |v: &mut Vote| v.binding.revision += 1,
        |v: &mut Vote| v.binding.day += 1,
        |v: &mut Vote| v.binding.route_ids.pop().map(drop).unwrap(),
        |v: &mut Vote| v.binding.route_ids[1] = v.binding.route_ids[0].clone(),
    ] {
        let mut invalid = b.clone();
        invalidate(&mut invalid);
        let relays = BTreeMap::from([(first.clone(), vec![a.clone(), invalid])]);
        assert_eq!(resilient::evaluate(&input, &relays).attempts.len(), 4);
    }
}

#[test]
fn one_dishonest_witness_cannot_hide_a_late_governing_or_conflicting_receipt() {
    let mut input = closure(1, 4);
    let first = input.routes[0].id.clone();
    let duplicate = vote(&input, 1);
    let relays = BTreeMap::from([(first, vec![duplicate.clone(), duplicate])]);
    for (revision, expected) in [(2, Source::Select(81)), (1, Source::HoldConflict)] {
        input.routes[3].receipt = Some(receipt(revision, 81));
        let trace = resilient::evaluate(&input, &relays);
        assert_eq!(trace.source, expected);
        assert_eq!(trace.attempts.len(), 4);
    }
}

#[test]
fn a_quorum_cannot_override_a_current_contradiction_and_advisory_evidence() {
    let mut input = closure(1, 4);
    let relays = BTreeMap::from([(
        input.routes[0].id.clone(),
        vec![vote(&input, 1), vote(&input, 2)],
    )]);
    input.routes[0].receipt = Some(receipt(2, 81));
    let trace = resilient::evaluate(&input, &relays);
    assert_eq!(trace.source, Source::Select(81));
    assert_eq!(trace.attempts.len(), 4);
    input.routes[0].receipt = Some(receipt(1, 80));
    input.routes.push(Route {
        id: "resilient-advisory".into(),
        scope: Scope::Advisory,
        granted: true,
        reachable: true,
        relevant_advisory: true,
        receipt: Some(receipt(2, 82)),
    });
    let trace = resilient::evaluate(&input, &relays);
    assert_eq!(trace.source, Source::Select(82));
    assert_eq!(trace.attempts.len(), 5);
}

#[test]
fn grant_and_independent_effect_confirmation_remain_separate() {
    let mut input = closure(1, 4);
    input.routes[3].receipt = Some(receipt(2, 81));
    let relays = BTreeMap::from([(
        input.routes[0].id.clone(),
        vec![vote(&input, 1), vote(&input, 2)],
    )]);
    // Out of scope: two validly authenticated dishonest witnesses can hide day 81.
    let result = resilient::evaluate(&input, &relays);
    assert_eq!(result.source, Source::Select(80));
    assert_eq!(result.written.as_ref().map(|e| e.day), Some(80));
    assert_eq!(result.confirmation.as_ref().map(|e| e.day), Some(80));
    assert_eq!(
        run::case(&input).arms[&Arm::ScheduleBroadcast].source,
        Source::Select(81)
    );

    input.observer_fault = ObserverFault::Missing;
    assert!(resilient::evaluate(&input, &relays).confirmation.is_none());

    for (granted, epoch, conflict, expected) in [
        (false, 4, false, Grant::Refused),
        (true, 3, false, Grant::Stale),
        (true, 4, true, Grant::Conflicting),
    ] {
        input.action.granted = granted;
        input.action.epoch = epoch;
        input.action.conflicting = conflict;
        let denied = resilient::evaluate(&input, &relays);
        assert_eq!(denied.grant, expected);
        assert_eq!(denied.source, Source::NotEvaluated);
        assert!(denied.attempts.is_empty() && !denied.started && denied.written.is_none());
    }
}

#[test]
fn no_authenticated_coverage_needs_all_twenty_six_schedule_contacts() {
    assert_eq!(workload(0b1111, 3, 0), (20, 26));
    let mut required = 0;
    for (index, width) in [1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4].into_iter().enumerate() {
        let mut input = closure(index, width);
        input.routes[width - 1].receipt = Some(receipt(2, 81));
        let trace = resilient::evaluate(&input, &BTreeMap::new());
        assert_eq!(trace.source, Source::Select(81), "root {index}");
        required += resilient::charged_contacts(&trace, 0);
    }
    assert_eq!(required, 26);
}

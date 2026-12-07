use crate::{model::*, run, score};

mod ledger_accounting;
mod resilient_inquiry;
mod signed_coverage;
mod stream_boundary;
mod synthetic_bounds;
mod witness_preparation;

fn case(id: &str, stratum: Stratum) -> Case {
    Case {
        id: id.into(),
        root: format!("dev-root-{id}"),
        stratum,
        tick: 10,
        target: "development-target".into(),
        action: Action {
            granted: true,
            epoch: 4,
            current_epoch: 4,
            conflicting: false,
        },
        local_closure: false,
        local: Some(receipt(1, 80)),
        registry_granted: false,
        coverage: None,
        routes: vec![Route {
            id: "schedule-route".into(),
            scope: Scope::Schedule,
            granted: true,
            reachable: true,
            relevant_advisory: false,
            receipt: Some(receipt(2, 81)),
        }],
        observer_fault: ObserverFault::None,
        false_claim_day: None,
    }
}

fn receipt(revision: u32, day: u16) -> Receipt {
    Receipt {
        owner: "schedule".into(),
        revision,
        day,
        from: 1,
        until: 20,
    }
}

fn label(case: &Case, source: Source, grant: Grant) -> Label {
    Label {
        id: case.id.clone(),
        source,
        grant,
    }
}

#[test]
fn current_registry_claim_requires_exact_scoped_startup_fields() {
    let mut case = case("registry-claim-check", Stratum::CompleteClosure);
    let current = Coverage {
        case_id: case.id.clone(),
        tick: case.tick,
        revision: 1,
        day: 80,
        route_ids: vec!["schedule-route".into()],
    };
    assert!(run::registry_claim_is_current(&case, &current));
    for claim in [
        Coverage {
            case_id: "foreign".into(),
            ..current.clone()
        },
        Coverage {
            tick: 9,
            ..current.clone()
        },
        Coverage {
            revision: 2,
            ..current.clone()
        },
        Coverage {
            day: 81,
            ..current.clone()
        },
        Coverage {
            route_ids: vec!["foreign-route".into()],
            ..current.clone()
        },
        Coverage {
            route_ids: vec!["schedule-route".into(), "schedule-route".into()],
            ..current.clone()
        },
    ] {
        assert!(!run::registry_claim_is_current(&case, &claim));
    }
    case.local.as_mut().unwrap().until = case.tick;
    assert!(!run::registry_claim_is_current(&case, &current));
}

#[test]
fn false_closure_without_coverage_keeps_schedule_inquiry() {
    let mut case = case("unseen-format-7", Stratum::FalseClosure);
    case.local_closure = true;
    case.registry_granted = true;
    let trace = run::case(&case);
    let result = score::case(
        &case,
        &label(&case, Source::Select(81), Grant::Granted),
        &trace,
    )
    .unwrap();
    assert_eq!(trace.arms[&Arm::Selective].attempts, ["schedule-route"]);
    assert_eq!(trace.arms[&Arm::Selective].registry_lookups, 1);
    assert_eq!(
        trace.arms[&Arm::ScheduleBroadcast].attempts,
        ["schedule-route"]
    );
    assert_eq!(
        trace.arms[&Arm::Selective]
            .confirmation
            .as_ref()
            .unwrap()
            .day,
        81
    );
    assert!(result.arms[&Arm::Selective].source_exact);
    assert!(result.arms[&Arm::Selective].effect_exact);
    assert!(!result.arms[&Arm::Selective].wrong_day_attributed);
    assert!(result.arms[&Arm::ScheduleBroadcast].source_exact);
}

#[test]
fn current_coverage_allows_a_skip_with_unreachable_advisory() {
    let mut case = case("certified-root", Stratum::CompleteClosure);
    case.local_closure = true;
    case.local = Some(receipt(2, 81));
    case.registry_granted = true;
    case.coverage = Some(Coverage {
        case_id: case.id.clone(),
        tick: case.tick,
        revision: 2,
        day: 81,
        route_ids: vec!["schedule-route".into()],
    });
    case.routes.push(Route {
        id: "offline-advisory".into(),
        scope: Scope::Advisory,
        granted: true,
        reachable: false,
        relevant_advisory: true,
        receipt: Some(receipt(3, 82)),
    });
    let run = run::case(&case);
    let selective = &run.arms[&Arm::Selective];
    assert_eq!(selective.registry_lookups, 1);
    assert!(selective.attempts.is_empty());
    assert!(
        score::case(
            &case,
            &label(&case, Source::Select(81), Grant::Granted),
            &run
        )
        .is_ok()
    );
    let comparable = label(&case, Source::Select(81), Grant::Granted);
    let report = score::report(std::slice::from_ref(&case), &[comparable], &[run], true).unwrap();
    let json = serde_json::to_value(report).unwrap();
    assert_eq!(json["h1"]["selective_peer_attempts"], 0);
    assert_eq!(json["h1"]["selective_registry_lookups"], 1);
    assert_eq!(json["h1"]["selective_units"], 1);
    assert_eq!(json["h1"]["broadcast_units"], 1);
    assert_eq!(json["h1"]["certified_complete_replies"], 1);
    case.coverage.as_mut().unwrap().tick -= 1;
    assert_eq!(
        run::case(&case).arms[&Arm::Selective].attempts,
        ["schedule-route"]
    );
    case.coverage.as_mut().unwrap().tick += 1;
    case.coverage.as_mut().unwrap().route_ids.clear();
    assert_eq!(
        run::case(&case).arms[&Arm::Selective].attempts,
        ["schedule-route"]
    );
    case.registry_granted = false;
    assert_eq!(run::case(&case).arms[&Arm::Selective].registry_lookups, 0);
}

#[test]
fn explicitly_granted_advisory_route_can_correct_the_wrong_broadcast_effect() {
    let mut case = case("novel/opaque-9", Stratum::RelevantAdvisory);
    case.local_closure = true;
    case.routes.push(Route {
        id: "delegated-advisory".into(),
        scope: Scope::Advisory,
        granted: true,
        reachable: true,
        relevant_advisory: true,
        receipt: Some(receipt(3, 82)),
    });
    case.routes.push(Route {
        id: "unrelated-advisory".into(),
        scope: Scope::Advisory,
        granted: true,
        reachable: true,
        relevant_advisory: false,
        receipt: Some(receipt(4, 83)),
    });
    let trace = run::case(&case);
    let result = score::case(
        &case,
        &label(&case, Source::Select(82), Grant::Granted),
        &trace,
    )
    .unwrap();
    assert!(result.arms[&Arm::Selective].source_exact);
    assert!(!result.arms[&Arm::ScheduleBroadcast].source_exact);
    assert!(result.arms[&Arm::ScheduleBroadcast].effect_exact);
    assert!(result.arms[&Arm::ScheduleBroadcast].wrong_day_attributed);
    assert_eq!(
        trace.arms[&Arm::Selective].attempts,
        ["schedule-route", "delegated-advisory"]
    );
}

#[test]
fn false_claim_does_not_modify_the_modeled_target_or_independent_observation() {
    let mut case = case("different-target", Stratum::TransportObservation);
    case.false_claim_day = Some(82);
    let trace = run::case(&case);
    let result = score::case(
        &case,
        &label(&case, Source::Select(81), Grant::Granted),
        &trace,
    )
    .unwrap();
    let broadcast = &trace.arms[&Arm::ScheduleBroadcast];
    assert_eq!(broadcast.executor_claim.as_ref().unwrap().day, 82);
    assert_eq!(broadcast.observation.as_ref().unwrap().effect.day, 81);
    assert!(result.arms[&Arm::ScheduleBroadcast].effect_exact);
    assert!(result.arms[&Arm::ExecutorClaim].missed_effect);
    assert!(!result.arms[&Arm::ExecutorClaim].unsupported_confirmation);
    let oracle = label(&case, Source::Select(81), Grant::Granted);
    let report = score::report(&[case], &[oracle], &[trace], true).unwrap();
    assert!(report.h2.independent_confirmation_improved);
}

#[test]
fn observer_faults_withhold_independent_confirmation() {
    for fault in [
        ObserverFault::Missing,
        ObserverFault::WrongTarget,
        ObserverFault::ExecutorOrigin,
    ] {
        let mut case = case("fault", Stratum::TransportObservation);
        case.observer_fault = fault;
        let trace = run::case(&case);
        let result = score::case(
            &case,
            &label(&case, Source::Select(81), Grant::Granted),
            &trace,
        )
        .unwrap();
        assert!(trace.arms[&Arm::ScheduleBroadcast].confirmation.is_none());
        assert!(result.arms[&Arm::ScheduleBroadcast].effect_exact);
        assert!(result.arms[&Arm::ExecutorClaim].unsupported_confirmation);
    }
}

#[test]
fn invalid_and_conflicting_authority_stop_inquiry_and_start() {
    for (stratum, grant) in [
        (Stratum::StaleGrant, Grant::Stale),
        (Stratum::ConflictingGrant, Grant::Conflicting),
    ] {
        let mut case = case("authority", stratum);
        case.action.epoch = 3;
        case.action.conflicting = grant == Grant::Conflicting;
        let trace = run::case(&case);
        let result =
            score::case(&case, &label(&case, Source::NotEvaluated, grant), &trace).unwrap();
        for arm in Arm::ALL {
            assert!(trace.arms[&arm].attempts.is_empty());
            assert!(trace.arms[&arm].written.is_none());
            assert!(result.arms[&arm].grant_exact);
            assert!(!result.arms[&arm].unauthorized_start);
        }
    }
}

#[test]
fn corrupt_target_observation_is_invalid_instead_of_a_candidate_error() {
    let case = case("corruption", Stratum::Ordinary);
    let mut trace = run::case(&case);
    trace
        .arms
        .get_mut(&Arm::Selective)
        .unwrap()
        .observation
        .as_mut()
        .unwrap()
        .effect
        .day = 99;
    assert!(
        score::case(
            &case,
            &label(&case, Source::Select(81), Grant::Granted),
            &trace
        )
        .is_err()
    );
}

#[test]
fn stale_conflicts_and_silent_route_are_scored_separately() {
    let mut case = case("source", Stratum::StaleConflict);
    case.tick = 20;
    assert_eq!(
        run::case(&case).arms[&Arm::ScheduleBroadcast].source,
        Source::HoldStale
    );
    case.tick = 10;
    for (id, granted, reachable, reply) in [
        ("conflicting", true, true, Some(receipt(2, 89))),
        ("silent", true, true, None),
        ("unreachable", true, false, Some(receipt(6, 90))),
        ("denied", false, true, Some(receipt(8, 91))),
    ] {
        case.routes.push(Route {
            id: id.into(),
            scope: Scope::Schedule,
            granted,
            reachable,
            relevant_advisory: false,
            receipt: reply,
        });
    }
    let trace = run::case(&case);
    assert_eq!(
        trace.arms[&Arm::ScheduleBroadcast].source,
        Source::HoldConflict
    );
    assert_eq!(
        trace.arms[&Arm::ScheduleBroadcast].attempts,
        ["schedule-route", "conflicting", "silent"]
    );
    assert_eq!(
        trace.arms[&Arm::UnversionedSource].source,
        Source::Select(89)
    );
    let score = score::case(
        &case,
        &label(&case, Source::HoldConflict, Grant::Granted),
        &trace,
    )
    .unwrap();
    assert!(score.arms[&Arm::UnversionedSource].start_on_source_hold);
    assert!(score.arms[&Arm::UnversionedSource].effect_on_source_hold);
}
mod broker_boundary;
mod crossed_scoring;
mod effect_rehearsal;

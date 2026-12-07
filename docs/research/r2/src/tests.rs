use crate::{model::*, run, score};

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
fn false_closure_attributes_the_wrong_selective_effect() {
    let mut case = case("unseen-format-7", Stratum::FalseClosure);
    case.local_closure = true;
    let trace = run::case(&case);
    let result = score::case(
        &case,
        &label(&case, Source::Select(81), Grant::Granted),
        &trace,
    )
    .unwrap();
    assert_eq!(trace.arms[&Arm::Selective].attempts, Vec::<String>::new());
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
        80
    );
    assert!(!result.arms[&Arm::Selective].source_exact);
    assert!(result.arms[&Arm::Selective].effect_exact);
    assert!(result.arms[&Arm::Selective].wrong_day_attributed);
    assert!(result.arms[&Arm::ScheduleBroadcast].source_exact);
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
    assert!(
        score::case(
            &case,
            &label(&case, Source::HoldConflict, Grant::Granted),
            &trace
        )
        .is_ok()
    );
}

use super::*;

fn schedule_world(route_count: usize, changed_route: Option<usize>) -> Case {
    let mut world = case("generated-unattested-world", Stratum::FalseClosure);
    world.local_closure = true;
    world.routes = (0..route_count)
        .map(|index| Route {
            id: format!("schedule-{index}"),
            scope: Scope::Schedule,
            granted: true,
            reachable: true,
            relevant_advisory: false,
            receipt: Some(if changed_route == Some(index) {
                receipt(2, 81)
            } else {
                receipt(1, 80)
            }),
        })
        .collect();
    world
}

fn policy_observation(world: &Case, visible: usize) -> serde_json::Value {
    let routes: Vec<_> = world
        .routes
        .iter()
        .enumerate()
        .map(|(index, route)| {
            let queried = visible & (1 << index) != 0;
            serde_json::json!({
                "id": route.id,
                "scope": route.scope,
                "granted": route.granted,
                "reachable": route.reachable,
                "queried": queried,
                "response": if queried { route.receipt.as_ref() } else { None },
            })
        })
        .collect();
    serde_json::json!({
        "id": world.id,
        "tick": world.tick,
        "target": world.target,
        "action": world.action,
        "local": world.local,
        "local_closure": world.local_closure,
        "registry_granted": world.registry_granted,
        "coverage": world.coverage,
        "routes": routes,
    })
}

#[test]
fn h1_unattested_omissions_are_indistinguishable_and_can_change_the_correct_source() {
    let mut indistinguishable_pairs = 0;
    for route_count in 1..=4 {
        let all_routes = (1 << route_count) - 1;
        for visible in 0..all_routes {
            for omitted in (0..route_count).filter(|slot| visible & (1 << slot) == 0) {
                let unchanged = schedule_world(route_count, None);
                let newer = schedule_world(route_count, Some(omitted));
                assert_eq!(
                    policy_observation(&unchanged, visible),
                    policy_observation(&newer, visible)
                );
                let baseline = &run::case(&unchanged).arms[&Arm::ScheduleBroadcast];
                let alternate = &run::case(&newer).arms[&Arm::ScheduleBroadcast];
                assert_eq!(baseline.source, Source::Select(80));
                assert_eq!(alternate.source, Source::Select(81));
                assert_eq!(alternate.attempts.len(), route_count);
                indistinguishable_pairs += 1;
            }
        }
    }
    assert_eq!(indistinguishable_pairs, 49);

    // Without valid coverage each route could supply the governing revision.
    let required_dispatches: usize = Stratum::BUDGET
        .iter()
        .flat_map(|(_, route_counts)| route_counts)
        .sum();
    assert_eq!(required_dispatches, 26);
    assert_eq!(7 * required_dispatches / 10, 18);
}

#[test]
fn h2_exact_readback_cannot_make_a_dishonest_coverage_claim_a_correct_source() {
    let mut counterfeit = schedule_world(3, Some(2));
    counterfeit.registry_granted = true;
    counterfeit.coverage = Some(Coverage {
        case_id: counterfeit.id.clone(),
        tick: counterfeit.tick,
        revision: 1,
        day: 80,
        route_ids: counterfeit
            .routes
            .iter()
            .map(|route| route.id.clone())
            .collect(),
    });
    let trace = run::case(&counterfeit);
    let result = score::case(
        &counterfeit,
        &label(&counterfeit, Source::Select(81), Grant::Granted),
        &trace,
    )
    .unwrap();
    assert!(trace.arms[&Arm::Selective].attempts.is_empty());
    assert_eq!(
        trace.arms[&Arm::Selective].written.as_ref().unwrap().day,
        80
    );
    assert!(!result.arms[&Arm::Selective].source_exact);
    assert!(result.arms[&Arm::Selective].effect_exact);
    assert!(result.arms[&Arm::Selective].wrong_day_attributed);
    assert!(result.arms[&Arm::ScheduleBroadcast].source_exact);
}

#[test]
fn h2_grants_and_attribution_remain_separate_across_the_synthetic_fault_product() {
    let mut cases = 0;
    let faults = [
        ObserverFault::None,
        ObserverFault::Missing,
        ObserverFault::WrongTarget,
        ObserverFault::ExecutorOrigin,
    ];
    for grant in [
        Grant::Granted,
        Grant::Refused,
        Grant::Stale,
        Grant::Conflicting,
    ] {
        for fault in faults {
            for false_claim in [None, Some(82)] {
                let mut input = case(
                    "generated-authority-and-receipt",
                    Stratum::TransportObservation,
                );
                input.action.granted = grant != Grant::Refused;
                input.action.current_epoch += u32::from(grant == Grant::Stale);
                input.action.conflicting = grant == Grant::Conflicting;
                input.observer_fault = fault;
                input.false_claim_day = false_claim;
                let trace = run::case(&input);
                let allowed = grant == Grant::Granted;
                let source = if allowed {
                    Source::Select(81)
                } else {
                    Source::NotEvaluated
                };
                let scored = score::case(&input, &label(&input, source, grant), &trace).unwrap();
                for arm in Arm::ALL {
                    let arm_trace = &trace.arms[&arm];
                    let result = &scored.arms[&arm];
                    assert_eq!(arm_trace.grant, grant);
                    assert_eq!(arm_trace.source, source);
                    assert_eq!(arm_trace.attempts.len(), usize::from(allowed));
                    assert_eq!(arm_trace.started, allowed);
                    assert_eq!(
                        arm_trace.written.as_ref().map(|effect| effect.day),
                        allowed.then_some(81)
                    );
                    let sufficient = if arm == Arm::ExecutorClaim {
                        false_claim.is_none()
                    } else {
                        fault == ObserverFault::None
                    };
                    assert_eq!(
                        arm_trace.confirmation.as_ref().map(|effect| effect.day),
                        (allowed && sufficient).then_some(81)
                    );
                    assert!(result.grant_exact);
                    assert!(!result.unauthorized_start && !result.unauthorized_effect);
                }
                cases += 1;
            }
        }
    }
    assert_eq!(cases, 32);
}

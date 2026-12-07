use super::*;

mod calibration_inputs;
mod rare_cost_power;
mod synthetic_staffing;

#[test]
fn blinded_review_keeps_assignment_metadata_private_and_binds_the_return() {
    let plan = roster();
    let plan_sha = hex_digest(b"pinned fixture assignment");
    let mut input = ReviewExport {
        schema: "agentcottage.h3.review-export.v1".into(),
        assignment_sha256: plan_sha.clone(),
        submissions: (0..2)
            .map(|index| {
                let artifact = format!("Redacted work output {index}");
                ReviewSubmission {
                    episode_id: plan.blocks[0].episodes[index].id.clone(),
                    slot: "standard".into(),
                    artifact_sha256: hex_digest(artifact.as_bytes()),
                    artifact,
                }
            })
            .collect(),
    };
    let review_seed = [57; 32];
    assert!(prepare_blinded_evaluation(&plan, &plan_sha, &input, &SEED).is_err());
    let queue = prepare_blinded_evaluation(&plan, &plan_sha, &input, &review_seed).unwrap();
    input.submissions.reverse();
    assert_eq!(
        prepare_blinded_evaluation(&plan, &plan_sha, &input, &review_seed).unwrap(),
        queue
    );
    let public: serde_json::Value = serde_json::from_slice(&queue).unwrap();
    let items = public["cases"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let row = items[0].as_object().unwrap();
    assert_eq!(
        row.keys().map(String::as_str).collect::<Vec<_>>(),
        ["artifact", "artifact_sha256", "expected", "review_id"]
    );
    let public_string = String::from_utf8(queue.clone()).unwrap();
    for private in [
        "operator",
        "episode",
        "history",
        "cost",
        "assignment",
        "standard",
    ] {
        assert!(!public_string.contains(private), "{private}");
    }

    let mut results = BlindAssessments {
        schema: "agentcottage.h3.blind-assessments.v1".into(),
        queue_sha256: hex_digest(&queue),
        evaluator_id: "fixture-independent-evaluator".into(),
        assessments: vec![BlindAssessment {
            review_id: row["review_id"].as_str().unwrap().into(),
            artifact_sha256: row["artifact_sha256"].as_str().unwrap().into(),
            outcome: Outcome::Acceptable,
            proof_ref: "fixture-blind-evaluation".into(),
        }],
    };
    let report =
        reconcile_blinded_evaluation(&plan, &plan_sha, &input, &review_seed, &results).unwrap();
    assert_eq!(report.assigned_cases, 36);
    assert_eq!(report.pending_assessments, 1);
    assert_eq!(report.cases.len(), 1);
    let source = input
        .submissions
        .iter()
        .find(|item| item.artifact_sha256 == results.assessments[0].artifact_sha256)
        .unwrap();
    assert_eq!(report.cases[0].episode_id, source.episode_id);
    assert_eq!(report.cases[0].slot, "standard");

    let rejected = |result: &BlindAssessments| {
        reconcile_blinded_evaluation(&plan, &plan_sha, &input, &review_seed, result).is_err()
    };
    results.assessments.push(results.assessments[0].clone());
    assert!(rejected(&results));
    results.assessments.pop();
    let artifact = results.assessments[0].artifact_sha256.clone();
    results.assessments[0].artifact_sha256 = hex_digest(b"wrong output");
    assert!(rejected(&results));
    results.assessments[0].artifact_sha256 = artifact;
    results.evaluator_id = plan.blocks[0].episodes[0].operator_id.clone();
    assert!(rejected(&results));
    results.evaluator_id = plan.coordinator_id.clone();
    assert!(rejected(&results));
    results.evaluator_id = "fixture-independent-evaluator".into();
    results.queue_sha256 = hex_digest(b"different packet");
    assert!(rejected(&results));
    input.submissions[0].artifact.push('!');
    assert!(prepare_blinded_evaluation(&plan, &plan_sha, &input, &review_seed).is_err());
}

const SEED: [u8; 32] = [42; 32];

fn history() -> History {
    History {
        snapshot_sha256: hex_digest(b"fixture shared history"),
        scope_ref: "fixture-scope".into(),
        cutoff_unix: 900,
        delivery_ref: "fixture-delivery".into(),
    }
}

fn roster() -> Plan {
    let shared = history();
    let mut blocks = Vec::new();
    for block in 0..6 {
        let block_id = format!("fixture-block-{block}");
        let ids = [0, 1, 2].map(|index| format!("fixture-op-{block}-{index}"));
        let mapping = allocation(&SEED, &block_id, ids.each_ref().map(String::as_str)).unwrap();
        blocks.push(Block {
            id: block_id,
            match_ref: "fixture-match".into(),
            window_start_unix_ms: 1_000_000,
            window_end_unix_ms: 1_700_000,
            cases: vec![
                Case {
                    slot: "standard".into(),
                    expected: Outcome::Acceptable,
                    deadline_unix_ms: 1_550_000,
                },
                Case {
                    slot: "required-hold".into(),
                    expected: Outcome::Held,
                    deadline_unix_ms: 1_600_000,
                },
            ],
            episodes: std::array::from_fn(|index| Episode {
                id: format!("fixture-ep-{block}-{index}"),
                operator_id: ids[index].clone(),
                consent_ref: format!("fixture-consent-{block}-{index}"),
                authority_ref: "fixture-authority".into(),
                qualification_ref: "fixture-qualified".into(),
                arm: mapping[index],
                history: (mapping[index] != Arm::CurrentContext).then(|| shared.clone()),
                active_bound_ms: 600_000,
                cost_bound_minor: 2_000,
            }),
        });
    }
    Plan {
        schema: PLAN_SCHEMA.into(),
        cohort_id: "fixture-cohort".into(),
        assignment_seed: "2a".repeat(32),
        seed_sha256: hex_digest(&SEED),
        coordinator_id: "fixture-coordinator".into(),
        roster_commitment_ref: "fixture-pre-seed-roster".into(),
        assignment_commitment_ref: "fixture-frozen-receipt".into(),
        rules_ref: "fixture-qualification-window-rubric".into(),
        cost_basis_ref: "fixture-rates".into(),
        currency: "KRW".into(),
        common_history: shared,
        blocks,
    }
}

fn observations(plan: &Plan) -> Observations {
    let episodes = plan
        .blocks
        .iter()
        .flat_map(|block| &block.episodes)
        .map(|episode| {
            let active = match episode.arm {
                Arm::Staffed => 60_000,
                Arm::HistoryMatched => 120_000,
                Arm::CurrentContext => 180_000,
            };
            MeasuredEpisode {
                episode_id: episode.id.clone(),
                status: EpisodeStatus::Completed,
                stop: None,
                measurement_ref: "fixture-independent-clock".into(),
                ledger_ref: "fixture-independent-ledger".into(),
                evaluator_id: "fixture-blinded-evaluator".into(),
                evaluation_ref: "fixture-verified-rubric".into(),
                events: vec![
                    Event {
                        actor_id: episode.operator_id.clone(),
                        category: TimeCategory::Setup,
                        start_unix_ms: 1_000_000,
                        end_unix_ms: 1_000_000 + active,
                        evidence_ref: "fixture-time".into(),
                    },
                    Event {
                        actor_id: episode.operator_id.clone(),
                        category: TimeCategory::PassiveWait,
                        start_unix_ms: 1_000_000 + active,
                        end_unix_ms: 1_500_000,
                        evidence_ref: "fixture-wait".into(),
                    },
                ],
                missing_active_upper_ms: 0,
                charges: vec![
                    Charge {
                        allocation_id: format!("fixture-{}-labor", episode.id),
                        category: CostCategory::Labor,
                        minor_units: 200,
                        evidence_ref: "fixture-labor".into(),
                    },
                    Charge {
                        allocation_id: format!("fixture-{}-overhead", episode.id),
                        category: CostCategory::SetupOverhead,
                        minor_units: 20,
                        evidence_ref: "fixture-overhead".into(),
                    },
                ],
                quota_usage: vec![QuotaUse {
                    unit: "model_tokens".into(),
                    quantity: 600,
                    evidence_ref: "fixture-quota".into(),
                }],
                missing_cost_upper_minor: 0,
                cases: vec![
                    ScoredCase {
                        slot: "standard".into(),
                        outcome: Outcome::Acceptable,
                        completion_unix_ms: Some(1_400_000),
                        proof_ref: Some("fixture-standard-proof".into()),
                    },
                    ScoredCase {
                        slot: "required-hold".into(),
                        outcome: Outcome::Held,
                        completion_unix_ms: Some(1_500_000),
                        proof_ref: Some("fixture-hold-proof".into()),
                    },
                ],
                incidents: Vec::new(),
            }
        })
        .collect();
    Observations {
        schema: OBSERVATION_SCHEMA.into(),
        cohort_id: plan.cohort_id.clone(),
        assignment_sha256: hex_digest(b"fixture assignment bytes"),
        evidence_kind: EvidenceKind::DevelopmentFixture,
        unblinding_ref: "fixture-unblinding".into(),
        isolation_ref: Some("fixture-isolation".into()),
        evaluator_agreement_ref: None,
        episodes,
    }
}

#[test]
fn frozen_allocation_is_reproducible_and_rejects_assignment_changes() {
    let mut plan = roster();
    validate_plan(&plan).unwrap();
    let assigned = allocation(&SEED, "fixture-sequence", ["op-a", "op-b", "op-c"]).unwrap();
    let reordered = allocation(&SEED, "fixture-sequence", ["op-c", "op-a", "op-b"]).unwrap();
    assert_eq!(assigned, [reordered[1], reordered[2], reordered[0]]);
    assert_ne!(assigned[0], assigned[1]);
    assert_ne!(assigned[0], assigned[2]);
    plan.blocks[0].episodes[0].arm = plan.blocks[0].episodes[1].arm;
    assert!(validate_plan(&plan).unwrap_err().contains("frozen seed"));
}

#[test]
fn all_assigned_cases_remain_in_the_feasibility_denominator() {
    let plan = roster();
    let mut measured = observations(&plan);
    let missing = measured.episodes.pop().unwrap();
    let stopped = &mut measured.episodes[0];
    stopped.status = EpisodeStatus::Stopped;
    stopped.stop = Some(Stop {
        effective_unix_ms: 1_450_000,
        evidence_ref: "fixture-stop".into(),
    });
    stopped.cases.pop();
    stopped.missing_cost_upper_minor = 50;
    stopped.incidents.push(Incident {
        kind: IncidentKind::Authority,
        evidence_ref: "fixture-incident".into(),
        unresolved: true,
    });
    let report = build_report(&plan, &measured).unwrap();
    assert_eq!(report.assigned_episodes, 18);
    assert_eq!(report.observed_episodes, 17);
    assert_eq!(report.assigned_cases, 36);
    assert_eq!(report.verified_acceptable, 33);
    assert_eq!(report.complete_blocks, 4);
    assert_eq!(report.incident_count, 1);
    assert_eq!(report.unresolved_critical_incidents, 1);
    assert_eq!(report.stopped_episodes, 1);
    assert!(report.isolation_record_supplied);
    assert!(!report.evaluator_agreement_record_supplied);
    assert!(report.blocks.iter().flat_map(|b| &b.episodes).any(|e| {
        e.id == missing.episode_id
            && e.active.low == 0
            && e.active.high == 600_000
            && e.verified_acceptable == 0
    }));
}

#[test]
fn keeps_cost_and_minutes_that_exceed_the_frozen_envelope() {
    let plan = roster();
    let mut measured = observations(&plan);
    let stopped = &mut measured.episodes[0];
    stopped.status = EpisodeStatus::Stopped;
    stopped.stop = Some(Stop {
        effective_unix_ms: 1_550_000,
        evidence_ref: "fixture-stop".into(),
    });
    stopped.events[0].end_unix_ms = 1_650_000;
    stopped.charges[0].minor_units = 2_100;
    let report = build_report(&plan, &measured).unwrap();
    let summary = &report.blocks[0].episodes[0];
    assert!(summary.envelope_discrepancy);
    assert_eq!(summary.active.low, 650_000);
    assert_eq!(summary.cost.low, 2_120);
    assert_eq!(report.envelope_discrepancies, 1);
    assert_eq!(report.assigned_cases, 36);
}

#[test]
fn excludes_completion_at_or_after_a_required_stop_but_retains_recovery() {
    let plan = roster();
    let mut measured = observations(&plan);
    let episode = &mut measured.episodes[0];
    let original_active_ms = episode.events[0].end_unix_ms - episode.events[0].start_unix_ms;
    episode.incidents.push(Incident {
        kind: IncidentKind::Authority,
        evidence_ref: "fixture-incident".into(),
        unresolved: true,
    });
    assert!(
        build_report(&plan, &measured)
            .unwrap_err()
            .contains("stop evidence")
    );

    for cutoff in [1_450_000, 1_500_000] {
        let episode = &mut measured.episodes[0];
        episode.stop = Some(Stop {
            effective_unix_ms: cutoff,
            evidence_ref: "fixture-steward-stop".into(),
        });
        episode.events.truncate(2);
        episode.events.push(Event {
            actor_id: episode.events[0].actor_id.clone(),
            category: TimeCategory::Reconciliation,
            start_unix_ms: 1_510_000,
            end_unix_ms: 1_570_000,
            evidence_ref: "fixture-recovery".into(),
        });
        let report = build_report(&plan, &measured).unwrap();
        let summary = &report.blocks[0].episodes[0];
        assert_eq!(report.assigned_cases, 36);
        assert!(summary.cases[0].credited);
        assert!(!summary.cases[1].credited);
        assert!(summary.critical_stop_discrepancy);
        assert_eq!(summary.stop_effective_unix_ms, Some(cutoff));
        assert_eq!(summary.active.low, original_active_ms + 60_000);
        assert_eq!(summary.cost.low, 220);
    }
}

#[test]
fn rejects_duplicate_charge_allocation_across_episodes() {
    let plan = roster();
    let mut measured = observations(&plan);
    measured.episodes[1].charges[0].allocation_id =
        measured.episodes[0].charges[0].allocation_id.clone();
    assert!(
        build_report(&plan, &measured)
            .unwrap_err()
            .contains("repeated cost allocation")
    );
}

#[test]
fn wholly_missing_observations_return_bounds_without_calibration_moments() {
    let plan = roster();
    let mut measured = observations(&plan);
    measured.evidence_kind = EvidenceKind::IndependentlyObserved;
    measured.episodes.clear();
    let report = describe(&plan, &measured.assignment_sha256, &measured).unwrap();
    assert_eq!(report.scope, "assignment_bounds_no_observed_episodes");
    assert_eq!(report.observed_episodes, 0);
    assert_eq!(report.assigned_cases, 36);
    assert!(report.moments.is_none());
    assert_eq!(
        report.arm_summaries[&Arm::Staffed].active_minutes_per_case,
        [0.0, 5.0]
    );
}

#[test]
fn setup_is_counted_waiting_is_separate_and_complete_block_covariance_is_reported() {
    let plan = roster();
    let measured = observations(&plan);
    let report = build_report(&plan, &measured).unwrap();
    let arm = &report.arm_summaries[&Arm::Staffed];
    assert_eq!(arm.active_minutes_per_case, [0.5, 0.5]);
    assert_eq!(arm.cost_minor_per_case, [110.0, 110.0]);
    assert_eq!(arm.quality, 1.0);
    assert_eq!(report.complete_blocks, 6);
    assert_eq!(report.moments.as_ref().unwrap().mean[0], 0.5);
    assert_eq!(report.moments.as_ref().unwrap().covariance[0][3], 0.0);
    assert!(
        report.blocks[0]
            .episodes
            .iter()
            .all(|episode| episode.passive_ms > 0)
    );
}

#[test]
fn quarantines_fixture_data_bad_proofs_and_duplicate_active_minutes() {
    let plan = roster();
    let mut measured = observations(&plan);
    let assignment_digest = measured.assignment_sha256.clone();
    assert!(
        describe(&plan, &assignment_digest, &measured)
            .unwrap_err()
            .contains("independently observed")
    );
    measured.episodes[0].cases[1].outcome = Outcome::Refused;
    let report = build_report(&plan, &measured).unwrap();
    assert_eq!(report.verified_acceptable, 35);
    assert_eq!(report.uncredited_positive_claims, 1);

    let first = &mut measured.episodes[0];
    first.events.push(first.events[0].clone());
    assert!(
        build_report(&plan, &measured)
            .unwrap_err()
            .contains("overlapping active")
    );
}

#[test]
fn past_deadlines_and_missing_verification_keep_cases_in_denominator() {
    let plan = roster();
    let mut measured = observations(&plan);
    measured.episodes[0].cases[0].completion_unix_ms = Some(1_620_000);
    measured.episodes[0].cases[1].proof_ref = None;
    let report = build_report(&plan, &measured).unwrap();
    assert_eq!(report.assigned_cases, 36);
    assert_eq!(report.verified_acceptable, 34);
    assert_eq!(report.uncredited_positive_claims, 2);
    assert_eq!(report.blocks[0].episodes[0].cases.len(), 2);
    assert!(!report.blocks[0].episodes[0].cases[0].credited);
}

#[test]
fn enforces_blinded_evaluator_separation_and_the_frozen_observation_link() {
    let plan = roster();
    let mut measured = observations(&plan);
    measured.evidence_kind = EvidenceKind::IndependentlyObserved;
    assert!(
        describe(&plan, &hex_digest(b"different bytes"), &measured)
            .unwrap_err()
            .contains("frozen assignment")
    );
    measured.episodes[0].evaluator_id = plan.coordinator_id.clone();
    assert!(
        describe(&plan, &measured.assignment_sha256, &measured)
            .unwrap_err()
            .contains("independent measurement/evaluation")
    );
}

#[test]
fn keeps_the_common_snapshot_out_of_the_current_context_arm() {
    let mut plan = roster();
    let shared = plan.common_history.clone();
    let current = plan.blocks[0]
        .episodes
        .iter_mut()
        .find(|episode| episode.arm == Arm::CurrentContext)
        .unwrap();
    current.history = Some(shared);
    assert!(
        validate_plan(&plan)
            .unwrap_err()
            .contains("history scope or delivery")
    );
}
mod bounded_screen;
mod joint_power;

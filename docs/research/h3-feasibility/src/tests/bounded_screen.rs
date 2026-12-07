use super::*;
use crate::bounded::bounded_margin;

#[test]
fn bounded_screen_preserves_pooled_denominator_and_adverse_observed_endpoints() {
    let result = bounded_margin(&[[-10, -6], [40, 45]], &[[-30, 30], [-100, 100]], 10, 5)
        .expect("valid heterogeneous bounded contrasts");
    let radius = ((60.0_f64.powi(2) + 200.0_f64.powi(2)) * 20.0_f64.ln() / 2.0).sqrt() / 50.0;
    assert_eq!(result.observed_per_case, [0.6, 0.78]);
    assert!((result.radius_per_case - radius).abs() < 1e-12);
    assert!((result.conditional_per_case[0] - (0.6 - radius)).abs() < 1e-12);
    assert!((result.conditional_per_case[1] - (0.78 + radius)).abs() < 1e-12);
}

#[test]
fn invalid_support_or_observation_is_rejected() {
    assert!(bounded_margin(&[[1, 2]], &[[0, 1]], 1, 1).is_none());
    assert!(bounded_margin(&[[2, 1]], &[[0, 3]], 1, 1).is_none());
    assert!(bounded_margin(&[[1, 2]], &[[1, 2]], 0, 1).is_none());
    assert!(bounded_margin(&[[1, 2]], &[[2, 1]], 1, 1).is_none());
    assert!(bounded_margin(&[[1, 2]], &[], 1, 1).is_none());
}

#[test]
fn hard_cap_screen_is_unfavorable_at_both_synthetic_design_sizes() {
    for blocks in [12, 60] {
        for (endpoint, numerator, support, scale) in [
            ("time", -375, [-4000, 5000], 5),
            ("cost", -75, [-1000, 1000], 1),
            ("quality", -1, [-21, 19], 20),
        ] {
            let value = bounded_margin(
                &vec![[numerator; 2]; blocks],
                &vec![support; blocks],
                blocks,
                scale,
            )
            .expect("bounded synthetic design");
            assert!(value.observed_per_case[1] < 0.0 && value.conditional_per_case[1] > 0.0);
            println!(
                "H3_BOUNDED\t{blocks}\t{endpoint}\t{:.9}\t{:.9}\t{:.9}",
                value.observed_per_case[1], value.radius_per_case, value.conditional_per_case[1]
            );
        }
    }
    let quality = |blocks| {
        bounded_margin(
            &vec![[-1, -1]; blocks],
            &vec![[-21, 19]; blocks],
            blocks,
            20,
        )
        .unwrap()
        .conditional_per_case[1]
    };
    assert!(quality(2396) > 0.0 && quality(2397) <= 0.0);
}

#[test]
fn intake_screen_counts_all_missing_and_stopped_work_and_can_withhold_its_bound() {
    let plan = roster();
    let mut input = observations(&plan);
    input.episodes.clear();
    let mut report = crate::report::build_report(&plan, &input).unwrap();
    let result = screen_bounded_contrasts(&plan, &report).unwrap();
    assert_eq!(result.matched_blocks, 6);
    assert_eq!(result.assigned_cases_per_arm, 12);
    assert_eq!(result.observed_episodes, 0);
    assert_eq!(result.comparisons.len(), 2);
    for comparison in result.comparisons {
        assert!(comparison.time_control_can_be_zero && comparison.cost_control_can_be_zero);
        assert!(
            comparison.time.observed_per_case[0] < 0.0
                && comparison.time.observed_per_case[1] > 0.0
        );
        assert_eq!(comparison.quality.observed_per_case, [-0.05; 2]);
    }
    report.blocks[0].episodes[0].active.high = u64::MAX;
    assert!(screen_bounded_contrasts(&plan, &report).is_err());
    report.envelope_discrepancies = 1;
    assert!(
        screen_bounded_contrasts(&plan, &report)
            .unwrap_err()
            .contains("outside the planning envelope")
    );

    let mut stopped = observations(&plan);
    stopped.episodes[0].status = EpisodeStatus::Stopped;
    stopped.episodes[0].stop = Some(Stop {
        effective_unix_ms: 1_450_000,
        evidence_ref: "fixture-stop".into(),
    });
    stopped.episodes[0].incidents.push(Incident {
        kind: IncidentKind::Authority,
        evidence_ref: "fixture-authority-stop".into(),
        unresolved: true,
    });
    let report = crate::report::build_report(&plan, &stopped).unwrap();
    let result = screen_bounded_contrasts(&plan, &report).unwrap();
    assert_eq!(result.assigned_cases_per_arm, 12);
    assert_eq!(result.stopped_episodes, 1);
    assert_eq!(result.unresolved_critical_incidents, 1);
}

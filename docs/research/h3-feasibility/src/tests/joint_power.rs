use crate::power_audit::{binomial_limits, histogram_tally};

#[test]
fn joint_power_uses_joint_replicates_instead_of_six_marginal_rates() {
    let mut correlated = [0; 64];
    correlated[63] = 9_100;
    correlated[0] = 900;
    let mut disjoint_failures = [0; 64];
    disjoint_failures[63] = 4_600;
    for component in 0..6 {
        disjoint_failures[63 ^ (1 << component)] = 900;
    }
    let strong = histogram_tally(&correlated).unwrap();
    let weak = histogram_tally(&disjoint_failures).unwrap();
    assert_eq!(strong.trials, 10_000);
    assert_eq!(weak.trials, strong.trials);
    assert_eq!(strong.marginal, [9_100; 6]);
    assert_eq!(weak.marginal, strong.marginal);
    assert_eq!(strong.joint, 9_100);
    assert_eq!(weak.joint, 4_600);
    assert!(binomial_limits(strong.joint, strong.trials)[0] >= 0.90);
    assert!(binomial_limits(weak.joint, weak.trials)[0] < 0.90);
    assert!(binomial_limits(9_000, 10_000)[0] < 0.90);
}

#[test]
fn exact_tail_inversion_matches_closed_form_cases_and_flags_excess_false_positives() {
    let alpha = 0.05_f64;
    let all_successes = binomial_limits(10, 10);
    let no_successes = binomial_limits(0, 10);
    let middle = binomial_limits(1, 2);
    assert!((all_successes[0] - alpha.powf(0.1)).abs() < 1e-12);
    assert_eq!(all_successes[1], 1.0);
    assert!((no_successes[1] - (1.0 - alpha.powf(0.1))).abs() < 1e-12);
    assert_eq!(no_successes[0], 0.0);
    assert!((middle[0] - (1.0 - (1.0 - alpha).sqrt())).abs() < 1e-12);
    assert!((middle[1] - (1.0 - alpha).sqrt()).abs() < 1e-12);
    assert!(binomial_limits(400, 10_000)[1] <= 0.05);
    let near = binomial_limits(500, 10_000);
    assert!(near[0] <= 0.05 && near[1] > 0.05);
    assert!(binomial_limits(600, 10_000)[0] > 0.05);
}

#[test]
fn histogram_shape_and_overflow_are_rejected() {
    assert!(histogram_tally(&[1; 63]).is_none());
    assert!(histogram_tally(&[1; 65]).is_none());
    assert!(histogram_tally(&[u32::MAX; 64]).is_none());
}

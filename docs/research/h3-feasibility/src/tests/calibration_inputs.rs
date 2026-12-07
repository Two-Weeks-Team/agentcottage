use super::*;
use crate::report::build_report;

fn totals(low: i128, high: i128) -> NumeratorBounds {
    NumeratorBounds {
        low: low.to_string(),
        high: high.to_string(),
    }
}

#[test]
fn pooled_case_margin_uses_totals_when_workload_counts_differ() {
    let plan = roster();
    let mut report = build_report(&plan, &observations(&plan)).unwrap();
    report.blocks.truncate(2);
    for (block, (assigned, staffed, control)) in
        report.blocks.iter_mut().zip([(1, 6, 10), (9, 81, 90)])
    {
        for episode in &mut block.episodes {
            let time = if episode.arm == Arm::Staffed {
                staffed
            } else {
                control
            };
            episode.assigned_cases = assigned;
            episode.verified_acceptable = assigned;
            episode.active = Bounds {
                low: time,
                high: time,
            };
        }
    }
    let blocks = paired_contrast_inputs(&report).unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].assigned_per_arm, 1);
    assert_eq!(blocks[1].assigned_per_arm, 9);
    for control in 0..2 {
        assert_eq!(blocks[0].components[control].time, totals(-10, -10));
        assert_eq!(blocks[1].components[control].time, totals(45, 45));
        assert_eq!(blocks[0].components[control].quality, totals(-1, -1));
        assert_eq!(blocks[1].components[control].quality, totals(-9, -9));
    }
}

#[test]
fn retains_missing_episodes_and_keeps_adverse_cost_and_time_bounds() {
    let plan = roster();
    let mut input = observations(&plan);
    let staffed = plan.blocks[0]
        .episodes
        .iter()
        .find(|ep| ep.arm == Arm::Staffed)
        .unwrap();
    let history = plan.blocks[0]
        .episodes
        .iter()
        .find(|ep| ep.arm == Arm::HistoryMatched)
        .unwrap();
    input.episodes.retain(|ep| ep.episode_id != history.id);
    let charged = input
        .episodes
        .iter_mut()
        .find(|ep| ep.episode_id == staffed.id)
        .unwrap();
    charged.missing_active_upper_ms = 20_000;
    charged.missing_cost_upper_minor = 100;
    let report = build_report(&plan, &input).unwrap();
    let blocks = paired_contrast_inputs(&report).unwrap();
    assert_eq!(blocks.len(), 6);
    assert_eq!(blocks[0].assigned_per_arm, 2);
    assert_eq!(blocks[0].arms[0].status, Some(EpisodeStatus::Completed));
    assert_eq!(blocks[0].arms[1].status, None);
    assert_eq!(blocks[0].arms[1].cost_minor, [0, 2_000]);
    assert_eq!(blocks[0].arms[1].verified_acceptable, 0);
    let history = &blocks[0].components[0];
    assert_eq!(history.control, Arm::HistoryMatched);
    assert_eq!(history.control_time_low_ms, 0);
    assert_eq!(history.control_cost_low_minor, 0);
    assert_eq!(history.time, totals(-2_100_000, 400_000));
    assert_eq!(history.cost, totals(-1780, 320));
    assert_eq!(history.quality, totals(-42, -42));
    let current = &blocks[0].components[1];
    assert_eq!(current.control, Arm::CurrentContext);
    assert_eq!(current.cost, totals(0, 100));
}

fn direct_upper(data: &[f64], critical: f64) -> f64 {
    let n = data.len() as f64;
    let mean = data.iter().sum::<f64>() / n;
    let centered = data.iter().map(|value| (value - mean).powi(2)).sum::<f64>();
    mean + critical * (centered / (n * (n - 1.0))).sqrt()
}

#[test]
fn held_cost_bounds_enclose_t_values_even_when_both_uniform_corners_pass() {
    let critical = 1.7959;
    let limits = [[-25.0, -1.0]; 12];
    assert_eq!(direct_upper(&[-25.0; 12], critical), -25.0);
    assert_eq!(direct_upper(&[-1.0; 12], critical), -1.0);
    let mut mixed = [-1.0; 12];
    mixed[0] = -25.0;
    assert!(direct_upper(&mixed, critical) > 0.59);
    let enclosure = enclose_provisional_upper(&limits, critical).unwrap();
    assert!(enclosure > 0.0);
    for corner in 0..(1 << limits.len()) {
        let values = std::array::from_fn::<_, 12, _>(|index| limits[index][(corner >> index) & 1]);
        assert!(direct_upper(&values, critical) <= enclosure);
    }
    let exact = mixed.map(|point| [point, point]);
    assert!(
        (enclose_provisional_upper(&exact, critical).unwrap() - direct_upper(&mixed, critical))
            .abs()
            < 1e-12
    );
}

#[test]
fn invalid_inference_ranges_cannot_produce_a_bound() {
    assert_eq!(enclose_provisional_upper(&[], 1.8), None);
    assert_eq!(enclose_provisional_upper(&[[0.0, 1.0]], 1.8), None);
    assert_eq!(
        enclose_provisional_upper(&[[1.0, 0.0], [0.0, 1.0]], 1.8),
        None
    );
    assert_eq!(
        enclose_provisional_upper(&[[0.0, f64::INFINITY]; 3], 1.8),
        None
    );
    assert_eq!(enclose_provisional_upper(&[[0.0, 1.0]; 3], f64::NAN), None);
    assert_eq!(enclose_provisional_upper(&[[0.0, 1.0]; 3], -1.0), None);
}

#[test]
fn rare_recovery_cost_breaks_provisional_boundary_coverage() {
    fn sample(seed: &mut u64) -> (f64, bool) {
        *seed = seed.wrapping_add(0x9E3779B97F4A7C15);
        let mut bits = *seed;
        bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D049BB133111EB);
        bits ^= bits >> 31;
        let spike = bits & 127 == 0;
        let jitter = if bits & 128 == 0 { -1.0 } else { 1.0 };
        (-10.0 + 1280.0 * f64::from(spike) + jitter, spike)
    }

    for (n, critical) in [(12, 1.796), (60, 1.671)] {
        let mut seed = 0xB292_6D72_D86C_24AF;
        let mut false_positives = 0;
        let mut no_spikes = 0;
        let mut costs = vec![[0.0; 2]; n];
        for _ in 0..10_000 {
            let mut spike_seen = false;
            for limit in &mut costs {
                let (contrast, spike) = sample(&mut seed);
                *limit = [contrast, contrast];
                spike_seen |= spike;
            }
            let passes = enclose_provisional_upper(&costs, critical).unwrap() <= 0.0;
            assert!(
                spike_seen || passes,
                "no-spike samples are wrongly favorable"
            );
            false_positives += u32::from(passes);
            no_spikes += u32::from(!spike_seen);
        }
        let analytical_floor = (127.0_f64 / 128.0).powf(n as f64);
        assert_eq!(false_positives, no_spikes);
        assert!((f64::from(no_spikes) / 10_000.0 - analytical_floor).abs() < 0.015);
        assert!(analytical_floor > 0.60);
        println!("H3_RARE_COST\t{n}\t10000\t{false_positives}\t{analytical_floor:.8}");
    }
}

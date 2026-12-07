use crate::{PowerSimulationDesign, PowerSimulationRuns, audit_size_selection, hex_digest};
use serde::Deserialize;
use serde_json::json;
use std::collections::BTreeMap;

const TRIALS: u32 = 10_000;
const ALPHA: f64 = 0.05;
const POWER: f64 = 0.90;
const RARE_DENOMINATOR: u64 = 128;
const ALL_PASS: usize = 0b11_1111;
const COST_BITS: usize = 0b01_0010;
const PLAN: &str = include_str!("rare_cost_power/design.json");
const PARAMETERS: &str = include_str!("rare_cost_power/parameters.json");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameters {
    seed_hex: String,
    scipy: String,
    critical_95: BTreeMap<u32, f64>,
}

struct Stream(u64);

impl Stream {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mixed = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d049bb133111eb);
        mixed ^ (mixed >> 31)
    }

    fn spike(&mut self, denominator: u64) -> bool {
        let reject_below = denominator.wrapping_neg() % denominator;
        loop {
            let draw = self.next();
            if draw >= reject_below {
                return draw.is_multiple_of(denominator);
            }
        }
    }
}

fn upper_from_counts(size: u32, spikes: u32, low: f64, high: f64, critical: f64) -> f64 {
    let share = f64::from(spikes) / f64::from(size);
    let scale = high - low;
    let standard_error = scale * (share * (1.0 - share) / f64::from(size - 1)).sqrt();
    low + scale * share + critical * standard_error
}

fn null_record_probability(size: i32) -> f64 {
    (127.0_f64 / 128.0).powi(size)
}

fn power_cap(size: i32) -> f64 {
    (ALPHA / null_record_probability(size)).min(1.0)
}

#[test]
fn rare_cost_power_constraint_is_necessary_even_for_randomized_tests() {
    assert!(power_cap(60) < 0.081);
    assert!(power_cap(368) < POWER && power_cap(369) >= POWER);
    assert!(power_cap(12) < power_cap(60));
    assert_eq!(-15_i32 * 127 + 1905, 0);
    for n in 12..=60 {
        assert!(upper_from_counts(n, 0, -15.0, 1905.0, 1.0) < 0.0);
        assert!(upper_from_counts(n, 1, -15.0, 1905.0, 1.0) > 0.0);
        assert!(upper_from_counts(n, n, -15.0, 1905.0, 1.0) > 0.0);
    }
}

#[test]
fn rare_cost_power_replays_every_fixed_horizon_cell() {
    let frozen: Parameters = serde_json::from_str(PARAMETERS).unwrap();
    assert_eq!(frozen.scipy, "1.17.0");
    assert_eq!(frozen.critical_95.len(), 49);
    let seed = u64::from_str_radix(&frozen.seed_hex, 16).unwrap();
    let design_pin = hex_digest(PLAN.as_bytes());
    let design: PowerSimulationDesign = serde_json::from_str(PLAN).unwrap();
    let mut cells = Vec::new();
    let mut witness = Vec::new();
    let mut spike_histograms = Vec::new();
    for size in 12_u32..=60 {
        let critical = frozen.critical_95[&size];
        assert!((1.64..1.80).contains(&critical));
        let mut rare = [0_u32; 64];
        let mut all_boundary = [0_u32; 64];
        let mut steady = [0_u32; 64];
        let mut rare_spikes = vec![0_u32; size as usize + 1];
        let mut common_spikes = vec![0_u32; size as usize + 1];
        let mut rare_stream = Stream(seed ^ (u64::from(size) << 32) ^ 1);
        let mut common_stream = Stream(seed ^ (u64::from(size) << 32) ^ 2);
        for _ in 0..TRIALS {
            let rare_count = (0..size)
                .filter(|_| rare_stream.spike(RARE_DENOMINATOR))
                .count() as u32;
            let common_count = (0..size).filter(|_| common_stream.spike(20)).count() as u32;
            let rare_success = upper_from_counts(size, rare_count, -15.0, 1905.0, critical) <= 0.0;
            let all_success = upper_from_counts(size, common_count, -1.0, 19.0, critical) <= 0.0;
            rare_spikes[rare_count as usize] += 1;
            common_spikes[common_count as usize] += 1;
            rare[if rare_success {
                ALL_PASS
            } else {
                ALL_PASS ^ COST_BITS
            }] += 1;
            all_boundary[if all_success { ALL_PASS } else { 0 }] += 1;
            // These six contrasts are constant favorable margins in every trial.
            steady[ALL_PASS] += 1;
        }
        assert_eq!(rare_spikes[0], rare[ALL_PASS]);
        for (scenario, counts) in [
            ("rare-cost-null", rare),
            ("all-boundary-shock", all_boundary),
            ("steady-joint-power", steady),
        ] {
            assert_eq!(counts.iter().sum::<u32>(), TRIALS);
            cells.push(json!({
                "matched_blocks": size,
                "scenario": scenario,
                "histogram": counts.as_slice(),
            }));
        }
        spike_histograms.push(json!({
            "matched_blocks": size,
            "rare_cost_spikes": rare_spikes,
            "all_boundary_spikes": common_spikes,
        }));
        witness.push(json!({
            "matched_blocks": size,
            "null_probability_of_steady_record": null_record_probability(size as i32),
            "simulated_cost_null_false_positives": rare[ALL_PASS],
            "maximum_power_for_any_level_0_05_joint_test": power_cap(size as i32),
        }));
    }
    let run_value = json!({
        "schema": "agentcottage.h3.simulation-mask-histograms.v1",
        "design_sha256": design_pin,
        "cells": cells,
    });
    let runs: PowerSimulationRuns = serde_json::from_value(run_value.clone()).unwrap();
    let selection =
        serde_json::to_value(audit_size_selection(&design, &design_pin, &runs).unwrap()).unwrap();
    assert_eq!(selection["grid_complete"], true);
    assert_eq!(selection["searched_sizes"], 49);
    assert!(selection["nominal_first_size"].is_null());
    assert!(selection["adjusted_first_size"].is_null());
    assert!(
        selection["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["eligible"] == false)
    );
    println!("\nH3_RARE_MASKS\t{run_value}");
    println!("H3_RARE_SPIKES\t{}", json!(spike_histograms));
    println!(
        "H3_RARE_WITNESS\t{}",
        json!({
            "minimum_size_for_necessary_power_condition": (1..=400).find(|&n| power_cap(n) >= POWER).unwrap(),
            "sizes": witness,
        })
    );
    println!("H3_RARE_SELECTION\t{selection}");
}

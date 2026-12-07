use crate::plan::{identifier, is_digest};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const DESIGN_SCHEMA: &str = "agentcottage.h3.simulation-audit-design.v1";
const RUN_SCHEMA: &str = "agentcottage.h3.simulation-mask-histograms.v1";
const COMPONENTS: usize = 6;
const COMPLETE_MASK: usize = (1 << COMPONENTS) - 1;
const MINIMUM_REPLICATES: u32 = 10_000;
const ALPHA: f64 = 0.05;
const POWER: f64 = 0.90;
const BLOCKS: std::ops::RangeInclusive<u8> = 12..=60;

#[derive(Clone, Copy)]
pub(crate) struct Tally {
    pub(crate) trials: u32,
    pub(crate) marginal: [u32; 6],
    pub(crate) joint: u32,
}

pub(crate) fn histogram_tally(histogram: &[u32]) -> Option<Tally> {
    if histogram.len() != COMPLETE_MASK + 1 {
        return None;
    }
    let trials = histogram
        .iter()
        .try_fold(0_u32, |sum, &count| sum.checked_add(count))?;
    let mut marginal = [0; COMPONENTS];
    for (mask, &count) in histogram.iter().enumerate() {
        for (component, passed) in marginal.iter_mut().enumerate() {
            if mask & (1 << component) != 0 {
                *passed += count;
            }
        }
    }
    Some(Tally {
        trials,
        marginal,
        joint: histogram[COMPLETE_MASK],
    })
}

pub(crate) fn binomial_limits(events: u32, trials: u32) -> [f64; 2] {
    [
        binomial_lower(events, trials, ALPHA),
        1.0 - binomial_lower(trials - events, trials, ALPHA),
    ]
}

fn binomial_lower(events: u32, trials: u32, tail: f64) -> f64 {
    if events == 0 {
        return 0.0;
    }
    if events == trials {
        return tail.powf(1.0 / f64::from(trials));
    }
    let terms = events.min(trials - events);
    let log_choose = (1..=terms)
        .map(|index| f64::from(trials - terms + index).ln() - f64::from(index).ln())
        .sum::<f64>();
    let mut low = 0.0;
    // At this upper point the mean is the requested integer count, and
    // the upper tail is at least one half. Below it, each tail term
    // starting at that count is no larger than the preceding term.
    let mut high = f64::from(events) / f64::from(trials);
    for _ in 0..52 {
        let probability = (low + high) * 0.5;
        let odds = probability / (1.0 - probability);
        let mut relative_tail = 1.0;
        let mut term = 1.0;
        for previous in events..trials {
            term *= odds * f64::from(trials - previous) / f64::from(previous + 1);
            relative_tail += term;
            if term == 0.0 {
                break;
            }
        }
        let log_tail = log_choose
            + f64::from(events) * probability.ln()
            + f64::from(trials - events) * (-probability).ln_1p()
            + relative_tail.ln();
        if log_tail >= tail.ln() {
            high = probability;
        } else {
            low = probability;
        }
    }
    low
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Purpose {
    BoundaryNull,
    JointPowerAlternative,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    id: String,
    purpose: Purpose,
    true_null_mask: u8,
    model_ref: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerSimulationDesign {
    schema: String,
    scenarios: Vec<Scenario>,
    fixed_replicates_per_cell: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputCell {
    matched_blocks: u8,
    scenario: String,
    histogram: Vec<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PowerSimulationRuns {
    schema: String,
    design_sha256: String,
    cells: Vec<InputCell>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Disposition {
    Supported,
    Contradicted,
    Inconclusive,
    UnderReplicated,
    Missing,
}

#[derive(Clone, Copy, Serialize)]
struct Rate {
    events: u32,
    point: f64,
    lower_95: f64,
    upper_95: f64,
}

#[derive(Serialize)]
struct Rates {
    components: [Rate; COMPONENTS],
    all_six: Rate,
}

#[derive(Serialize)]
struct ScenarioAudit<'a> {
    scenario: &'a str,
    purpose: Purpose,
    model_ref: &'a str,
    true_null_mask: u8,
    trials: Option<u32>,
    estimates: Option<Rates>,
    disposition: Disposition,
}

#[derive(Serialize)]
struct BlockAudit<'a> {
    matched_blocks: u8,
    scenarios: Vec<ScenarioAudit<'a>>,
}

#[derive(Serialize)]
pub struct SimulationAudit<'a> {
    grid_complete: bool,
    first_size_meeting_numerical_screen: Option<u8>,
    blocks: Vec<BlockAudit<'a>>,
}

#[derive(Serialize)]
struct IncompleteScenario<'a> {
    scenario: &'a str,
    trials: Option<u32>,
}

#[derive(Serialize)]
struct SelectionBlock<'a> {
    matched_blocks: u8,
    incomplete_scenarios: Vec<IncompleteScenario<'a>>,
    maximum_null_upper: Option<f64>,
    minimum_joint_power_lower: Option<f64>,
    eligible: Option<bool>,
}

#[derive(Serialize)]
pub struct SizeSelectionAudit<'a> {
    grid_complete: bool,
    searched_sizes: usize,
    per_size_tail: f64,
    fixed_replicates_per_cell: u32,
    nominal_first_size: Option<u8>,
    adjusted_first_size: Option<u8>,
    blocks: Vec<SelectionBlock<'a>>,
}

pub fn audit_size_selection<'a>(
    design: &'a PowerSimulationDesign,
    design_pin: &str,
    runs: &PowerSimulationRuns,
) -> Result<SizeSelectionAudit<'a>, String> {
    let fixed_replicates_per_cell = design
        .fixed_replicates_per_cell
        .filter(|&count| count >= MINIMUM_REPLICATES)
        .ok_or_else(|| {
            format!("H3 size selection requires a frozen count of at least {MINIMUM_REPLICATES} replicates per cell")
        })?;
    let nominal = audit_power_simulations(design, design_pin, runs)?;
    let searched_sizes = nominal.blocks.len();
    let per_size_tail = ALPHA / searched_sizes as f64;
    let blocks: Vec<_> = nominal
        .blocks
        .iter()
        .map(|block| adjusted_block(block, per_size_tail, fixed_replicates_per_cell))
        .collect();
    let grid_complete = blocks.iter().all(|block| block.eligible.is_some());
    let adjusted_first_size = blocks
        .iter()
        .find(|block| block.eligible == Some(true))
        .filter(|_| grid_complete)
        .map(|block| block.matched_blocks);
    Ok(SizeSelectionAudit {
        grid_complete,
        searched_sizes,
        per_size_tail,
        fixed_replicates_per_cell,
        nominal_first_size: nominal
            .first_size_meeting_numerical_screen
            .filter(|_| grid_complete),
        adjusted_first_size,
        blocks,
    })
}

fn adjusted_block<'a>(
    block: &BlockAudit<'a>,
    tail: f64,
    fixed_replicates: u32,
) -> SelectionBlock<'a> {
    let mut incomplete_scenarios = Vec::new();
    let mut maximum_null_upper = 0.0_f64;
    let mut minimum_joint_power_lower = 1.0_f64;
    for row in &block.scenarios {
        let (Some(trials), Some(estimates)) = (
            row.trials.filter(|&count| count == fixed_replicates),
            &row.estimates,
        ) else {
            incomplete_scenarios.push(IncompleteScenario {
                scenario: row.scenario,
                trials: row.trials,
            });
            continue;
        };
        match row.purpose {
            Purpose::BoundaryNull => {
                let events = estimates
                    .components
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| row.true_null_mask & (1 << index) != 0)
                    .map(|(_, rate)| rate.events)
                    .max()
                    .unwrap_or_default();
                let upper = 1.0 - binomial_lower(trials - events, trials, tail);
                maximum_null_upper = maximum_null_upper.max(upper);
            }
            Purpose::JointPowerAlternative => {
                let lower = binomial_lower(estimates.all_six.events, trials, tail);
                minimum_joint_power_lower = minimum_joint_power_lower.min(lower);
            }
        }
    }
    let complete = incomplete_scenarios.is_empty();
    SelectionBlock {
        matched_blocks: block.matched_blocks,
        incomplete_scenarios,
        maximum_null_upper: complete.then_some(maximum_null_upper),
        minimum_joint_power_lower: complete.then_some(minimum_joint_power_lower),
        eligible: complete
            .then_some(maximum_null_upper <= ALPHA && minimum_joint_power_lower >= POWER),
    }
}

pub fn audit_power_simulations<'a>(
    design: &'a PowerSimulationDesign,
    design_pin: &str,
    runs: &PowerSimulationRuns,
) -> Result<SimulationAudit<'a>, String> {
    if design.schema != DESIGN_SCHEMA
        || runs.schema != RUN_SCHEMA
        || runs.design_sha256 != design_pin
        || !is_digest(design_pin)
    {
        return Err("H3 simulation schema or frozen design binding mismatch".into());
    }
    let mut ids = BTreeSet::new();
    let mut covered_nulls = 0;
    let mut has_power_scenario = false;
    for scenario in &design.scenarios {
        if !identifier(&scenario.id)
            || scenario.model_ref.trim().is_empty()
            || !ids.insert(scenario.id.as_str())
        {
            return Err("invalid or duplicate H3 simulation scenario".into());
        }
        match (scenario.purpose, scenario.true_null_mask) {
            (Purpose::BoundaryNull, 1..=63) => covered_nulls |= scenario.true_null_mask,
            (Purpose::JointPowerAlternative, 0) => has_power_scenario = true,
            _ => return Err("H3 simulation scenario has the wrong null mask".into()),
        }
    }
    if usize::from(covered_nulls) != COMPLETE_MASK || !has_power_scenario {
        return Err("H3 simulation design must cover all six nulls and joint power".into());
    }
    let mut tally_by_cell = BTreeMap::new();
    for row in &runs.cells {
        if !BLOCKS.contains(&row.matched_blocks) || !ids.contains(row.scenario.as_str()) {
            return Err("H3 simulation run is outside the prespecified grid".into());
        }
        let tally = histogram_tally(&row.histogram).ok_or("invalid H3 six-bit histogram")?;
        if tally_by_cell
            .insert((row.matched_blocks, row.scenario.as_str()), tally)
            .is_some()
        {
            return Err("H3 simulation grid contains a duplicate cell".into());
        }
    }

    let mut blocks = Vec::new();
    let mut grid_complete = true;
    let mut first_size = None;
    for matched_blocks in BLOCKS {
        let mut scenarios = Vec::new();
        for scenario in &design.scenarios {
            let tally = tally_by_cell
                .get(&(matched_blocks, scenario.id.as_str()))
                .copied();
            let estimates = tally.filter(|counts| counts.trials > 0).map(rates);
            let disposition = match (tally, &estimates) {
                (None, _) => Disposition::Missing,
                (Some(counts), Some(estimates)) if counts.trials >= MINIMUM_REPLICATES => {
                    classify(scenario, estimates)
                }
                _ => Disposition::UnderReplicated,
            };
            grid_complete &= !matches!(
                disposition,
                Disposition::Missing | Disposition::UnderReplicated
            );
            scenarios.push(ScenarioAudit {
                scenario: &scenario.id,
                purpose: scenario.purpose,
                model_ref: &scenario.model_ref,
                true_null_mask: scenario.true_null_mask,
                trials: tally.map(|counts| counts.trials),
                estimates,
                disposition,
            });
        }
        if scenarios
            .iter()
            .all(|row| row.disposition == Disposition::Supported)
        {
            first_size.get_or_insert(matched_blocks);
        }
        blocks.push(BlockAudit {
            matched_blocks,
            scenarios,
        });
    }
    Ok(SimulationAudit {
        grid_complete,
        first_size_meeting_numerical_screen: first_size.filter(|_| grid_complete),
        blocks,
    })
}

fn rates(tally: Tally) -> Rates {
    let mut known = BTreeMap::new();
    let mut rate = |events| {
        *known.entry(events).or_insert_with(|| {
            let [lower_95, upper_95] = binomial_limits(events, tally.trials);
            Rate {
                events,
                point: f64::from(events) / f64::from(tally.trials),
                lower_95,
                upper_95,
            }
        })
    };
    Rates {
        components: tally.marginal.map(&mut rate),
        all_six: rate(tally.joint),
    }
}

fn classify(scenario: &Scenario, rates: &Rates) -> Disposition {
    let (supported, contradicted) = match scenario.purpose {
        Purpose::JointPowerAlternative => (
            rates.all_six.lower_95 >= POWER,
            rates.all_six.upper_95 < POWER,
        ),
        Purpose::BoundaryNull => {
            let null_rates = rates
                .components
                .iter()
                .enumerate()
                .filter(|(index, _)| scenario.true_null_mask & (1 << index) != 0)
                .map(|(_, rate)| rate);
            (
                null_rates.clone().all(|rate| rate.upper_95 <= ALPHA),
                null_rates.into_iter().any(|rate| rate.lower_95 > ALPHA),
            )
        }
    };
    if supported {
        Disposition::Supported
    } else if contradicted {
        Disposition::Contradicted
    } else {
        Disposition::Inconclusive
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_tail_keeps_power_and_false_positive_thresholds() {
        let tail = ALPHA / BLOCKS.count() as f64;
        assert!(binomial_lower(9_070, 10_000, ALPHA) >= POWER);
        assert!(binomial_lower(9_070, 10_000, tail) < POWER);
        assert!(binomial_lower(9_100, 10_000, tail) >= POWER);
        assert!(binomial_limits(440, 10_000)[1] <= ALPHA);
        assert!(1.0 - binomial_lower(9_560, 10_000, tail) > ALPHA);
    }
}

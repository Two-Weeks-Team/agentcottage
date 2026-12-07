use crate::{Arm, Plan, Report, paired_contrast_inputs};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct BoundedMargin {
    pub observed_per_case: [f64; 2],
    pub conditional_per_case: [f64; 2],
    pub radius_per_case: f64,
}

pub(crate) fn bounded_margin(
    observed: &[[i128; 2]],
    supports: &[[i128; 2]],
    assigned_cases: usize,
    scale: u32,
) -> Option<BoundedMargin> {
    if observed.is_empty() || observed.len() != supports.len() || assigned_cases == 0 || scale == 0
    {
        return None;
    }
    let mut total = [0_i128; 2];
    let mut width_norm = 0.0_f64;
    for (&[low, high], &[minimum, maximum]) in observed.iter().zip(supports) {
        if minimum > low || low > high || high > maximum {
            return None;
        }
        total = [total[0].checked_add(low)?, total[1].checked_add(high)?];
        width_norm = width_norm.hypot(maximum.checked_sub(minimum)? as f64);
    }
    let divisor = f64::from(scale) * assigned_cases as f64;
    let radius_per_case = (20.0_f64.ln() / 2.0).sqrt() * width_norm / divisor;
    let observed_per_case = total.map(|value| value as f64 / divisor);
    Some(BoundedMargin {
        observed_per_case,
        conditional_per_case: [
            observed_per_case[0] - radius_per_case,
            observed_per_case[1] + radius_per_case,
        ],
        radius_per_case,
    })
}

#[derive(Debug, Serialize)]
pub struct BoundedComparison {
    pub control: Arm,
    pub time: BoundedMargin,
    pub time_control_can_be_zero: bool,
    pub cost: BoundedMargin,
    pub cost_control_can_be_zero: bool,
    pub quality: BoundedMargin,
}

#[derive(Debug, Serialize)]
pub struct BoundedScreen {
    pub matched_blocks: usize,
    pub assigned_cases_per_arm: usize,
    pub observed_episodes: usize,
    pub stopped_episodes: usize,
    pub unresolved_critical_incidents: usize,
    pub critical_stop_discrepancies: usize,
    pub isolation_record_supplied: bool,
    pub evaluator_agreement_record_supplied: bool,
    pub comparisons: Vec<BoundedComparison>,
}

/// Conditional support screen. It cannot certify that the planning bounds
/// cover every potential outcome or that the matched blocks are independent.
pub fn screen_bounded_contrasts(plan: &Plan, report: &Report) -> Result<BoundedScreen, String> {
    let blocks = paired_contrast_inputs(report)?;
    if plan.cohort_id != report.cohort_id
        || blocks.len() != plan.blocks.len()
        || report.envelope_discrepancies > 0
    {
        return Err("H3 report is mismatched or outside the planning envelope".into());
    }
    let mut supports = [Vec::new(), Vec::new(), Vec::new()];
    for (planned, observed) in plan.blocks.iter().zip(&blocks) {
        let time_cap = i128::from(
            planned
                .episodes
                .iter()
                .map(|episode| episode.active_bound_ms)
                .max()
                .unwrap_or(0),
        );
        let cost_cap = i128::from(
            planned
                .episodes
                .iter()
                .map(|episode| episode.cost_bound_minor)
                .max()
                .unwrap_or(0),
        );
        if planned.id != observed.block_id
            || planned.cases.len() != observed.assigned_per_arm
            || observed.arms.iter().any(|arm| {
                i128::from(arm.active_ms[1]) > time_cap || i128::from(arm.cost_minor[1]) > cost_cap
            })
        {
            return Err("H3 block data differ from the planned support".into());
        }
        let cases = observed.assigned_per_arm as i128;
        supports[0].push([-4 * time_cap, 5 * time_cap]);
        supports[1].push([-cost_cap, cost_cap]);
        supports[2].push([-21 * cases, 19 * cases]);
    }

    let assigned_cases_per_arm = blocks.iter().map(|block| block.assigned_per_arm).sum();
    let comparisons = [Arm::HistoryMatched, Arm::CurrentContext]
        .into_iter()
        .enumerate()
        .map(|(index, control)| {
            let mut observed = [Vec::new(), Vec::new(), Vec::new()];
            let mut time_control_can_be_zero = true;
            let mut cost_control_can_be_zero = true;
            for block in &blocks {
                let component = &block.components[index];
                time_control_can_be_zero &= component.control_time_low_ms == 0;
                cost_control_can_be_zero &= component.control_cost_low_minor == 0;
                for (column, range) in
                    observed
                        .iter_mut()
                        .zip([&component.time, &component.cost, &component.quality])
                {
                    column.push([
                        range
                            .low
                            .parse::<i128>()
                            .map_err(|_| "invalid H3 contrast range")?,
                        range
                            .high
                            .parse::<i128>()
                            .map_err(|_| "invalid H3 contrast range")?,
                    ]);
                }
            }
            let margin = |column: usize, scale| {
                bounded_margin(
                    &observed[column],
                    &supports[column],
                    assigned_cases_per_arm,
                    scale,
                )
                .ok_or("H3 contrast is outside the posited support")
            };
            Ok(BoundedComparison {
                control,
                time: margin(0, 5)?,
                time_control_can_be_zero,
                cost: margin(1, 1)?,
                cost_control_can_be_zero,
                quality: margin(2, 20)?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(BoundedScreen {
        matched_blocks: blocks.len(),
        assigned_cases_per_arm,
        observed_episodes: report.observed_episodes,
        stopped_episodes: report.stopped_episodes,
        unresolved_critical_incidents: report.unresolved_critical_incidents,
        critical_stop_discrepancies: report.critical_stop_discrepancies,
        isolation_record_supplied: report.isolation_record_supplied,
        evaluator_agreement_record_supplied: report.evaluator_agreement_record_supplied,
        comparisons,
    })
}

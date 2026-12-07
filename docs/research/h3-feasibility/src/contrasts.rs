use crate::{Arm, Bounds, EpisodeStatus, EpisodeSummary, Report};
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct NumeratorBounds {
    pub low: String,
    pub high: String,
}

impl NumeratorBounds {
    fn new(low: i128, high: i128) -> Self {
        Self {
            low: low.to_string(),
            high: high.to_string(),
        }
    }

    fn contrast(
        staffed: &Bounds,
        control: &Bounds,
        staffed_scale: i128,
        control_scale: i128,
    ) -> Self {
        Self::new(
            staffed_scale * i128::from(staffed.low) - control_scale * i128::from(control.high),
            staffed_scale * i128::from(staffed.high) - control_scale * i128::from(control.low),
        )
    }
}

#[derive(Debug, Serialize)]
pub struct PairedComponent {
    pub control: Arm,
    pub time: NumeratorBounds,
    pub cost: NumeratorBounds,
    pub quality: NumeratorBounds,
    pub control_time_low_ms: u64,
    pub control_cost_low_minor: u64,
}

#[derive(Debug, Serialize)]
pub struct CalibrationArm {
    pub arm: Arm,
    pub status: Option<EpisodeStatus>,
    pub active_ms: [u64; 2],
    pub cost_minor: [u64; 2],
    pub verified_acceptable: usize,
    pub unresolved_critical_incidents: usize,
    pub critical_stop_discrepancy: bool,
    pub envelope_discrepancy: bool,
}

impl From<&EpisodeSummary> for CalibrationArm {
    fn from(episode: &EpisodeSummary) -> Self {
        Self {
            arm: episode.arm,
            status: episode.status,
            active_ms: [episode.active.low, episode.active.high],
            cost_minor: [episode.cost.low, episode.cost.high],
            verified_acceptable: episode.verified_acceptable,
            unresolved_critical_incidents: episode.unresolved_critical_incidents,
            critical_stop_discrepancy: episode.critical_stop_discrepancy,
            envelope_discrepancy: episode.envelope_discrepancy,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ContrastBlock {
    pub block_id: String,
    pub assigned_per_arm: usize,
    pub arms: [CalibrationArm; 3],
    pub components: Vec<PairedComponent>,
}

pub fn paired_contrast_inputs(report: &Report) -> Result<Vec<ContrastBlock>, String> {
    report
        .blocks
        .iter()
        .map(|block| {
            let checked_arm = |arm| -> Result<&EpisodeSummary, String> {
                let mut matching = block.episodes.iter().filter(|episode| episode.arm == arm);
                let episode = matching
                    .next()
                    .ok_or_else(|| format!("{}: missing matched arm", block.id))?;
                if matching.next().is_some()
                    || episode.assigned_cases == 0
                    || episode.verified_acceptable > episode.assigned_cases
                    || episode.active.low > episode.active.high
                    || episode.cost.low > episode.cost.high
                {
                    return Err(format!("{}: invalid matched arm summary", block.id));
                }
                Ok(episode)
            };
            let staffed = checked_arm(Arm::Staffed)?;
            let controls = [
                checked_arm(Arm::HistoryMatched)?,
                checked_arm(Arm::CurrentContext)?,
            ];
            let assigned = staffed.assigned_cases;
            let components = controls
                .into_iter()
                .map(|control| {
                    if control.assigned_cases != assigned {
                        return Err(format!("{}: unmatched case denominators", block.id));
                    }
                    let quality = 20
                        * (control.verified_acceptable as i128
                            - staffed.verified_acceptable as i128)
                        - assigned as i128;
                    Ok(PairedComponent {
                        control: control.arm,
                        time: NumeratorBounds::contrast(&staffed.active, &control.active, 5, 4),
                        cost: NumeratorBounds::contrast(&staffed.cost, &control.cost, 1, 1),
                        quality: NumeratorBounds::new(quality, quality),
                        control_time_low_ms: control.active.low,
                        control_cost_low_minor: control.cost.low,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok(ContrastBlock {
                block_id: block.id.clone(),
                assigned_per_arm: assigned,
                arms: [staffed, controls[0], controls[1]].map(CalibrationArm::from),
                components,
            })
        })
        .collect()
}

/// Enclose the largest provisional paired-t upper statistic over the input
/// intervals. The inequality is deterministic. It supplies no coverage claim
/// for the chosen critical value or for any proposed study distribution.
pub fn enclose_provisional_upper(bounds: &[[f64; 2]], critical: f64) -> Option<f64> {
    if bounds.len() < 2
        || !critical.is_finite()
        || critical <= 0.0
        || bounds
            .iter()
            .any(|[low, high]| !low.is_finite() || !high.is_finite() || low > high)
    {
        return None;
    }
    let n = bounds.len() as f64;
    let center = |[low, high]: [f64; 2]| 0.5 * low + 0.5 * high;
    let mean_center = bounds.iter().map(|&range| center(range) / n).sum::<f64>();
    let mean_high = bounds.iter().map(|[_, high]| high / n).sum::<f64>();
    let center_norm = bounds
        .iter()
        .map(|&range| center(range) - mean_center)
        .fold(0.0_f64, f64::hypot);
    let radius_norm = bounds
        .iter()
        .map(|[low, high]| 0.5 * high - 0.5 * low)
        .fold(0.0_f64, f64::hypot);

    // Centering is a norm contraction. Apply the triangle inequality to the
    // centered midpoint vector and the vector of admissible perturbations.
    let divisor = (n * (n - 1.0)).sqrt();
    let upper = mean_high + critical * (center_norm / divisor + radius_norm / divisor);
    upper.is_finite().then_some(upper)
}

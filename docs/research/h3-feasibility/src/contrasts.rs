use crate::{Arm, Report};
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct NumeratorBounds {
    pub low: String,
    pub high: String,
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
pub struct ContrastBlock {
    pub block_id: String,
    pub assigned_per_arm: usize,
    pub components: Vec<PairedComponent>,
}

pub fn paired_contrast_inputs(_report: &Report) -> Result<Vec<ContrastBlock>, String> {
    Ok(Vec::new())
}

pub fn enclose_provisional_upper(_bounds: &[[f64; 2]], _critical: f64) -> Option<f64> {
    None
}

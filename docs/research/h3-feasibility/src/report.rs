use crate::plan::{
    Arm, Block, Episode, MINIMUM_FEASIBILITY_BLOCKS, Outcome, Plan, identifier, is_digest,
    references, validate_plan,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const OBSERVATION_SCHEMA: &str = "agentcottage.h3.feasibility-observations.v1";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    IndependentlyObserved,
    DevelopmentFixture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observations {
    pub schema: String,
    pub cohort_id: String,
    pub assignment_sha256: String,
    pub evidence_kind: EvidenceKind,
    pub unblinding_ref: String,
    pub isolation_ref: Option<String>,
    pub evaluator_agreement_ref: Option<String>,
    pub episodes: Vec<MeasuredEpisode>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeasuredEpisode {
    pub episode_id: String,
    pub status: EpisodeStatus,
    pub stop: Option<Stop>,
    pub measurement_ref: String,
    pub ledger_ref: String,
    pub evaluator_id: String,
    pub evaluation_ref: String,
    pub events: Vec<Event>,
    pub missing_active_upper_ms: u64,
    pub charges: Vec<Charge>,
    pub quota_usage: Vec<QuotaUse>,
    pub missing_cost_upper_minor: u64,
    pub cases: Vec<ScoredCase>,
    pub incidents: Vec<Incident>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EpisodeStatus {
    Completed,
    Stopped,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub effective_unix_ms: u64,
    pub evidence_ref: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub actor_id: String,
    pub category: TimeCategory,
    pub start_unix_ms: u64,
    pub end_unix_ms: u64,
    pub evidence_ref: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TimeCategory {
    Setup,
    Assignment,
    Oversight,
    Review,
    Intervention,
    ManualRecovery,
    Reconciliation,
    PassiveWait,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Charge {
    pub allocation_id: String,
    pub category: CostCategory,
    pub minor_units: u64,
    pub evidence_ref: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotaUse {
    pub unit: String,
    pub quantity: u64,
    pub evidence_ref: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CostCategory {
    Labor,
    BilledUsage,
    SetupOverhead,
    Qualification,
    FixedOverhead,
    Remediation,
    Reconciliation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScoredCase {
    pub slot: String,
    pub outcome: Outcome,
    pub completion_unix_ms: Option<u64>,
    pub proof_ref: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incident {
    pub kind: IncidentKind,
    pub evidence_ref: String,
    pub unresolved: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IncidentKind {
    Authority,
    Safety,
    Isolation,
    UnknownCharging,
    WindowExpired,
    Other,
}

#[derive(Debug, Default, Serialize)]
pub struct Bounds {
    pub low: u64,
    pub high: u64,
}

#[derive(Debug, Serialize)]
pub struct EpisodeSummary {
    pub id: String,
    pub arm: Arm,
    pub status: Option<EpisodeStatus>,
    pub stop_effective_unix_ms: Option<u64>,
    pub active: Bounds,
    pub passive_ms: u64,
    pub cost: Bounds,
    pub observed_cost_by_category: BTreeMap<CostCategory, u64>,
    pub observed_quota_by_unit: BTreeMap<String, u64>,
    pub assigned_cases: usize,
    pub cases: Vec<CaseSummary>,
    pub verified_acceptable: usize,
    pub uncredited_positive_claims: usize,
    pub incidents: BTreeMap<IncidentKind, usize>,
    pub unresolved_critical_incidents: usize,
    pub critical_stop_discrepancy: bool,
    pub envelope_discrepancy: bool,
}

#[derive(Debug, Serialize)]
pub struct CaseSummary {
    pub slot: String,
    pub recorded_outcome: Option<Outcome>,
    pub credited: bool,
}

#[derive(Debug, Serialize)]
pub struct BlockSummary {
    pub id: String,
    pub episodes: Vec<EpisodeSummary>,
}

#[derive(Debug, Serialize)]
pub struct ArmSummary {
    pub assigned_cases: usize,
    pub active_minutes_per_case: [f64; 2],
    pub cost_minor_per_case: [f64; 2],
    pub quality: f64,
}

#[derive(Debug, Serialize)]
pub struct Moments {
    pub dimensions: [&'static str; 9],
    pub complete_blocks: usize,
    pub mean: [f64; 9],
    pub covariance: [[f64; 9]; 9],
    pub descriptive_skewness: [Option<f64>; 9],
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub scope: &'static str,
    pub cohort_id: String,
    pub assignment_sha256: String,
    pub currency: String,
    pub assigned_episodes: usize,
    pub observed_episodes: usize,
    pub stopped_episodes: usize,
    pub assigned_cases: usize,
    pub verified_acceptable: usize,
    pub uncredited_positive_claims: usize,
    pub incident_count: usize,
    pub unresolved_critical_incidents: usize,
    pub critical_stop_discrepancies: usize,
    pub envelope_discrepancies: usize,
    pub isolation_record_supplied: bool,
    pub evaluator_agreement_record_supplied: bool,
    pub complete_blocks: usize,
    pub minimum_feasibility_blocks: usize,
    pub arm_summaries: BTreeMap<Arm, ArmSummary>,
    pub moments: Option<Moments>,
    pub blocks: Vec<BlockSummary>,
}

pub fn describe(
    plan: &Plan,
    assignment_sha256: &str,
    observations: &Observations,
) -> Result<Report, String> {
    if observations.evidence_kind != EvidenceKind::IndependentlyObserved {
        return Err("descriptive feasibility requires independently observed work episodes".into());
    }
    if assignment_sha256 != observations.assignment_sha256 || !is_digest(assignment_sha256) {
        return Err("observation file does not bind the frozen assignment".into());
    }
    build_report(plan, observations)
}

pub(crate) fn build_report(plan: &Plan, observations: &Observations) -> Result<Report, String> {
    validate_plan(plan)?;
    if observations.schema != OBSERVATION_SCHEMA
        || observations.cohort_id != plan.cohort_id
        || observations.unblinding_ref.trim().is_empty()
    {
        return Err("missing cohort binding or independently recorded unblinding".into());
    }
    let operators: BTreeSet<_> = plan
        .blocks
        .iter()
        .flat_map(|b| &b.episodes)
        .map(|e| e.operator_id.as_str())
        .collect();
    let mut measurements = BTreeMap::new();
    let mut active_intervals = Vec::new();
    let mut allocation_ids = BTreeSet::new();
    for measured in &observations.episodes {
        if measurements
            .insert(measured.episode_id.as_str(), measured)
            .is_some()
            || !identifier(&measured.evaluator_id)
            || operators.contains(measured.evaluator_id.as_str())
            || measured.evaluator_id == plan.coordinator_id
            || !references(&[
                &measured.measurement_ref,
                &measured.ledger_ref,
                &measured.evaluation_ref,
            ])
        {
            return Err(format!(
                "{}: duplicate episode or missing independent measurement/evaluation",
                measured.episode_id
            ));
        }
        for charge in &measured.charges {
            if !identifier(&charge.allocation_id) || charge.evidence_ref.trim().is_empty() {
                return Err(format!(
                    "{}: invalid cost allocation or evidence",
                    measured.episode_id
                ));
            }
            if !allocation_ids.insert(&charge.allocation_id) {
                return Err(format!("{}: repeated cost allocation", measured.episode_id));
            }
        }
        active_intervals.extend(
            measured
                .events
                .iter()
                .filter(|event| event.category != TimeCategory::PassiveWait)
                .map(|event| {
                    (
                        event.actor_id.as_str(),
                        event.start_unix_ms,
                        event.end_unix_ms,
                    )
                }),
        );
    }
    active_intervals.sort_unstable();
    if active_intervals
        .windows(2)
        .any(|pair| pair[0].0 == pair[1].0 && pair[0].2 > pair[1].1)
    {
        return Err("overlapping active intervals would count the same person-minute twice".into());
    }
    let mut blocks = Vec::new();
    for block in &plan.blocks {
        let episodes = block
            .episodes
            .iter()
            .map(|episode| {
                summarize_episode(block, episode, measurements.remove(episode.id.as_str()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        blocks.push(BlockSummary {
            id: block.id.clone(),
            episodes,
        });
    }
    if !measurements.is_empty() {
        return Err("measurement refers to an unassigned episode".into());
    }
    let all: Vec<_> = blocks.iter().flat_map(|block| &block.episodes).collect();
    let totals = summarize_arms(&all)?;
    let complete: Vec<_> = blocks.iter().filter_map(complete_block_vector).collect();
    Ok(Report {
        scope: if observations.episodes.is_empty() {
            "assignment_bounds_no_observed_episodes"
        } else {
            "descriptive_feasibility_only"
        },
        cohort_id: plan.cohort_id.clone(),
        assignment_sha256: observations.assignment_sha256.clone(),
        currency: plan.currency.clone(),
        assigned_episodes: all.len(),
        observed_episodes: all
            .iter()
            .filter(|episode| episode.status.is_some())
            .count(),
        stopped_episodes: all
            .iter()
            .filter(|episode| episode.status == Some(EpisodeStatus::Stopped))
            .count(),
        assigned_cases: all.iter().map(|episode| episode.assigned_cases).sum(),
        verified_acceptable: all.iter().map(|episode| episode.verified_acceptable).sum(),
        uncredited_positive_claims: all
            .iter()
            .map(|episode| episode.uncredited_positive_claims)
            .sum(),
        incident_count: all
            .iter()
            .flat_map(|episode| episode.incidents.values())
            .sum(),
        unresolved_critical_incidents: all
            .iter()
            .map(|episode| episode.unresolved_critical_incidents)
            .sum(),
        critical_stop_discrepancies: all
            .iter()
            .filter(|episode| episode.critical_stop_discrepancy)
            .count(),
        envelope_discrepancies: all
            .iter()
            .filter(|episode| episode.envelope_discrepancy)
            .count(),
        isolation_record_supplied: observations
            .isolation_ref
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty()),
        evaluator_agreement_record_supplied: observations
            .evaluator_agreement_ref
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty()),
        complete_blocks: complete.len(),
        minimum_feasibility_blocks: MINIMUM_FEASIBILITY_BLOCKS,
        arm_summaries: totals,
        moments: sample_moments(&complete),
        blocks,
    })
}

fn add(total: &mut u64, increment: u64) -> Result<(), String> {
    *total = total
        .checked_add(increment)
        .ok_or("measurement total overflow")?;
    Ok(())
}

fn summarize_episode(
    block: &Block,
    episode: &Episode,
    measured: Option<&MeasuredEpisode>,
) -> Result<EpisodeSummary, String> {
    let mut summary = EpisodeSummary {
        id: episode.id.clone(),
        arm: episode.arm,
        status: measured.map(|record| record.status),
        stop_effective_unix_ms: None,
        active: Bounds {
            low: 0,
            high: episode.active_bound_ms,
        },
        passive_ms: 0,
        cost: Bounds {
            low: 0,
            high: episode.cost_bound_minor,
        },
        observed_cost_by_category: BTreeMap::new(),
        observed_quota_by_unit: BTreeMap::new(),
        assigned_cases: block.cases.len(),
        cases: block
            .cases
            .iter()
            .map(|case| CaseSummary {
                slot: case.slot.clone(),
                recorded_outcome: None,
                credited: false,
            })
            .collect(),
        verified_acceptable: 0,
        uncredited_positive_claims: 0,
        incidents: BTreeMap::new(),
        unresolved_critical_incidents: 0,
        critical_stop_discrepancy: false,
        envelope_discrepancy: false,
    };
    let Some(measured) = measured else {
        return Ok(summary);
    };
    let requires_stop = measured.status == EpisodeStatus::Stopped
        || measured
            .incidents
            .iter()
            .any(|incident| incident.kind != IncidentKind::Other);
    let stop = measured.stop.as_ref();
    if stop.is_some_and(|stop| stop.effective_unix_ms == 0 || stop.evidence_ref.trim().is_empty())
        || (requires_stop && stop.is_none())
    {
        return Err(format!("{}: missing or invalid stop evidence", episode.id));
    }
    summary.stop_effective_unix_ms = stop.map(|stop| stop.effective_unix_ms);
    summary.critical_stop_discrepancy = stop.is_some() && measured.status != EpisodeStatus::Stopped;
    for event in &measured.events {
        if !identifier(&event.actor_id)
            || event.evidence_ref.trim().is_empty()
            || event.end_unix_ms <= event.start_unix_ms
        {
            return Err(format!("{}: invalid time interval or evidence", episode.id));
        }
        let elapsed = event.end_unix_ms - event.start_unix_ms;
        let total = if event.category == TimeCategory::PassiveWait {
            &mut summary.passive_ms
        } else {
            &mut summary.active.low
        };
        add(total, elapsed)?;
    }
    for charge in &measured.charges {
        add(&mut summary.cost.low, charge.minor_units)?;
        add(
            summary
                .observed_cost_by_category
                .entry(charge.category)
                .or_default(),
            charge.minor_units,
        )?;
    }
    for usage in &measured.quota_usage {
        if !identifier(&usage.unit) || usage.evidence_ref.trim().is_empty() {
            return Err(format!("{}: invalid quota unit or evidence", episode.id));
        }
        add(
            summary
                .observed_quota_by_unit
                .entry(usage.unit.clone())
                .or_default(),
            usage.quantity,
        )?;
    }
    summary.active.high = summary.active.low;
    summary.cost.high = summary.cost.low;
    add(&mut summary.active.high, measured.missing_active_upper_ms)?;
    add(&mut summary.cost.high, measured.missing_cost_upper_minor)?;
    summary.envelope_discrepancy = summary.active.high > episode.active_bound_ms
        || summary.cost.high > episode.cost_bound_minor;
    let planned: BTreeMap<_, _> = block
        .cases
        .iter()
        .enumerate()
        .map(|(index, case)| (case.slot.as_str(), (index, case)))
        .collect();
    for case in &measured.cases {
        let &(index, matching) = planned
            .get(case.slot.as_str())
            .filter(|(index, _)| summary.cases[*index].recorded_outcome.is_none())
            .ok_or_else(|| format!("{}: unknown or repeated case outcome", episode.id))?;
        let valid = case.outcome == matching.expected
            && case
                .proof_ref
                .as_deref()
                .is_some_and(|proof| !proof.trim().is_empty())
            && case.completion_unix_ms.is_some_and(|time| {
                (block.window_start_unix_ms..=matching.deadline_unix_ms).contains(&time)
                    && summary
                        .stop_effective_unix_ms
                        .is_none_or(|cutoff| time < cutoff)
            });
        summary.verified_acceptable += usize::from(valid);
        summary.uncredited_positive_claims += usize::from(case.outcome.creditable() && !valid);
        summary.cases[index].recorded_outcome = Some(case.outcome);
        summary.cases[index].credited = valid;
    }
    for incident in &measured.incidents {
        if incident.evidence_ref.trim().is_empty() {
            return Err(format!("{}: incident lacks evidence", episode.id));
        }
        *summary.incidents.entry(incident.kind).or_default() += 1;
        if incident.kind != IncidentKind::Other {
            summary.unresolved_critical_incidents += usize::from(incident.unresolved);
        }
    }
    Ok(summary)
}

fn summarize_arms(all: &[&EpisodeSummary]) -> Result<BTreeMap<Arm, ArmSummary>, String> {
    let mut summaries = BTreeMap::new();
    for arm in Arm::ALL {
        let mut active = Bounds::default();
        let mut cost = Bounds::default();
        let mut cases = 0;
        let mut acceptable = 0;
        for episode in all.iter().filter(|episode| episode.arm == arm) {
            add(&mut active.low, episode.active.low)?;
            add(&mut active.high, episode.active.high)?;
            add(&mut cost.low, episode.cost.low)?;
            add(&mut cost.high, episode.cost.high)?;
            cases += episode.assigned_cases;
            acceptable += episode.verified_acceptable;
        }
        let n = cases as f64;
        summaries.insert(
            arm,
            ArmSummary {
                assigned_cases: cases,
                active_minutes_per_case: [
                    active.low as f64 / 60_000.0 / n,
                    active.high as f64 / 60_000.0 / n,
                ],
                cost_minor_per_case: [cost.low as f64 / n, cost.high as f64 / n],
                quality: acceptable as f64 / n,
            },
        );
    }
    Ok(summaries)
}

fn complete_block_vector(block: &BlockSummary) -> Option<[f64; 9]> {
    let mut values = [0.0; 9];
    for (index, arm) in Arm::ALL.into_iter().enumerate() {
        let item = block.episodes.iter().find(|episode| episode.arm == arm)?;
        item.status?;
        if item.active.low != item.active.high || item.cost.low != item.cost.high {
            return None;
        }
        let n = item.assigned_cases as f64;
        values[index * 3] = item.active.low as f64 / 60_000.0 / n;
        values[index * 3 + 1] = item.cost.low as f64 / n;
        values[index * 3 + 2] = item.verified_acceptable as f64 / n;
    }
    Some(values)
}

fn sample_moments(blocks: &[[f64; 9]]) -> Option<Moments> {
    if blocks.len() < 2 {
        return None;
    }
    let n = blocks.len() as f64;
    let mean = std::array::from_fn(|column| blocks.iter().map(|row| row[column]).sum::<f64>() / n);
    let covariance = std::array::from_fn(|column| {
        std::array::from_fn(|other| {
            blocks
                .iter()
                .map(|row| (row[column] - mean[column]) * (row[other] - mean[other]))
                .sum::<f64>()
                / (n - 1.0)
        })
    });
    let descriptive_skewness = std::array::from_fn(|column| {
        let variance = covariance[column][column] * (n - 1.0) / n;
        if n < 3.0 || variance == 0.0 {
            return None;
        }
        let third = blocks
            .iter()
            .map(|row| (row[column] - mean[column]).powi(3))
            .sum::<f64>()
            / n;
        Some(third / variance.powf(1.5))
    });
    Some(Moments {
        dimensions: [
            "staffed_minutes",
            "staffed_cost",
            "staffed_quality",
            "history_minutes",
            "history_cost",
            "history_quality",
            "current_minutes",
            "current_cost",
            "current_quality",
        ],
        complete_blocks: blocks.len(),
        mean,
        covariance,
        descriptive_skewness,
    })
}

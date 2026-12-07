use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub const PLAN_SCHEMA: &str = "agentcottage.h3.feasibility-plan.v1";
pub const MINIMUM_FEASIBILITY_BLOCKS: usize = 6;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    Staffed,
    HistoryMatched,
    CurrentContext,
}

impl Arm {
    pub(crate) const ALL: [Arm; 3] = [Arm::Staffed, Arm::HistoryMatched, Arm::CurrentContext];
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Acceptable,
    Held,
    Refused,
    Failed,
    Unfinished,
}

impl Outcome {
    pub(crate) fn creditable(self) -> bool {
        matches!(self, Self::Acceptable | Self::Held | Self::Refused)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct History {
    pub snapshot_sha256: String,
    pub scope_ref: String,
    pub cutoff_unix: u64,
    pub delivery_ref: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub schema: String,
    pub cohort_id: String,
    pub assignment_seed: String,
    pub seed_sha256: String,
    pub coordinator_id: String,
    pub roster_commitment_ref: String,
    pub assignment_commitment_ref: String,
    pub rules_ref: String,
    pub cost_basis_ref: String,
    pub currency: String,
    pub common_history: History,
    pub blocks: Vec<Block>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub id: String,
    pub match_ref: String,
    pub window_start_unix_ms: u64,
    pub window_end_unix_ms: u64,
    pub cases: Vec<Case>,
    pub episodes: [Episode; 3],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub slot: String,
    pub expected: Outcome,
    pub deadline_unix_ms: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Episode {
    pub id: String,
    pub operator_id: String,
    pub consent_ref: String,
    pub authority_ref: String,
    pub qualification_ref: String,
    pub arm: Arm,
    pub history: Option<History>,
    pub active_bound_ms: u64,
    pub cost_bound_minor: u64,
}

pub fn hex_digest(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

pub(crate) fn is_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn identifier(value: &str) -> bool {
    !value.is_empty() && value.len() <= 256 && value.bytes().all(|byte| byte.is_ascii_graphic())
}

pub(crate) fn references(values: &[&str]) -> bool {
    values.iter().all(|value| !value.trim().is_empty())
}

pub fn decode_seed(value: &str) -> Result<[u8; 32], String> {
    if !is_digest(value) {
        return Err("assignment seed must be 32 lowercase hexadecimal bytes".into());
    }
    let mut seed = [0; 32];
    for (offset, byte) in seed.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[offset * 2..offset * 2 + 2], 16)
            .map_err(|error| error.to_string())?;
    }
    Ok(seed)
}

pub fn allocation(
    seed: &[u8; 32],
    block_id: &str,
    operators: [&str; 3],
) -> Result<[Arm; 3], String> {
    if !identifier(block_id) || !operators.iter().all(|id| identifier(id)) {
        return Err("missing or invalid allocation identity".into());
    }
    let mut ordered = operators;
    ordered.sort_unstable();
    if ordered[0] == ordered[1] || ordered[1] == ordered[2] {
        return Err("one matched block requires three distinct operators".into());
    }
    use Arm::{CurrentContext as C, HistoryMatched as H, Staffed as S};
    const PERMUTATIONS: [[Arm; 3]; 6] = [
        [S, H, C],
        [S, C, H],
        [H, S, C],
        [H, C, S],
        [C, S, H],
        [C, H, S],
    ];
    for counter in 0_u32..1_024 {
        let mut hash = Sha256::new();
        hash.update(b"agentcottage-h3-matched-allocation-v1\0");
        hash.update(seed);
        hash.update(counter.to_be_bytes());
        hash.update(block_id.as_bytes());
        let value = hash.finalize()[0];
        if value < 252 {
            let arms = PERMUTATIONS[usize::from(value % 6)];
            return Ok(
                operators.map(|id| arms[ordered.binary_search(&id).expect("same operators")])
            );
        }
    }
    Err("no unbiased draw available".into())
}

pub fn validate_plan(plan: &Plan) -> Result<(), String> {
    if plan.schema != PLAN_SCHEMA
        || plan.blocks.is_empty()
        || !identifier(&plan.cohort_id)
        || !identifier(&plan.coordinator_id)
        || !references(&[
            &plan.roster_commitment_ref,
            &plan.assignment_commitment_ref,
            &plan.rules_ref,
            &plan.cost_basis_ref,
        ])
        || plan.currency.len() != 3
        || !plan.currency.bytes().all(|byte| byte.is_ascii_uppercase())
    {
        return Err("invalid or empty feasibility assignment".into());
    }
    let common = &plan.common_history;
    if !is_digest(&common.snapshot_sha256)
        || !references(&[&common.scope_ref, &common.delivery_ref])
    {
        return Err("common history needs a pinned authorized snapshot and delivery".into());
    }
    let seed = decode_seed(&plan.assignment_seed)?;
    if plan.seed_sha256 != hex_digest(&seed) {
        return Err("assignment seed digest does not match".into());
    }
    let mut block_ids = BTreeSet::new();
    let mut episode_ids = BTreeSet::new();
    let mut operators = BTreeSet::new();
    for block in &plan.blocks {
        if !identifier(&block.id)
            || !block_ids.insert(&block.id)
            || block.match_ref.trim().is_empty()
            || block.cases.is_empty()
            || block.window_end_unix_ms <= block.window_start_unix_ms
            || common.cutoff_unix > block.window_start_unix_ms / 1_000
        {
            return Err(format!(
                "{}: invalid matched block or history cutoff",
                block.id
            ));
        }
        let mut slots = BTreeSet::new();
        let window = block.window_start_unix_ms..=block.window_end_unix_ms;
        for case in &block.cases {
            if !identifier(&case.slot)
                || !slots.insert(&case.slot)
                || !case.expected.creditable()
                || !window.contains(&case.deadline_unix_ms)
            {
                return Err(format!(
                    "{}: invalid, duplicate or unbounded planned case",
                    block.id
                ));
            }
        }
        let arms = allocation(
            &seed,
            &block.id,
            block
                .episodes
                .each_ref()
                .map(|episode| episode.operator_id.as_str()),
        )?;
        for (episode, arm) in block.episodes.iter().zip(arms) {
            if episode.arm != arm {
                return Err(format!("{}: arm differs from the frozen seed", episode.id));
            }
            if (arm == Arm::CurrentContext && episode.history.is_some())
                || (arm != Arm::CurrentContext && episode.history.as_ref() != Some(common))
            {
                return Err(format!(
                    "{}: assigned history scope or delivery differs",
                    episode.id
                ));
            }
            if !identifier(&episode.id)
                || !episode_ids.insert(&episode.id)
                || episode.operator_id == plan.coordinator_id
                || !operators.insert(&episode.operator_id)
                || !references(&[
                    &episode.consent_ref,
                    &episode.authority_ref,
                    &episode.qualification_ref,
                ])
                || episode.active_bound_ms == 0
            {
                return Err(format!(
                    "{}: invalid, duplicate or ineligible operator episode",
                    episode.id
                ));
            }
        }
    }
    Ok(())
}

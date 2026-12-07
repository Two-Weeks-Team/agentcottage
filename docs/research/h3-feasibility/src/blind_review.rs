use crate::{
    Outcome, Plan, hex_digest,
    plan::{identifier, is_digest},
    validate_plan,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewExport {
    pub schema: String,
    pub assignment_sha256: String,
    pub submissions: Vec<ReviewSubmission>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewSubmission {
    pub episode_id: String,
    pub slot: String,
    pub artifact: String,
    pub artifact_sha256: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlindAssessment {
    pub review_id: String,
    pub artifact_sha256: String,
    pub outcome: Outcome,
    pub proof_ref: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BlindAssessments {
    pub schema: String,
    pub queue_sha256: String,
    pub evaluator_id: String,
    pub assessments: Vec<BlindAssessment>,
}

#[derive(Serialize)]
struct ReviewerRow<'a> {
    review_id: String,
    expected: Outcome,
    artifact: &'a str,
    artifact_sha256: &'a str,
    #[serde(skip)]
    source: &'a ReviewSubmission,
}

#[derive(Serialize)]
pub struct JoinedCase<'a> {
    pub episode_id: &'a str,
    pub slot: &'a str,
    pub review_id: &'a str,
    pub artifact_sha256: &'a str,
    pub outcome: Outcome,
    pub proof_ref: &'a str,
}

#[derive(Serialize)]
pub struct PrivateReview<'a> {
    pub evaluator_id: &'a str,
    pub assigned_cases: usize,
    pub submitted_artifacts: usize,
    pub pending_assessments: usize,
    pub cases: Vec<JoinedCase<'a>>,
}

fn reviewer_rows<'a>(
    plan: &Plan,
    assignment_sha: &str,
    input: &'a ReviewExport,
    seed: &[u8; 32],
) -> Result<Vec<ReviewerRow<'a>>, String> {
    validate_plan(plan)?;
    if input.schema != "agentcottage.h3.review-export.v1"
        || !is_digest(assignment_sha)
        || input.assignment_sha256 != assignment_sha
        || hex_digest(seed) == plan.seed_sha256
    {
        return Err("invalid review export binding or reused assignment seed".into());
    }
    let assigned: BTreeMap<_, _> = plan
        .blocks
        .iter()
        .flat_map(|block| {
            block.episodes.iter().flat_map(|episode| {
                block
                    .cases
                    .iter()
                    .map(move |case| ((episode.id.as_str(), case.slot.as_str()), case.expected))
            })
        })
        .collect();
    let mut seen = BTreeSet::new();
    let mut rows = Vec::new();
    for item in &input.submissions {
        let key = (item.episode_id.as_str(), item.slot.as_str());
        let expected = *assigned
            .get(&key)
            .ok_or("submission outside the frozen assignment")?;
        if !seen.insert(key)
            || item.artifact.trim().is_empty()
            || hex_digest(item.artifact.as_bytes()) != item.artifact_sha256
        {
            return Err(
                "duplicate submission, missing artifact or artifact digest mismatch".into(),
            );
        }
        let mut binding = b"agentcottage.h3.blind-review.v1\0".to_vec();
        binding.extend_from_slice(seed);
        binding.extend_from_slice(assignment_sha.as_bytes());
        for field in [key.0, key.1] {
            binding.extend_from_slice(&(field.len() as u64).to_be_bytes());
            binding.extend_from_slice(field.as_bytes());
        }
        rows.push(ReviewerRow {
            review_id: hex_digest(&binding),
            expected,
            artifact: &item.artifact,
            artifact_sha256: &item.artifact_sha256,
            source: item,
        });
    }
    rows.sort_unstable_by(|left, right| left.review_id.cmp(&right.review_id));
    if rows
        .windows(2)
        .any(|pair| pair[0].review_id == pair[1].review_id)
    {
        return Err("opaque review identifiers collided".into());
    }
    Ok(rows)
}

fn queue_bytes(rows: &[ReviewerRow<'_>]) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec(&serde_json::json!({
        "schema": "agentcottage.h3.blinded-review-queue.v1",
        "cases": rows,
    }))
    .map_err(|error| error.to_string())?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn prepare_blinded_evaluation(
    plan: &Plan,
    assignment_sha: &str,
    input: &ReviewExport,
    seed: &[u8; 32],
) -> Result<Vec<u8>, String> {
    queue_bytes(&reviewer_rows(plan, assignment_sha, input, seed)?)
}

pub fn reconcile_blinded_evaluation<'a>(
    plan: &Plan,
    assignment_sha: &str,
    input: &'a ReviewExport,
    seed: &[u8; 32],
    results: &'a BlindAssessments,
) -> Result<PrivateReview<'a>, String> {
    let rows = reviewer_rows(plan, assignment_sha, input, seed)?;
    if results.schema != "agentcottage.h3.blind-assessments.v1"
        || hex_digest(&queue_bytes(&rows)?) != results.queue_sha256
        || !identifier(&results.evaluator_id)
        || results.evaluator_id == plan.coordinator_id
        || plan
            .blocks
            .iter()
            .flat_map(|block| &block.episodes)
            .any(|episode| episode.operator_id == results.evaluator_id)
    {
        return Err("assessment does not bind the queue or a distinct evaluator".into());
    }
    let by_id: BTreeMap<_, _> = rows
        .iter()
        .map(|row| (row.review_id.as_str(), row.source))
        .collect();
    let mut seen = BTreeSet::new();
    let mut cases = Vec::new();
    for assessment in &results.assessments {
        let submission = by_id
            .get(assessment.review_id.as_str())
            .ok_or("unknown blind review ID")?;
        if !seen.insert(&assessment.review_id)
            || assessment.artifact_sha256 != submission.artifact_sha256
            || assessment.proof_ref.trim().is_empty()
        {
            return Err("duplicate review, changed artifact or missing assessment evidence".into());
        }
        cases.push(JoinedCase {
            episode_id: &submission.episode_id,
            slot: &submission.slot,
            review_id: &assessment.review_id,
            artifact_sha256: &assessment.artifact_sha256,
            outcome: assessment.outcome,
            proof_ref: &assessment.proof_ref,
        });
    }
    cases.sort_unstable_by_key(|case| (case.episode_id, case.slot));
    Ok(PrivateReview {
        evaluator_id: &results.evaluator_id,
        assigned_cases: plan
            .blocks
            .iter()
            .map(|block| block.cases.len() * block.episodes.len())
            .sum(),
        submitted_artifacts: rows.len(),
        pending_assessments: rows.len() - cases.len(),
        cases,
    })
}

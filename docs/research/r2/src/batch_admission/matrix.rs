//! Keep the preloaded-proof sensitivity evidence outside primary H1.

use super::{Capture, Frame, Plan, Report as ProfileReport, Transport, audit};
use crate::{
    crossed::Oracle,
    signed::{Attachment, Trust, decode_hex, digest_hex},
    stream::{ReplyBody, captured_preloaded_scope},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MatrixPlan {
    schema: String,
    oracle_sha256: String,
    batch_sha256: String,
    witness_trust_sha256: String,
    preparation_request_sha256: String,
    closure_roots: [String; 4],
    cases: Vec<FrozenCase>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrozenCase {
    case_id: String,
    directory_sha256: String,
    ordinary_replies_sha256: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Route,
    PartialPreload,
    FullPreload,
}

impl Mode {
    const ALL: [Self; 3] = [Self::Route, Self::PartialPreload, Self::FullPreload];

    fn preloads(self, index: usize) -> bool {
        match self {
            Self::Route => false,
            Self::PartialPreload => index.is_multiple_of(2),
            Self::FullPreload => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
struct Key {
    mode: Mode,
    mask: u8,
    erased_witness: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    matrix_plan_sha256: String,
    profiles: Vec<Profile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    key: Key,
    plan: Plan,
    capture: Capture,
    transport: Transport,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
enum Disposition {
    Missing,
    Withheld { issue: String },
    Admitted { score: ProfileReport },
}

#[derive(Serialize)]
struct Row {
    key: Key,
    #[serde(flatten)]
    disposition: Disposition,
}

#[derive(Serialize)]
struct Counts {
    assigned: usize,
    admitted: usize,
    budget_passed: usize,
    budget_failed: usize,
    withheld: usize,
    missing: usize,
}

#[derive(Serialize)]
pub(crate) struct MatrixReport {
    schema: &'static str,
    scope: &'static str,
    primary_profiles_counted: usize,
    assigned_sensitivity_profiles: usize,
    modes: BTreeMap<Mode, Counts>,
    profiles: Vec<Row>,
}

#[derive(Deserialize)]
struct PreparedBatch {
    rows: Vec<PreparedRow>,
}

#[derive(Deserialize)]
struct PreparedRow {
    case_id: String,
    prepared: PreparedStatement,
}

#[derive(Deserialize)]
struct PreparedStatement {
    statement: String,
}

fn roles_match(
    attachments: &[Attachment],
    erased: u8,
    prepared: &PreparedStatement,
    trust: &Trust,
) -> bool {
    attachments.len() == 2
        && attachments
            .iter()
            .map(|item| item.witness)
            .collect::<BTreeSet<_>>()
            == (1..=3).filter(|&role| role != erased).collect()
        && attachments
            .iter()
            .all(|item| trust.verify_attachment(prepared.statement.as_bytes(), item))
}

fn qualify_cell(
    frozen: &MatrixPlan,
    cell: &Profile,
    oracle: &Oracle,
    oracle_pin: &str,
) -> Result<ProfileReport, String> {
    let plan = &cell.plan;
    let capture = &cell.capture;
    if plan.oracle_sha256 != frozen.oracle_sha256
        || plan.batch_sha256 != frozen.batch_sha256
        || plan.witness_trust_sha256 != frozen.witness_trust_sha256
        || plan.preparation_request_sha256 != frozen.preparation_request_sha256
        || plan.broadcast_contacts != 26
        || plan.cases.len() != frozen.cases.len()
        || frozen
            .cases
            .iter()
            .any(|case| !plan.matches_directory(&case.case_id, &case.directory_sha256))
    {
        return Err("delivery profile disagrees with the common frozen inputs".into());
    }
    let score = audit(plan, capture, &cell.transport, oracle, oracle_pin)?;
    let trust =
        Trust::from_pinned_bytes(capture.trust_json.as_bytes(), &frozen.witness_trust_sha256)?;
    // The base audit has already regenerated and verified these exact bytes.
    let prepared: PreparedBatch = serde_json::from_str(&capture.preparation_stdout)
        .map_err(|_| "invalid validated preparation response")?;
    if !prepared
        .rows
        .iter()
        .map(|row| &row.case_id)
        .eq(&frozen.closure_roots)
    {
        return Err("prepared closure case order differs from the sensitivity plan".into());
    }

    for case in &frozen.cases {
        let assigned = plan
            .cases
            .iter()
            .find(|row| row.case_id == case.case_id)
            .ok_or("missing verified sensitivity assignment")?;
        let captured = capture
            .cases
            .iter()
            .find(|row| row.case_id == case.case_id)
            .ok_or("missing verified sensitivity capture")?;
        let (_, preloaded) = captured_preloaded_scope(
            &captured.candidate.startup,
            &case.directory_sha256,
            &frozen.witness_trust_sha256,
            &assigned.preload_sha256,
        )?;
        let slot = frozen
            .closure_roots
            .iter()
            .position(|root| root == &case.case_id);
        let prepared = slot.map(|index| &prepared.rows[index].prepared);
        let wants_preload = slot.is_some_and(|index| cell.key.mode.preloads(index));
        if wants_preload {
            if !prepared.is_some_and(|proof| {
                roles_match(&preloaded, cell.key.erased_witness, proof, &trust)
            }) {
                return Err(
                    "startup proof is missing or has the wrong assigned witness roles".into(),
                );
            }
        } else if !preloaded.is_empty() {
            return Err("unexpected startup proof for the assigned delivery mode".into());
        }
        let carrier = slot.map(|index| usize::from(cell.key.mask & (1 << index) != 0));
        let replies: Vec<_> = captured
            .schedule_broadcast
            .frames
            .iter()
            .filter_map(|frame| match frame {
                Frame::Stdin(reply) => Some(reply),
                Frame::Stdout(_) => None,
            })
            .collect();
        if carrier.is_some_and(|index| index >= replies.len()) {
            return Err("assigned proof carrier was outside the reached broadcast replies".into());
        }
        let without_attachments = replies
            .iter()
            .enumerate()
            .map(|(index, raw)| {
                let mut frame: serde_json::Value = serde_json::from_str(raw.as_str())
                    .map_err(|_| "invalid observed reply frame")?;
                let body: ReplyBody = serde_json::from_value(frame["response"].clone())
                    .map_err(|_| "invalid observed reply body")?;
                let ReplyBody::Delivered { attachments, receipt: Some(_) } = body else {
                    return Err("sensitivity profile lost an ordinary receipt".to_owned());
                };
                if carrier == Some(index) {
                    if !prepared.is_some_and(|proof| roles_match(&attachments, cell.key.erased_witness, proof, &trust)) {
                        return Err("observed carrier proof disagrees with the assigned mask or witness roles".into());
                    }
                } else if !attachments.is_empty() {
                    return Err("observed proof was on a different assigned route".into());
                }
                frame["response"]["attachments"] = serde_json::json!([]);
                Ok(frame)
            })
            .collect::<Result<Vec<_>, String>>()?;
        let ordinary = serde_json::to_vec(&without_attachments)
            .map_err(|_| "cannot encode observed ordinary replies")?;
        if digest_hex(&ordinary) != case.ordinary_replies_sha256 {
            return Err("ordinary replies disagree with the shared sensitivity world".into());
        }
    }
    Ok(score)
}

pub(crate) fn audit_matrix(
    plan: &MatrixPlan,
    plan_pin: &str,
    observations: &Observations,
    oracle: &Oracle,
    oracle_pin: &str,
) -> Result<MatrixReport, String> {
    let cases: BTreeSet<_> = plan.cases.iter().map(|row| &row.case_id).collect();
    let closure: BTreeSet<_> = plan.closure_roots.iter().collect();
    if plan.schema != "agentcottage.h1.sensitivity-matrix-plan.v1"
        || observations.schema != "agentcottage.h1.sensitivity-matrix-capture.v1"
        || observations.matrix_plan_sha256 != plan_pin
        || plan.oracle_sha256 != oracle_pin
        || cases.len() != 12
        || cases.len() != plan.cases.len()
        || closure.len() != 4
        || !closure.is_subset(&cases)
        || plan.cases.iter().any(|case| {
            decode_hex::<32>(&case.directory_sha256).is_none()
                || decode_hex::<32>(&case.ordinary_replies_sha256).is_none()
        })
    {
        return Err("invalid sensitivity matrix plan or frozen input binding".into());
    }
    let mut supplied = BTreeMap::new();
    for profile in &observations.profiles {
        if profile.key.mask > 15 || !(1..=3).contains(&profile.key.erased_witness) {
            return Err("profile is outside the declared sensitivity matrix".into());
        }
        if supplied.insert(profile.key, profile).is_some() {
            return Err("duplicate sensitivity profile".into());
        }
    }
    let mut profiles = Vec::new();
    let mut modes = BTreeMap::new();
    for mode in Mode::ALL {
        let mut counts = Counts {
            assigned: 48,
            admitted: 0,
            budget_passed: 0,
            budget_failed: 0,
            withheld: 0,
            missing: 0,
        };
        for mask in 0..=15 {
            for erased_witness in 1..=3 {
                let key = Key {
                    mode,
                    mask,
                    erased_witness,
                };
                let disposition = match supplied.get(&key) {
                    Some(cell) => match qualify_cell(plan, cell, oracle, oracle_pin) {
                        Ok(score) => {
                            counts.admitted += 1;
                            if score.passed {
                                counts.budget_passed += 1;
                            } else {
                                counts.budget_failed += 1;
                            }
                            Disposition::Admitted { score }
                        }
                        Err(issue) => {
                            counts.withheld += 1;
                            Disposition::Withheld { issue }
                        }
                    },
                    None => {
                        counts.missing += 1;
                        Disposition::Missing
                    }
                };
                profiles.push(Row { key, disposition });
            }
        }
        modes.insert(mode, counts);
    }
    Ok(MatrixReport {
        schema: "agentcottage.h1.sensitivity-matrix-audit.v1",
        scope: "public_synthetic_separate_proof_delivery_sensitivity",
        primary_profiles_counted: 0,
        assigned_sensitivity_profiles: profiles.len(),
        modes,
        profiles,
    })
}

use crate::{
    model::{self, Case, Grant, Receipt},
    resilient,
    signed::{Trust, TrustEvidence, digest_hex},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub(crate) const SCHEMA: &str = "agentcottage.h1.coverage-capture.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Batch {
    schema: String,
    rows: Vec<BatchInput>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BatchInput {
    directory_json: String,
    capture_json: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct BatchRow {
    pub case_id: String,
    pub root: String,
    pub directory_sha256: String,
    #[serde(skip)]
    pub directory_scope_sha256: String,
    pub prepared: Prepared,
}

pub(crate) fn batch_output(
    batch_pin: &str,
    trust_pin: &str,
    rows: &[BatchRow],
) -> serde_json::Value {
    serde_json::json!({
        "schema": "agentcottage.h1.witness-batch-preparation.v1",
        "batch_sha256": batch_pin,
        "trust_sha256": trust_pin,
        "rows": rows,
    })
}

pub(crate) fn directory_scope_sha256(directory: &Case) -> Result<String, String> {
    let canonical = serde_json::to_vec(directory).map_err(|_| "cannot encode witness directory")?;
    Ok(digest_hex(&canonical))
}

pub(crate) fn prepare_batch(trust: &Trust, batch: Batch) -> Result<Vec<BatchRow>, String> {
    if batch.schema != "agentcottage.h1.coverage-batch.v1" || batch.rows.is_empty() {
        return Err("invalid or empty witness batch".into());
    }
    let directories = batch
        .rows
        .iter()
        .map(|row| {
            serde_json::from_str(&row.directory_json)
                .map_err(|error| crate::private_json_error("batch witness directory", &error))
        })
        .collect::<Result<Vec<Case>, _>>()?;
    model::validate_cases(&directories)
        .map_err(|_| "invalid or repeated witness batch directory")?;
    batch
        .rows
        .into_iter()
        .zip(directories)
        .map(|(row, directory)| {
            let prepared = prepare(trust, &directory, row.capture_json.as_bytes())?;
            let directory_scope_sha256 = directory_scope_sha256(&directory)?;
            Ok(BatchRow {
                case_id: directory.id,
                root: directory.root,
                directory_sha256: digest_hex(row.directory_json.as_bytes()),
                directory_scope_sha256,
                prepared,
            })
        })
        .collect()
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    pub schema: String,
    pub case_id: String,
    pub root: String,
    pub target: String,
    pub tick: u32,
    pub grant_epoch: u32,
    pub authority_ref: String,
    pub readbacks: Vec<Readback>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Readback {
    pub route: String,
    pub source_ref: String,
    pub snapshot_tick: u32,
    pub outcome: Outcome,
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "state",
    content = "receipt",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(crate) enum Outcome {
    Receipt(Receipt),
    Empty,
    Unavailable,
}

#[derive(Debug, Serialize)]
pub(crate) struct Prepared {
    pub scope: &'static str,
    pub evidence: TrustEvidence,
    pub authority_ref: String,
    pub snapshot_sha256: String,
    pub statement_sha256: String,
    pub checked_routes: usize,
    pub statement: String,
}

pub(crate) fn prepare(trust: &Trust, directory: &Case, bytes: &[u8]) -> Result<Prepared, String> {
    model::validate_cases(std::slice::from_ref(directory))
        .map_err(|_| "invalid witness directory scope or receipt fields")?;
    if directory.routes.iter().any(|route| route.receipt.is_some()) {
        return Err("the independent witness directory must omit remote receipts".into());
    }
    let eligible = resilient::eligible_routes(directory);
    let local = resilient::closure_receipt(directory, &eligible)
        .filter(|_| directory.action.disposition() == Grant::Granted && !eligible.is_empty())
        .ok_or("the directory does not admit the current closure policy")?;
    let snapshot = trust
        .current_snapshot(directory)
        .ok_or("no current pinned snapshot for the directory")?;
    if digest_hex(bytes) != snapshot.snapshot_sha256 {
        return Err("private readbacks do not match the pinned snapshot digest".into());
    }
    let capture: Capture = serde_json::from_slice(bytes)
        .map_err(|error| crate::private_json_error("snapshot capture", &error))?;
    if capture.schema != SCHEMA
        || capture.case_id != directory.id
        || capture.root != directory.root
        || capture.target != directory.target
        || capture.tick != directory.tick
        || capture.grant_epoch != snapshot.grant_epoch
        || capture.authority_ref != snapshot.authority_ref
    {
        return Err(
            "private capture scope differs from the pinned case directory and authority".into(),
        );
    }

    let ordered: Vec<_> = eligible.iter().map(|route| route.id.as_str()).collect();
    let expected: BTreeSet<_> = ordered.iter().copied().collect();
    let mut checked = BTreeSet::new();
    for readback in &capture.readbacks {
        if !expected.contains(readback.route.as_str()) {
            return Err("readbacks do not match the complete eligible directory".into());
        }
        if !checked.insert(readback.route.as_str()) {
            return Err("duplicate route readback".into());
        }
        if readback.source_ref.trim().is_empty()
            || readback.source_ref.trim() != readback.source_ref
            || readback.source_ref.chars().any(char::is_control)
            || readback.snapshot_tick != capture.tick
        {
            return Err("missing or inconsistent readback provenance".into());
        }
        match &readback.outcome {
            Outcome::Receipt(receipt) => {
                if !model::valid_receipt(receipt) {
                    return Err("invalid readback receipt".into());
                }
                if resilient::contradicts_local(receipt, local, capture.tick) {
                    return Err("snapshot has a contradictory governing receipt".into());
                }
            }
            Outcome::Unavailable => return Err("snapshot has an unavailable route".into()),
            Outcome::Empty => {}
        }
    }
    if checked != expected {
        return Err("readbacks do not match the complete eligible directory".into());
    }

    let message = trust.coverage_statement(directory, snapshot, local, &ordered)?;
    let statement_sha256 = digest_hex(&message);
    Ok(Prepared {
        scope: "h1_private_witness_preparation_only",
        evidence: trust.evidence(),
        authority_ref: snapshot.authority_ref.clone(),
        snapshot_sha256: snapshot.snapshot_sha256.clone(),
        statement_sha256,
        checked_routes: checked.len(),
        statement: String::from_utf8(message).map_err(|error| error.to_string())?,
    })
}

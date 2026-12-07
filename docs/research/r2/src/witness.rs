use crate::{
    model::{Case, Receipt},
    signed::Trust,
};
use serde::{Deserialize, Serialize};

pub(crate) const SCHEMA: &str = "agentcottage.h1.coverage-capture.v1";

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
    pub authority_ref: String,
    pub snapshot_sha256: String,
    pub statement_sha256: String,
    pub checked_routes: usize,
    pub statement: String,
}

pub(crate) fn prepare(
    _trust: &Trust,
    _directory: &Case,
    _bytes: &[u8],
) -> Result<Prepared, String> {
    Err("witness preflight not implemented".into())
}

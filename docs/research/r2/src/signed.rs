use crate::{
    model::{Arm, Case, Trace},
    run,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const TRUST_SCHEMA: &str = "agentcottage.h1.snapshot-trust.v1";
pub(crate) const FIXTURE_SCHEMA: &str = "agentcottage.h1.signed-development.v1";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TrustEvidence {
    DevelopmentFixture,
    DeclaredStudyTrust,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witness {
    pub role: u8,
    pub actor_ref: String,
    pub public_key_hex: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub case_id: String,
    pub snapshot_sha256: String,
    pub authority_ref: String,
    pub grant_epoch: u32,
    pub valid_from_tick: u32,
    pub expires_at_tick: u32,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrustManifest {
    pub schema: String,
    pub profile: String,
    pub evidence: TrustEvidence,
    pub witnesses: Vec<Witness>,
    pub snapshots: Vec<Snapshot>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Attachment {
    pub witness: u8,
    pub signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignedFixture {
    pub case: Case,
    pub relays: BTreeMap<String, Vec<Attachment>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Check {
    pub route: String,
    pub witness: u8,
    pub verified: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct SignedResult {
    pub id: String,
    pub candidate: Trace,
    pub schedule_broadcast: Trace,
    pub relied_on_proof: bool,
    pub checks: Vec<Check>,
}

#[derive(Debug)]
pub(crate) struct Trust;

pub(crate) fn digest_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

impl Trust {
    pub(crate) fn from_pinned_bytes(_bytes: &[u8], _pin: &str) -> Result<Self, String> {
        Ok(Self)
    }

    pub(crate) fn evaluate(&self, input: &SignedFixture) -> Result<SignedResult, String> {
        let schedule_broadcast = run::run_arm(&input.case, Arm::ScheduleBroadcast);
        Ok(SignedResult {
            id: input.case.id.clone(),
            candidate: run::run_arm(&input.case, Arm::ScheduleBroadcast),
            schedule_broadcast,
            relied_on_proof: false,
            checks: Vec::new(),
        })
    }
}

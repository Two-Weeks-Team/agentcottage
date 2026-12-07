use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) const POLICY_SCHEMA: &str = "agentcottage.h1.policy-requests.v1";
pub(crate) const METER_SCHEMA: &str = "agentcottage.h1.transport-meter.v1";
pub(crate) const ALLOCATION_SCHEMA: &str = "agentcottage.h1.request-allocation.v1";

#[derive(Clone, Copy, Debug, Deserialize, Ord, PartialOrd, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Arm {
    Candidate,
    ScheduleBroadcast,
    FrozenR21,
    IndependentComparator,
}

#[derive(Clone, Copy, Debug, Deserialize, Ord, PartialOrd, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Schedule,
    Advisory,
    Registry,
    Issue,
    Acquire,
    Refresh,
    Replicate,
    Relay,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    BeforeEpisode,
    DuringEpisode,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Delivered,
    Empty,
    Timeout,
    Refused,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Authorization {
    Current,
    Denied,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Evidence {
    DevelopmentFixture,
    DeclaredIndependentMeter,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Contact {
    pub id: String,
    pub kind: Kind,
    pub endpoint: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyRow {
    pub arm: Arm,
    pub root: String,
    pub relied_on_proof: bool,
    pub attempts: Vec<Contact>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PolicyTraces {
    pub schema: String,
    pub profile: String,
    pub arms: Vec<Arm>,
    pub roots: Vec<String>,
    pub rows: Vec<PolicyRow>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MeterEvent {
    pub id: String,
    pub kind: Kind,
    pub endpoint: String,
    pub payer: Arm,
    pub root: Option<String>,
    pub operation: String,
    pub attempt: u32,
    pub phase: Phase,
    pub outcome: Outcome,
    pub authorization: Authorization,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Meter {
    pub schema: String,
    pub profile: String,
    pub evidence: Evidence,
    pub capture_ref: String,
    pub requests: Vec<MeterEvent>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Allocation {
    pub request_id: String,
    pub beneficiaries: Vec<Arm>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProofInventory {
    pub arm: Arm,
    pub inventory_ref: String,
    pub equivalent_access_ref: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AllocationPlan {
    pub schema: String,
    pub profile: String,
    pub rows: Vec<Allocation>,
    pub zero_incremental_proof: Vec<ProofInventory>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct ArmTotals {
    pub physical_payer_contacts: usize,
    pub standalone_contacts: usize,
    pub standalone_by_kind: BTreeMap<Kind, usize>,
    pub unauthorized_payer_contacts: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct Audit {
    pub scope: &'static str,
    pub profile: String,
    pub evidence: Evidence,
    pub physical_contacts: usize,
    pub arms: BTreeMap<Arm, ArmTotals>,
    pub candidate_contact_margin_met: Option<bool>,
}

pub(crate) fn reconcile(
    _policy: &PolicyTraces,
    _meter: &Meter,
    _plan: &AllocationPlan,
) -> Result<Audit, String> {
    Err("request reconciliation not implemented".into())
}

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const POLICY_SCHEMA: &str = "agentcottage.h1.policy-requests.v1";
pub(crate) const METER_SCHEMA: &str = "agentcottage.h1.transport-meter.v1";
pub(crate) const ALLOCATION_SCHEMA: &str = "agentcottage.h1.request-allocation.v1";
pub(crate) const PROOF_BASIS_SCHEMA: &str = "agentcottage.h1.root-proof-basis.v1";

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

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Phase {
    BeforeEpisode,
    DuringEpisode,
}

#[derive(Clone, Copy, Debug, Deserialize, Ord, PartialOrd, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Outcome {
    Delivered,
    Empty,
    Timeout,
    Refused,
    Unrecorded,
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

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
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

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Meter {
    pub schema: String,
    pub profile: String,
    pub evidence: Evidence,
    pub capture_ref: String,
    pub requests: Vec<MeterEvent>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Allocation {
    pub request_id: String,
    pub beneficiaries: Vec<Arm>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProofInventory {
    pub arm: Arm,
    pub inventory_ref: String,
    pub equivalent_access_ref: String,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AllocationPlan {
    pub schema: String,
    pub profile: String,
    pub rows: Vec<Allocation>,
    pub zero_incremental_proof: Vec<ProofInventory>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProofBasis {
    pub schema: String,
    pub profile: String,
    pub rows: Vec<ProofBasisRow>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProofBasisRow {
    pub arm: Arm,
    pub root: String,
    pub proof_use_ref: String,
    pub existing: Option<ExistingProof>,
    pub requests: Vec<String>,
}

#[derive(Clone, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ExistingProof {
    pub inventory_ref: String,
    pub equivalent_access_ref: String,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct ArmTotals {
    pub physical_payer_contacts: usize,
    pub standalone_contacts: usize,
    pub standalone_by_kind: BTreeMap<Kind, usize>,
    pub unauthorized_payer_contacts: usize,
    pub standalone_pre_episode_contacts: usize,
    pub physical_by_outcome: BTreeMap<Outcome, usize>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Audit {
    pub scope: &'static str,
    pub profile: String,
    pub evidence: Evidence,
    pub capture_ref: String,
    pub physical_contacts: usize,
    pub arms: BTreeMap<Arm, ArmTotals>,
    pub candidate_contact_margin_met: Option<bool>,
}

type Pair<'a> = (Arm, &'a str);

pub(crate) fn reconcile_with_root_proof_basis(
    policy: &PolicyTraces,
    meter: &Meter,
    plan: &AllocationPlan,
    basis: &ProofBasis,
) -> Result<Audit, String> {
    reconcile_inputs(policy, meter, plan, Some(basis))
}

pub(crate) fn reconcile(
    policy: &PolicyTraces,
    meter: &Meter,
    plan: &AllocationPlan,
) -> Result<Audit, String> {
    reconcile_inputs(policy, meter, plan, None)
}

fn reconcile_inputs(
    policy: &PolicyTraces,
    meter: &Meter,
    plan: &AllocationPlan,
    basis: Option<&ProofBasis>,
) -> Result<Audit, String> {
    if policy.schema != POLICY_SCHEMA
        || meter.schema != METER_SCHEMA
        || plan.schema != ALLOCATION_SCHEMA
        || !reference(&policy.profile)
        || policy.profile != meter.profile
        || policy.profile != plan.profile
        || !reference(&meter.capture_ref)
    {
        return Err("missing or inconsistent schema, profile or capture reference".into());
    }

    let arms: BTreeSet<_> = policy.arms.iter().copied().collect();
    let roots: BTreeSet<_> = policy.roots.iter().map(String::as_str).collect();
    if arms.len() != policy.arms.len()
        || !arms.contains(&Arm::Candidate)
        || !arms.contains(&Arm::ScheduleBroadcast)
        || roots.is_empty()
        || roots.len() != policy.roots.len()
        || roots.iter().any(|root| !reference(root))
    {
        return Err("invalid or duplicate frozen root or arm inventory".into());
    }
    let expected = index_policy_rows(policy, &arms, &roots)?;

    let plan_rows = index_allocations(plan)?;
    let mut totals: BTreeMap<_, ArmTotals> = arms
        .iter()
        .map(|arm| (*arm, ArmTotals::default()))
        .collect();
    let mut captured = BTreeMap::new();
    let mut ordinals = BTreeMap::new();
    let mut actual: BTreeMap<Pair<'_>, Vec<Contact>> = BTreeMap::new();
    for event in &meter.requests {
        if captured.insert(event.id.as_str(), event).is_some() {
            return Err(format!("duplicate request ID {}", event.id));
        }
        let root = event.root.as_deref();
        if !arms.contains(&event.payer)
            || root.is_some_and(|root| !roots.contains(root))
            || !reference(&event.id)
            || !reference(&event.operation)
            || !reference(&event.endpoint)
        {
            return Err(format!(
                "{}: invalid captured request fields or scope",
                event.id
            ));
        }
        let ordinal = ordinals
            .entry((
                event.payer,
                root,
                event.kind,
                &event.operation,
                &event.endpoint,
            ))
            .or_insert(0_u32);
        if ordinal.checked_add(1) != Some(event.attempt) {
            return Err(format!("{}: invalid attempt ordinal", event.id));
        }
        *ordinal = event.attempt;
        if event.kind.is_policy_contact() {
            let root = root
                .filter(|_| event.phase == Phase::DuringEpisode)
                .ok_or_else(|| {
                    format!(
                        "{}: ordinary policy lookup requires an in-episode root",
                        event.id
                    )
                })?;
            actual
                .entry((event.payer, root))
                .or_default()
                .push(Contact {
                    id: event.id.clone(),
                    kind: event.kind,
                    endpoint: event.endpoint.clone(),
                });
        }

        let allocation = plan_rows
            .get(event.id.as_str())
            .ok_or_else(|| format!("{}: missing allocation", event.id))?;
        accumulate(event, allocation, &mut totals)?;
    }
    if plan_rows.keys().any(|id| !captured.contains_key(id)) {
        return Err("allocation includes an unmetered request".into());
    }
    for (pair, row) in expected {
        if row.attempts.as_slice() != actual.remove(&pair).as_deref().unwrap_or_default() {
            return Err(format!(
                "{} {:?}: ordered policy attempts differ from the meter",
                row.root, row.arm
            ));
        }
    }
    let scope = if let Some(basis) = basis {
        if !plan.zero_incremental_proof.is_empty() {
            return Err("root proof basis requires an empty legacy proof inventory".into());
        }
        validate_root_proof_basis(policy, basis, &captured, &plan_rows)?;
        "h1_request_accounting_with_root_proof_basis"
    } else {
        validate_proof_inventory(policy, plan, &totals)?;
        "h1_request_accounting_reconciled_for_supplied_inputs"
    };

    let candidate_contacts = totals[&Arm::Candidate].standalone_contacts;
    let broadcast = &totals[&Arm::ScheduleBroadcast];
    let margin = (roots.len() == 12
        && broadcast.standalone_contacts == 26
        && broadcast.standalone_by_kind.get(&Kind::Schedule) == Some(&26))
    .then_some(candidate_contacts <= 18);
    Ok(Audit {
        scope,
        profile: policy.profile.clone(),
        evidence: meter.evidence,
        capture_ref: meter.capture_ref.clone(),
        physical_contacts: meter.requests.len(),
        arms: totals,
        candidate_contact_margin_met: margin,
    })
}

fn validate_root_proof_basis(
    policy: &PolicyTraces,
    basis: &ProofBasis,
    captured: &BTreeMap<&str, &MeterEvent>,
    allocations: &BTreeMap<&str, &Allocation>,
) -> Result<(), String> {
    if basis.schema != PROOF_BASIS_SCHEMA || basis.profile != policy.profile {
        return Err("root proof basis schema or profile mismatch".into());
    }
    let mut missing: BTreeSet<_> = policy
        .rows
        .iter()
        .filter(|row| row.relied_on_proof)
        .map(|row| (row.arm, row.root.as_str()))
        .collect();
    let mut observed = BTreeSet::new();
    let mut proof_uses = BTreeSet::new();
    for row in &basis.rows {
        let pair = (row.arm, row.root.as_str());
        if !observed.insert(pair) {
            return Err("duplicate root proof basis".into());
        }
        if !missing.remove(&pair) {
            return Err("root proof basis has no matching reliant policy row".into());
        }
        if !reference(&row.proof_use_ref) || !proof_uses.insert((row.arm, &row.proof_use_ref)) {
            return Err("missing or duplicate proof use reference".into());
        }
        if let Some(existing) = &row.existing
            && (!reference(&existing.inventory_ref) || !reference(&existing.equivalent_access_ref))
        {
            return Err(
                "existing proof requires inventory and equivalent-access references".into(),
            );
        }
        let mut requests = BTreeSet::new();
        let mut delivered = false;
        for id in &row.requests {
            if !requests.insert(id) {
                return Err("duplicate proof request in a root basis".into());
            }
            let event = captured
                .get(id.as_str())
                .ok_or("root proof basis cites an unmetered request")?;
            if event.root.as_deref() != Some(row.root.as_str())
                || matches!(event.kind, Kind::Schedule | Kind::Advisory)
            {
                return Err("proof request requires a matching root and proof-capable kind".into());
            }
            if !allocations[id.as_str()].beneficiaries.contains(&row.arm) {
                return Err("proof request not allocated to the proof-reliant arm".into());
            }
            delivered |= event.authorization == Authorization::Current
                && event.outcome == Outcome::Delivered;
        }
        if row.existing.is_none() && !delivered {
            return Err("root proof basis has no authorized delivery or existing inventory".into());
        }
    }
    if !missing.is_empty() {
        return Err("missing root proof basis for a proof-reliant policy row".into());
    }
    Ok(())
}

fn index_policy_rows<'a>(
    policy: &'a PolicyTraces,
    arms: &BTreeSet<Arm>,
    roots: &BTreeSet<&str>,
) -> Result<BTreeMap<Pair<'a>, &'a PolicyRow>, String> {
    let mut index = BTreeMap::new();
    for row in &policy.rows {
        if !arms.contains(&row.arm)
            || !roots.contains(row.root.as_str())
            || index.insert((row.arm, row.root.as_str()), row).is_some()
        {
            return Err("policy traces must contain a complete root and arm matrix".into());
        }
    }
    if index.len() != roots.len() * arms.len() {
        return Err("policy traces must contain a complete root and arm matrix".into());
    }
    Ok(index)
}

fn index_allocations(plan: &AllocationPlan) -> Result<BTreeMap<&str, &Allocation>, String> {
    let mut index = BTreeMap::new();
    for row in &plan.rows {
        if index.insert(row.request_id.as_str(), row).is_some() {
            return Err(format!("duplicate allocation for {}", row.request_id));
        }
    }
    Ok(index)
}

fn accumulate(
    event: &MeterEvent,
    allocation: &Allocation,
    totals: &mut BTreeMap<Arm, ArmTotals>,
) -> Result<(), String> {
    let beneficiaries: BTreeSet<_> = allocation.beneficiaries.iter().copied().collect();
    if beneficiaries.len() != allocation.beneficiaries.len() {
        return Err(format!("{}: duplicate beneficiary", event.id));
    }
    if !beneficiaries.contains(&event.payer) {
        return Err(format!("{}: allocation omits the request payer", event.id));
    }
    if event.kind.is_policy_contact() && beneficiaries.len() != 1 {
        return Err(format!(
            "{}: ordinary policy lookup cannot have a shared allocation",
            event.id
        ));
    }
    let payer = totals
        .get_mut(&event.payer)
        .expect("captured payer verified");
    payer.physical_payer_contacts += 1;
    payer.unauthorized_payer_contacts += usize::from(event.authorization == Authorization::Denied);
    *payer.physical_by_outcome.entry(event.outcome).or_default() += 1;
    for beneficiary in beneficiaries {
        let arm = totals
            .get_mut(&beneficiary)
            .ok_or_else(|| format!("{}: unknown allocation beneficiary", event.id))?;
        arm.standalone_contacts += 1;
        *arm.standalone_by_kind.entry(event.kind).or_default() += 1;
        arm.standalone_pre_episode_contacts += usize::from(event.phase == Phase::BeforeEpisode);
    }
    Ok(())
}

fn validate_proof_inventory(
    policy: &PolicyTraces,
    plan: &AllocationPlan,
    totals: &BTreeMap<Arm, ArmTotals>,
) -> Result<(), String> {
    let mut inventory = BTreeSet::new();
    for entry in &plan.zero_incremental_proof {
        if !totals.contains_key(&entry.arm)
            || !inventory.insert(entry.arm)
            || !reference(&entry.inventory_ref)
            || !reference(&entry.equivalent_access_ref)
        {
            return Err("invalid or duplicate proof inventory basis".into());
        }
    }
    for row in policy.rows.iter().filter(|row| row.relied_on_proof) {
        if totals[&row.arm]
            .standalone_by_kind
            .keys()
            .all(|kind| kind.is_policy_contact())
            && !inventory.contains(&row.arm)
        {
            return Err(format!(
                "{:?}: zero incremental proof cost requires an explicit equivalent-access inventory",
                row.arm
            ));
        }
    }
    Ok(())
}

fn reference(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

impl Kind {
    pub(crate) fn is_policy_contact(self) -> bool {
        matches!(self, Self::Schedule | Self::Advisory | Self::Registry)
    }
}

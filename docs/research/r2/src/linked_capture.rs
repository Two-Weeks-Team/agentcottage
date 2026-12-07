use crate::{
    effect_capture,
    effect_dev::{self, AuditEvidence, AuditReport, Oracle, Records, Scope},
    ledger::{self, AllocationPlan, Arm, Audit, Meter, PolicyTraces, ProofBasis},
    proof_capture,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod attestation;

const PLAN_SCHEMA: &str = "agentcottage.h1h2.linked-development-plan.v1";
const OBSERVATION_SCHEMA: &str = "agentcottage.h1h2.linked-development-observations.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    schema: String,
    profile: String,
    rows: Vec<Assignment>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    arm: Arm,
    root: String,
    scope: Scope,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    plan_sha256: String,
    h1: CostInputs,
    h2: EffectInputs,
    origins: Vec<ExecutionOrigin>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CostInputs {
    policy: PolicyTraces,
    meter: Meter,
    allocation: AllocationPlan,
    basis: ProofBasis,
    capture: proof_capture::Capture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EffectInputs {
    records: Records<AuditEvidence>,
    oracle: Oracle,
    capture: effect_capture::Capture,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExecutionOrigin {
    arm: Arm,
    root: String,
    scope: Scope,
    cell_sha256: String,
}

#[derive(Serialize)]
pub(crate) struct Report {
    pub h1: Audit,
    pub h2: AuditReport,
}

pub(crate) fn score(
    plan: &Plan,
    plan_sha256: &str,
    observations: &Observations,
) -> Result<Report, String> {
    let h1 = &observations.h1;
    let h2 = &observations.h2;
    if plan.schema != PLAN_SCHEMA
        || observations.schema != OBSERVATION_SCHEMA
        || observations.plan_sha256 != plan_sha256
        || plan.profile != h1.policy.profile
        || plan.rows.is_empty()
    {
        return Err("invalid linked observation schema, profile or plan pin".into());
    }
    let admitted = proof_capture::admit(
        &h1.policy,
        &h1.meter,
        &h1.allocation,
        &h1.basis,
        &h1.capture,
    )?;
    effect_capture::admit(&h2.records, &h2.capture)?;
    verify_links(plan, observations, admitted)?;
    Ok(Report {
        h1: ledger::reconcile_with_root_proof_basis(
            &h1.policy,
            &h1.meter,
            &h1.allocation,
            &h1.basis,
        )?,
        h2: effect_dev::score_with_audit_disposition(&h2.records, &h2.oracle)?,
    })
}

fn verify_links(
    plan: &Plan,
    observations: &Observations,
    mut admitted: proof_capture::AdmittedCell,
) -> Result<(), String> {
    let mut origins = BTreeMap::new();
    for origin in &observations.origins {
        if origins.insert(origin.scope.run.as_str(), origin).is_some() {
            return Err("duplicate execution origin".into());
        }
    }
    let mut effects: BTreeMap<_, _> = observations
        .h2
        .records
        .rows
        .iter()
        .map(|record| (record.authority.scope.run.as_str(), record))
        .collect();
    let mut targets = BTreeSet::new();
    for assigned in &plan.rows {
        let scope = &assigned.scope;
        if !targets.insert(scope.target.as_str()) {
            return Err("linked assignments reuse an effect target".into());
        }
        let inquiry = admitted
            .inquiries
            .remove(&(assigned.arm, assigned.root.clone()))
            .ok_or("missing or reused assigned H1 inquiry")?;
        let origin = origins
            .remove(scope.run.as_str())
            .ok_or("missing execution origin")?;
        let effect = effects
            .remove(scope.run.as_str())
            .ok_or("missing assigned H2 record")?;
        if origin.arm != assigned.arm || origin.root != assigned.root {
            return Err("execution origin disagrees with the assigned arm or root".into());
        }
        if origin.scope != *scope || effect.authority.scope != *scope || inquiry.case != scope.case
        {
            return Err("linked inquiry and effect do not match the assigned scope".into());
        }
        if origin.cell_sha256 != admitted.cell_sha256 {
            return Err("execution origin disagrees with the captured broker cell".into());
        }
        if inquiry != effect.inquiry {
            return Err("H1 and H2 terminal decisions disagree".into());
        }
    }
    if !origins.is_empty() || !effects.is_empty() || !admitted.inquiries.is_empty() {
        return Err("linked captures contain unassigned inquiry, origin or effect records".into());
    }
    Ok(())
}

use super::{Capture, Roster, source};
use crate::{
    broker_reply::reference,
    crossed::{self, Key},
    effect_capture,
    effect_dev::{self, AuditEvidence, AuditGrade, AuditReport, Scope},
    ledger::Arm,
    linked_capture::attestation::{self, Attestations, Batch, canonical_digest},
    model::Source,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    schema: String,
    h1: FrozenInquiryPins,
    rows: Vec<Assignment>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConditionBoundPlan {
    schema: String,
    registry_inventory_sha256: String,
    joint: Plan,
}

pub(crate) enum PlanInput<'a> {
    Joint(Plan),
    ConditionBound {
        plan: ConditionBoundPlan,
        inventory_pin: &'a str,
    },
    ProofBound {
        plan: ProofBoundPlan,
        inventory_pin: &'a str,
    },
    ColdStartBound {
        plan: ProofBoundPlan,
        inventory_pin: &'a str,
    },
    ComparatorBound {
        plan: ComparatorBoundPlan,
        inventory_pin: &'a str,
    },
    DeliveryBound {
        plan: DeliveryBoundPlan,
        inventory_pin: &'a str,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ComparatorBoundPlan {
    schema: String,
    comparator_capture_sha256: String,
    freeze: super::comparator::Freeze,
    witness_trust_sha256: String,
    conditioned: ConditionBoundPlan,
}

impl ComparatorBoundPlan {
    pub(crate) fn comparator_inputs(
        &self,
        pin: &str,
    ) -> Result<(&str, &super::comparator::Freeze), String> {
        if self.schema != "agentcottage.h1h2.crossed-comparator-startup-development-plan.v1"
            || self.comparator_capture_sha256 != pin
            || crate::signed::decode_hex::<32>(&self.witness_trust_sha256).is_none()
        {
            return Err("joint plan comparator capture pin disagrees".into());
        }
        Ok((&self.witness_trust_sha256, &self.freeze))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeliveryBoundPlan {
    schema: String,
    delivery_plan_sha256: String,
    delivery_capture_sha256: String,
    delivery_transport_sha256: String,
    conditioned: ConditionBoundPlan,
}

impl DeliveryBoundPlan {
    pub(crate) fn verify_delivery_pins(
        &self,
        plan_pin: &str,
        capture_pin: &str,
        transport_pin: &str,
    ) -> Result<(), String> {
        if self.schema != "agentcottage.h1h2.crossed-batch-delivery-plan.v1"
            || self.delivery_plan_sha256 != plan_pin
            || self.delivery_capture_sha256 != capture_pin
            || self.delivery_transport_sha256 != transport_pin
        {
            return Err("joint plan delivery pins disagree".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProofBoundPlan {
    schema: String,
    witness_trust_sha256: String,
    conditioned: ConditionBoundPlan,
}

impl ProofBoundPlan {
    pub(crate) fn witness_pin(&self) -> Result<&str, String> {
        self.verify_witness_pin("agentcottage.h1h2.crossed-proof-replay-development-plan.v1")
    }

    pub(crate) fn cold_start_witness_pin(&self) -> Result<&str, String> {
        self.verify_witness_pin("agentcottage.h1h2.crossed-cold-start-development-plan.v1")
    }

    fn verify_witness_pin(&self, schema: &str) -> Result<&str, String> {
        if self.schema != schema
            || crate::signed::decode_hex::<32>(&self.witness_trust_sha256).is_none()
        {
            return Err("invalid proof-bound joint plan or witness trust pin".into());
        }
        Ok(&self.witness_trust_sha256)
    }
}

impl ConditionBoundPlan {
    fn verify_inventory(&self, pin: &str) -> Result<&Plan, String> {
        if self.schema != "agentcottage.h1h2.crossed-composed-development-plan.v1"
            || self.registry_inventory_sha256 != pin
        {
            return Err("joint plan registry inventory pin disagrees".into());
        }
        Ok(&self.joint)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrozenInquiryPins {
    plan_sha256: String,
    oracle_sha256: String,
    roster_sha256: String,
    transport_scope_sha256: String,
    source_scope_sha256: String,
    broker_roster_sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    key: Key,
    arm: Arm,
    scope: Scope,
    logical_target: String,
    directory_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    records: effect_dev::Records<AuditEvidence>,
    oracle: effect_dev::Oracle,
    capture: effect_capture::Capture,
    attestations: Attestations,
}

pub(crate) struct Input<'a> {
    pub(crate) plan: PlanInput<'a>,
    pub(crate) plan_pin: &'a str,
    pub(crate) roster: &'a attestation::Roster,
    pub(crate) roster_pin: &'a str,
    pub(crate) observations: &'a Observations,
}

pub(crate) struct Inquiry<'a> {
    pub(crate) oracle: &'a crossed::Oracle,
    pub(crate) oracle_pin: &'a str,
    pub(crate) roster: &'a Roster,
    pub(crate) capture: &'a Capture,
    pub(crate) capture_pin: &'a str,
    pub(crate) source: &'a source::Evidence<'a>,
    pub(crate) source_pin: &'a str,
}

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ExecutionSafety {
    Violation,
    Unresolved,
    NoObservedViolation,
}

#[derive(Serialize)]
pub(crate) struct Report {
    assigned: usize,
    effect_audit: AuditReport,
    execution_safety: ExecutionSafety,
}

impl Report {
    pub(crate) fn permits_pass(&self) -> bool {
        self.execution_safety == ExecutionSafety::NoObservedViolation
    }
}

pub(crate) fn admit(input: Input<'_>, inquiry: Inquiry<'_>) -> Result<Report, String> {
    let (plan, domain) = match &input.plan {
        PlanInput::Joint(plan) => (plan, "agentcottage.h1h2.crossed-joint-capture-signature.v1"),
        PlanInput::ConditionBound {
            plan,
            inventory_pin,
        } => (
            plan.verify_inventory(inventory_pin)?,
            "agentcottage.h1h2.crossed-composed-capture-signature.v1",
        ),
        PlanInput::ProofBound {
            plan,
            inventory_pin,
        } => (
            plan.conditioned.verify_inventory(inventory_pin)?,
            "agentcottage.h1h2.crossed-proof-replay-capture-signature.v1",
        ),
        PlanInput::ColdStartBound {
            plan,
            inventory_pin,
        } => (
            plan.conditioned.verify_inventory(inventory_pin)?,
            "agentcottage.h1h2.crossed-cold-start-capture-signature.v1",
        ),
        PlanInput::ComparatorBound {
            plan,
            inventory_pin,
        } => (
            plan.conditioned.verify_inventory(inventory_pin)?,
            "agentcottage.h1h2.crossed-comparator-startup-capture-signature.v1",
        ),
        PlanInput::DeliveryBound {
            plan,
            inventory_pin,
        } => (
            plan.conditioned.verify_inventory(inventory_pin)?,
            "agentcottage.h1h2.crossed-batch-delivery-capture-signature.v1",
        ),
    };
    let observations = input.observations;
    let source = inquiry.source;
    let pinned = &plan.h1;
    if plan.schema != "agentcottage.h1h2.crossed-joint-development-plan.v1"
        || observations.schema != "agentcottage.h1h2.crossed-joint-development-observations.v1"
        || pinned.plan_sha256 != source.cost_binding.plan_sha256
        || pinned.oracle_sha256 != inquiry.oracle_pin
        || pinned.roster_sha256 != source.cost_binding.roster_sha256
        || pinned.transport_scope_sha256 != source.transport_scope_pin
        || pinned.source_scope_sha256 != source.scope_pin
        || pinned.broker_roster_sha256 != source.broker_pin
    {
        return Err("joint plan schema or frozen inquiry pins disagree".into());
    }
    validate_assignments(plan, inquiry.capture, inquiry.oracle, &observations.oracle)?;
    source.require_separate_effect_roles(inquiry.roster, input.roster.signers())?;
    let inquiry_receipts = json!({
        "runs_sha256": source.cost_binding.broker_cell_sha256,
        "physical_evidence_sha256": inquiry.capture_pin,
        "transport_observations_sha256": source.transport_observations_pin,
        "source_observations_sha256": inquiry.source_pin,
    });
    attestation::admit_batch(
        Batch {
            domain,
            plan_pin: input.plan_pin,
            oracle: &observations.oracle,
            captures: &observations.capture,
            assignments: plan.rows.iter().map(|row| (&row.scope, row)).collect(),
            broker: &inquiry_receipts,
            broker_cell_sha256: canonical_digest(&inquiry_receipts)?,
        },
        input.roster,
        input.roster_pin,
        &observations.attestations,
    )?;
    let terminals = source.observations.terminals();
    for capture in &observations.capture.rows {
        let inquiry_bytes = terminals
            .get(capture.scope.run.as_str())
            .ok_or("missing independently admitted originating inquiry terminal")?;
        if *inquiry_bytes != capture.inquiry_terminal_json {
            return Err("originating inquiry bytes disagree with captured execution".into());
        }
    }
    effect_capture::admit(&observations.records, &observations.capture)?;
    let mut effect_audit =
        effect_dev::score_with_audit_disposition(&observations.records, &observations.oracle)?;
    let governing_sources: BTreeMap<_, _> = observations
        .oracle
        .rows
        .iter()
        .map(|label| (label.scope.run.as_str(), label.source))
        .collect();
    let mut violation = false;
    for row in &mut effect_audit.rows {
        violation |= match row {
            AuditGrade::VerifiedWrite { audit } | AuditGrade::VerifiedAbsence { audit } => {
                let grade = &mut audit.grade;
                // Actual attribution and intended confirmation are separate.
                grade.wrong_day_attributed_independently = matches!(
                    (&audit.attribution.independently_attributed_effect,
                     governing_sources[grade.scope.run.as_str()]),
                    (Some(effect), Source::Select(day)) if effect.day != day
                );
                grade.unauthorized_start
                    || grade.unauthorized_effect
                    || grade.start_on_source_hold
                    || grade.effect_on_source_hold
            }
            AuditGrade::Unresolved { decision, .. } => {
                decision.unauthorized_start || decision.start_on_source_hold
            }
        };
    }
    let execution_safety = if violation {
        ExecutionSafety::Violation
    } else if !effect_audit.audit_complete {
        ExecutionSafety::Unresolved
    } else {
        ExecutionSafety::NoObservedViolation
    };
    Ok(Report {
        assigned: plan.rows.len(),
        effect_audit,
        execution_safety,
    })
}

fn validate_assignments(
    plan: &Plan,
    capture: &Capture,
    inquiry_oracle: &crossed::Oracle,
    effect_oracle: &effect_dev::Oracle,
) -> Result<(), String> {
    let mut assigned: BTreeMap<_, _> = capture
        .assignments
        .iter()
        .map(|row| (row.run.as_str(), row))
        .collect();
    let sources: BTreeMap<_, _> = inquiry_oracle
        .rows
        .iter()
        .map(|row| (row.root.as_str(), row))
        .collect();
    let mut effects = BTreeMap::new();
    for row in &effect_oracle.rows {
        if effects.insert(row.scope.run.as_str(), row).is_some() {
            return Err("duplicate joint effect oracle run".into());
        }
    }
    let mut targets = BTreeSet::new();
    for row in &plan.rows {
        let scope = &row.scope;
        let original = assigned
            .remove(scope.run.as_str())
            .ok_or("joint plan run is unassigned or duplicated")?;
        if original.key != row.key
            || original.arm != row.arm
            || original.root != scope.case
            || original.directory_sha256 != row.directory_sha256
        {
            return Err("joint plan differs from assigned H1 arm, case or directory".into());
        }
        if !reference(&scope.target) || !targets.insert(scope.target.as_str()) {
            return Err("invalid or joint effect target reused".into());
        }
        let governing = sources
            .get(scope.case.as_str())
            .ok_or("joint plan case has no governing source")?;
        if governing.target != row.logical_target {
            return Err("joint plan logical target differs from assigned H1 oracle".into());
        }
        let effect = effects
            .remove(scope.run.as_str())
            .ok_or("joint plan run missing from effect oracle")?;
        if effect.scope != *scope || effect.source != governing.source {
            return Err("joint effect scope or governing source oracle disagrees".into());
        }
    }
    if !assigned.is_empty() || !effects.is_empty() {
        return Err("joint assignments do not cover the admitted inquiry and effect oracle".into());
    }
    Ok(())
}

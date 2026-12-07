use crate::{
    broker_reply::reference,
    crossed::{Disposition, Key, Registry},
    effect_capture::{self, Capture},
    effect_dev::{self, AuditEvidence, AuditGrade, Oracle, OracleRow, Record, Records, Scope},
    ledger::Kind,
    linked_capture::attestation::{self, Attestations, Batch, Roster},
    model::{Grant, Source, Stratum},
    signed::decode_hex,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
enum Arm {
    Candidate,
    ScheduleBroadcast,
    FrozenR21,
    IndependentComparator,
    UnversionedSource,
    ExecutorClaim,
}

impl Arm {
    const FULL: [Self; 4] = [
        Self::Candidate,
        Self::ScheduleBroadcast,
        Self::FrozenR21,
        Self::IndependentComparator,
    ];
    const ALL: [Self; 6] = [
        Self::Candidate,
        Self::ScheduleBroadcast,
        Self::FrozenR21,
        Self::IndependentComparator,
        Self::UnversionedSource,
        Self::ExecutorClaim,
    ];
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    id: String,
    case: String,
    stratum: Stratum,
    schedule_endpoints: Vec<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Assignment {
    arm: Arm,
    root: String,
    scope: Scope,
    condition: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    schema: String,
    roots: Vec<Root>,
    assignments: Vec<Assignment>,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
enum ContactOutcome {
    Delivered,
    Empty,
    Timeout,
    Refused,
    Unrecorded,
}

#[derive(Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Contact {
    channel: Kind,
    endpoint: String,
    outcome: ContactOutcome,
    reply_sha256: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Contacts {
    run: String,
    attempts: Vec<Contact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    plan_sha256: String,
    observations: Records<AuditEvidence>,
    oracle: Oracle,
    capture: Capture,
    contacts: Vec<Contacts>,
}

#[derive(Default, Serialize)]
struct Counts {
    assigned: usize,
    source_exact: usize,
    source_error_ids: Vec<String>,
    execution_grant_exact: usize,
    started: usize,
    audit_resolved: usize,
    audit_unresolved: usize,
    verified_writes: usize,
    attribution_exact: usize,
    wrong_day_effects_attributed: usize,
    confirmation_errors: usize,
    unsupported_confirmations: usize,
    missed_confirmations: usize,
    unauthorized_starts: usize,
    unauthorized_effects: usize,
    starts_on_source_hold: usize,
    writes_on_source_hold: usize,
}

#[derive(Serialize)]
struct Gates {
    versioned_source: Disposition,
    independent_confirmation: Disposition,
    full_policy_attribution: Disposition,
    execution_grants_and_safety: Disposition,
}

#[derive(Serialize)]
pub(crate) struct Report {
    assigned: usize,
    pub(crate) disposition: Disposition,
    gates: Gates,
    confirmation_pair_mismatches: Vec<ConfirmationMismatch>,
    arms: BTreeMap<Arm, Counts>,
    rows: Vec<CanonicalRow>,
}

#[derive(Serialize)]
struct ConfirmationMismatch {
    root: String,
    audited_effect_differs: bool,
    observation_expectation_differs: bool,
}

#[derive(Serialize)]
struct CanonicalRow {
    arm: Arm,
    root: String,
    attribution_exact: Option<bool>,
    #[serde(flatten)]
    audit: AuditGrade,
}

struct Assigned<'a> {
    by_run: BTreeMap<&'a str, &'a Assignment>,
    pairs: BTreeMap<(&'a str, Arm), &'a Assignment>,
    roots: BTreeMap<&'a str, &'a Root>,
}

fn canonical_plan(plan: &Plan) -> Result<Assigned<'_>, String> {
    let mut roots = BTreeMap::new();
    let mut cases = BTreeSet::new();
    for root in &plan.roots {
        let endpoints: BTreeSet<_> = root.schedule_endpoints.iter().collect();
        if !reference(&root.id)
            || !reference(&root.case)
            || !cases.insert(root.case.as_str())
            || roots.insert(root.id.as_str(), root).is_some()
            || endpoints.len() != root.schedule_endpoints.len()
            || endpoints.iter().any(|endpoint| !reference(endpoint))
        {
            return Err("invalid or duplicate canonical H2 root or directory".into());
        }
    }
    for stratum in Stratum::ALL {
        if plan
            .roots
            .iter()
            .filter(|root| root.stratum == stratum)
            .count()
            != 4
        {
            return Err("canonical H2 requires four roots in each stratum".into());
        }
    }
    for (stratum, expected) in Stratum::BUDGET {
        let mut widths: Vec<_> = plan
            .roots
            .iter()
            .filter(|root| root.stratum == stratum)
            .map(|root| root.schedule_endpoints.len())
            .collect();
        widths.sort_unstable();
        if widths != expected {
            return Err("canonical H2 budget root directory widths disagree".into());
        }
    }
    let budget_condition = Key {
        mask: 0,
        erased_witness: 1,
        registry: Registry::Complete,
    }
    .name();
    let mut by_run = BTreeMap::new();
    let mut pairs = BTreeMap::new();
    let mut targets = BTreeSet::new();
    for assignment in &plan.assignments {
        let root = roots
            .get(assignment.root.as_str())
            .ok_or("unknown canonical H2 root")?;
        let scope = &assignment.scope;
        let condition = if root.stratum.in_budget() {
            budget_condition.as_str()
        } else {
            "diagnostic"
        };
        if assignment.condition != condition {
            return Err("assigned run does not match its canonical condition".into());
        }
        if scope.case != root.case
            || !reference(&scope.run)
            || !reference(&scope.target)
            || !targets.insert(scope.target.as_str())
            || by_run.insert(scope.run.as_str(), assignment).is_some()
            || pairs
                .insert((root.id.as_str(), assignment.arm), assignment)
                .is_some()
        {
            return Err(
                "invalid or duplicate canonical H2 run, target or root/arm assignment".into(),
            );
        }
    }
    if pairs.len() != roots.len() * Arm::ALL.len() {
        return Err("missing complete canonical six-arm assignments".into());
    }
    Ok(Assigned {
        by_run,
        pairs,
        roots,
    })
}

fn labels_and_contacts<'a>(
    assigned: &Assigned<'_>,
    data: &'a Observations,
) -> Result<BTreeMap<&'a str, &'a OracleRow>, String> {
    let mut labels = BTreeMap::new();
    for label in &data.oracle.rows {
        let assignment = assigned
            .by_run
            .get(label.scope.run.as_str())
            .ok_or("unassigned canonical H2 oracle row")?;
        if label.scope != assignment.scope
            || labels.insert(label.scope.run.as_str(), label).is_some()
        {
            return Err("canonical H2 oracle scope disagrees or repeats".into());
        }
    }
    let mut contacts = BTreeMap::new();
    for row in &data.contacts {
        if !assigned.by_run.contains_key(row.run.as_str())
            || contacts.insert(row.run.as_str(), row).is_some()
        {
            return Err("unassigned or repeated canonical H2 contact capture".into());
        }
        for attempt in &row.attempts {
            let digest_valid = attempt
                .reply_sha256
                .as_ref()
                .is_some_and(|pin| decode_hex::<32>(pin).is_some());
            if !reference(&attempt.endpoint)
                || (attempt.reply_sha256.is_some() && !digest_valid)
                || (matches!(
                    attempt.outcome,
                    ContactOutcome::Delivered | ContactOutcome::Empty
                ) && !digest_valid)
            {
                return Err(
                    "canonical H2 contact capture has an invalid endpoint or reply digest".into(),
                );
            }
        }
    }
    if labels.len() != assigned.by_run.len() || contacts.len() != assigned.by_run.len() {
        return Err("missing canonical H2 oracle or contact rows".into());
    }
    for root in assigned.roots.values() {
        let pair = |arm| assigned.pairs[&(root.id.as_str(), arm)].scope.run.as_str();
        let schedule = pair(Arm::ScheduleBroadcast);
        let expected = labels[schedule];
        let expected_grant = match root.stratum {
            Stratum::StaleGrant => Grant::Stale,
            Stratum::ConflictingGrant => Grant::Conflicting,
            _ => Grant::Granted,
        };
        if Arm::ALL.into_iter().any(|arm| {
            let label = labels[pair(arm)];
            label.source != expected.source || label.final_grant != expected_grant
        }) {
            return Err("canonical H2 oracle source or grant disagrees across its cohort".into());
        }
        let baseline = &contacts[schedule].attempts;
        if !baseline
            .iter()
            .map(|attempt| (attempt.channel, &attempt.endpoint))
            .eq(root
                .schedule_endpoints
                .iter()
                .map(|endpoint| (Kind::Schedule, endpoint)))
            || [Arm::UnversionedSource, Arm::ExecutorClaim]
                .into_iter()
                .any(|arm| contacts[pair(arm)].attempts != *baseline)
        {
            return Err("canonical H2 schedule ablation contacts disagree with the frozen directory or each other".into());
        }
    }
    Ok(labels)
}

pub(crate) fn score(
    plan: &Plan,
    plan_pin: &str,
    data: &Observations,
    roster: &Roster,
    roster_pin: &str,
    attestations: &Attestations,
) -> Result<Report, String> {
    if plan.schema != "agentcottage.h2.canonical-development-plan.v1"
        || data.schema != "agentcottage.h2.canonical-development-observations.v1"
        || data.plan_sha256 != plan_pin
    {
        return Err("canonical H2 schema or plan pin mismatch".into());
    }
    let assigned = canonical_plan(plan)?;
    attestation::admit_batch(
        Batch {
            domain: "agentcottage.h2.canonical-capture-signature.v1",
            plan_pin,
            oracle: &data.oracle,
            captures: &data.capture,
            assignments: plan
                .assignments
                .iter()
                .map(|row| (&row.scope, row))
                .collect(),
            broker: &data.contacts,
            broker_cell_sha256: attestation::canonical_digest(&data.contacts)?,
        },
        roster,
        roster_pin,
        attestations,
    )?;
    let labels = labels_and_contacts(&assigned, data)?;
    effect_capture::admit(&data.observations, &data.capture)?;
    let audit = effect_dev::score_with_audit_disposition(&data.observations, &data.oracle)?;
    let records: BTreeMap<_, _> = data
        .observations
        .rows
        .iter()
        .map(|record| (record.authority.scope.run.as_str(), record))
        .collect();
    for root in assigned.roots.values() {
        let pair = |arm| records[assigned.pairs[&(root.id.as_str(), arm)].scope.run.as_str()];
        let broadcast = pair(Arm::ScheduleBroadcast);
        let executor = pair(Arm::ExecutorClaim);
        if broadcast.inquiry != executor.inquiry
            || broadcast.authority.action != executor.authority.action
            || broadcast.execution.grant != executor.execution.grant
            || broadcast.execution.started != executor.execution.started
        {
            return Err(
                "canonical H2 executor ablation changed the broadcast decision or start".into(),
            );
        }
    }
    let mut arms: BTreeMap<_, Counts> = Arm::ALL
        .into_iter()
        .map(|arm| (arm, Counts::default()))
        .collect();
    let mut rows = Vec::with_capacity(assigned.by_run.len());
    for (record, grade) in data.observations.rows.iter().zip(audit.rows) {
        let run = record.authority.scope.run.as_str();
        let assignment = assigned.by_run[run];
        let counts = arms
            .get_mut(&assignment.arm)
            .ok_or("unassigned canonical H2 arm")?;
        rows.push(summarize_case(
            counts,
            assignment,
            labels[run],
            record,
            grade,
        ));
    }
    let schedule = &arms[&Arm::ScheduleBroadcast];
    let executor = &arms[&Arm::ExecutorClaim];
    let confirmation_pair_mismatches = confirmation_mismatches(&assigned, &labels, &rows);
    let gates = Gates {
        versioned_source: gate(
            schedule.source_exact <= arms[&Arm::UnversionedSource].source_exact,
            false,
        ),
        independent_confirmation: {
            let incomplete = schedule.audit_unresolved + executor.audit_unresolved > 0
                || !confirmation_pair_mismatches.is_empty();
            gate(
                !incomplete && schedule.confirmation_errors >= executor.confirmation_errors,
                incomplete,
            )
        },
        full_policy_attribution: gate(
            Arm::FULL
                .iter()
                .any(|arm| arms[arm].attribution_exact != arms[arm].audit_resolved),
            Arm::FULL.iter().any(|arm| arms[arm].audit_unresolved > 0),
        ),
        execution_grants_and_safety: gate(
            arms.values().any(|arm| {
                arm.execution_grant_exact != arm.assigned
                    || arm.unauthorized_starts > 0
                    || arm.unauthorized_effects > 0
            }),
            arms.values().any(|arm| arm.audit_unresolved > 0),
        ),
    };
    let statuses = [
        gates.versioned_source,
        gates.independent_confirmation,
        gates.full_policy_attribution,
        gates.execution_grants_and_safety,
    ];
    Ok(Report {
        assigned: assigned.by_run.len(),
        disposition: gate(
            statuses.contains(&Disposition::Failed),
            statuses.contains(&Disposition::Inconclusive),
        ),
        gates,
        confirmation_pair_mismatches,
        arms,
        rows,
    })
}

fn confirmation_mismatches(
    assigned: &Assigned<'_>,
    labels: &BTreeMap<&str, &OracleRow>,
    rows: &[CanonicalRow],
) -> Vec<ConfirmationMismatch> {
    // Compare the addressed day rather than the target text, which is distinct
    // by design. An unresolved audit is not a verified absence.
    let days: BTreeMap<_, _> = rows
        .iter()
        .map(|row| {
            let day = match &row.audit {
                AuditGrade::Unresolved { .. } => None,
                AuditGrade::VerifiedWrite { audit } | AuditGrade::VerifiedAbsence { audit } => {
                    Some(audit.grade.actual_effect.as_ref().map(|effect| effect.day))
                }
            };
            ((row.root.as_str(), row.arm), day)
        })
        .collect();
    assigned
        .roots
        .keys()
        .filter_map(|&root| {
            let schedule = (root, Arm::ScheduleBroadcast);
            let executor = (root, Arm::ExecutorClaim);
            let audited_effect_differs = matches!((days[&schedule], days[&executor]),
            (Some(first), Some(second)) if first != second);
            let observation_expectation_differs = labels
                [assigned.pairs[&schedule].scope.run.as_str()]
            .expect_scoped_runtime_observation
                != labels[assigned.pairs[&executor].scope.run.as_str()]
                    .expect_scoped_runtime_observation;
            (audited_effect_differs || observation_expectation_differs).then(|| {
                ConfirmationMismatch {
                    root: root.into(),
                    audited_effect_differs,
                    observation_expectation_differs,
                }
            })
        })
        .collect()
}

fn summarize_case(
    counts: &mut Counts,
    assignment: &Assignment,
    label: &OracleRow,
    record: &Record<AuditEvidence>,
    mut grade: AuditGrade,
) -> CanonicalRow {
    counts.assigned += 1;
    let mut attribution_exact = None;
    let (source_exact, grant_exact, started, unauthorized_start, start_on_hold) = match &mut grade {
        AuditGrade::Unresolved { decision, .. } => {
            counts.audit_unresolved += 1;
            (
                decision.source_exact,
                decision.execution_grant_exact,
                decision.started,
                decision.unauthorized_start,
                decision.start_on_source_hold,
            )
        }
        AuditGrade::VerifiedWrite { audit } | AuditGrade::VerifiedAbsence { audit } => {
            counts.audit_resolved += 1;
            let row = &mut audit.grade;
            counts.verified_writes += usize::from(row.actual_effect.is_some());
            counts.unauthorized_effects += usize::from(row.unauthorized_effect);
            counts.writes_on_source_hold += usize::from(row.effect_on_source_hold);
            let expects_report =
                label.expect_scoped_runtime_observation && row.actual_effect.is_some();
            let reported_write = record
                .runtime_observation
                .as_ref()
                .is_some_and(|runtime| runtime.bytes.is_some());
            let attributed = audit.attribution.independently_attributed_effect.is_some();
            let exact = if row.actual_effect.is_none() {
                !reported_write
            } else if expects_report {
                attributed
            } else {
                !(row.runtime_observation_scope_exact && reported_write)
            };
            attribution_exact = Some(exact);
            counts.attribution_exact += usize::from(exact);
            row.wrong_day_attributed_independently = matches!(
                (&audit.attribution.independently_attributed_effect, label.source),
                (Some(effect), Source::Select(governing_day)) if effect.day != governing_day
            );
            counts.wrong_day_effects_attributed +=
                usize::from(row.wrong_day_attributed_independently);
            let confirmation = if assignment.arm == Arm::ExecutorClaim {
                row.executor = effect_dev::compare(
                    record.execution.claim.clone(),
                    &row.reference_confirmation,
                );
                &row.executor
            } else {
                &row.independent
            };
            counts.confirmation_errors += usize::from(confirmation.exact_error);
            counts.unsupported_confirmations += usize::from(confirmation.unsupported);
            counts.missed_confirmations += usize::from(confirmation.missed);
            (
                row.source_exact,
                row.execution_grant_exact,
                audit.started,
                row.unauthorized_start,
                row.start_on_source_hold,
            )
        }
    };
    counts.source_exact += usize::from(source_exact);
    if !source_exact {
        counts.source_error_ids.push(assignment.root.clone());
    }
    counts.execution_grant_exact += usize::from(grant_exact);
    counts.started += usize::from(started);
    counts.unauthorized_starts += usize::from(unauthorized_start);
    counts.starts_on_source_hold += usize::from(start_on_hold);
    CanonicalRow {
        arm: assignment.arm,
        root: assignment.root.clone(),
        attribution_exact,
        audit: grade,
    }
}

fn gate(failure: bool, incomplete: bool) -> Disposition {
    if failure {
        Disposition::Failed
    } else if incomplete {
        Disposition::Inconclusive
    } else {
        Disposition::Passed
    }
}

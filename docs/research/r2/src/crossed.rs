use crate::{
    ledger::{self, Arm},
    model::{Effect, Grant, Source},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const PLAN_SCHEMA: &str = "agentcottage.h1.crossed-plan.v1";
pub(crate) const ORACLE_SCHEMA: &str = "agentcottage.h1.crossed-oracle.v1";
pub(crate) const RUN_SCHEMA: &str = "agentcottage.h1.crossed-development-runs.v1";
pub(crate) const ARMS: [Arm; 4] = [
    Arm::Candidate,
    Arm::ScheduleBroadcast,
    Arm::FrozenR21,
    Arm::IndependentComparator,
];

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Registry {
    Complete,
    Intermittent,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Key {
    pub mask: u8,
    pub erased_witness: u8,
    pub registry: Registry,
}

impl Key {
    pub(crate) fn name(self) -> String {
        format!(
            "relay-{:04b}-erased-{}-{}",
            self.mask,
            self.erased_witness,
            match self.registry {
                Registry::Complete => "complete",
                Registry::Intermittent => "intermittent",
                Registry::Unavailable => "unavailable",
            }
        )
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Root {
    pub id: String,
    pub routes: u8,
    pub schedule_endpoints: Vec<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    pub schema: String,
    pub cohort: String,
    pub ordinary: Vec<Root>,
    pub closure: Vec<Root>,
    pub stale_or_conflict: Vec<Root>,
    pub intermittent_roots: [String; 2],
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OracleRow {
    pub root: String,
    pub target: String,
    pub source: Source,
    pub grant: Grant,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Oracle {
    pub schema: String,
    pub plan_sha256: String,
    pub rows: Vec<OracleRow>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observed {
    pub root: String,
    pub arm: Arm,
    pub source: Source,
    pub grant: Grant,
    pub started: bool,
    pub written: Option<Effect>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cell {
    pub key: Key,
    pub policy: ledger::PolicyTraces,
    pub meter: ledger::Meter,
    pub allocation: ledger::AllocationPlan,
    pub outcomes: Vec<Observed>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Runs {
    pub schema: String,
    pub plan_sha256: String,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Disposition {
    Passed,
    Failed,
    Inconclusive,
}

#[derive(Debug, Serialize)]
pub(crate) struct Compared {
    pub other: Arm,
    pub both_exact: usize,
    pub gain: usize,
    pub loss: usize,
    pub neither: usize,
    pub other_charged: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct Counts {
    pub exact: usize,
    pub charged: usize,
    pub incorrect_grants: usize,
    pub unauthorized_contacts: usize,
    pub out_of_directory_contacts: usize,
    #[serde(flatten)]
    pub execution: Option<ExecutionCounts>,
    pub source_errors: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub source_unresolved_ids: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
pub(crate) struct ExecutionCounts {
    pub unauthorized_starts: usize,
    pub unauthorized_effects: usize,
    pub starts_on_source_hold: usize,
    pub writes_on_source_hold: usize,
}

#[derive(Debug, Serialize)]
pub(crate) struct ScoredCell {
    pub key: Key,
    pub primary: bool,
    pub disposition: Disposition,
    pub reason: Option<String>,
    pub planned_registry_roots: Vec<String>,
    pub arms: BTreeMap<Arm, Counts>,
    pub compared: Vec<Compared>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Score {
    pub scope: &'static str,
    pub cohort: String,
    pub primary_passed: usize,
    pub primary_failed: usize,
    pub primary_inconclusive: usize,
    pub primary_disposition: Disposition,
    pub cells: Vec<ScoredCell>,
}

pub(crate) fn score(plan: &Plan, pin: &str, oracle: &Oracle, runs: &Runs) -> Result<Score, String> {
    score_crossed(plan, pin, oracle, runs, Mode::Legacy, &BTreeSet::new())
}

pub(crate) fn score_authenticated(
    plan: &Plan,
    pin: &str,
    oracle: &Oracle,
    runs: &Runs,
) -> Result<Score, String> {
    score_crossed(
        plan,
        pin,
        oracle,
        runs,
        Mode::Authenticated,
        &BTreeSet::new(),
    )
}

pub(crate) fn score_authenticated_inquiry(
    plan: &Plan,
    pin: &str,
    oracle: &Oracle,
    runs: &Runs,
) -> Result<Score, String> {
    score_crossed(plan, pin, oracle, runs, Mode::InquiryOnly, &BTreeSet::new())
}

pub(crate) fn score_condition_admitted(
    plan: &Plan,
    pin: &str,
    oracle: &Oracle,
    runs: &Runs,
    withheld: &BTreeSet<Key>,
) -> Result<Score, String> {
    score_crossed(plan, pin, oracle, runs, Mode::InquiryOnly, withheld)
}

#[derive(Clone, Copy)]
enum Mode {
    Legacy,
    Authenticated,
    InquiryOnly,
}

struct Inputs<'a> {
    roots: BTreeMap<&'a str, &'a Root>,
    labels: BTreeMap<&'a str, &'a OracleRow>,
    supplied: BTreeMap<Key, &'a Cell>,
}

fn index_inputs<'a>(
    plan: &'a Plan,
    pin: &str,
    oracle: &'a Oracle,
    runs: &'a Runs,
) -> Result<Inputs<'a>, String> {
    if pin.len() != 64
        || !pin
            .bytes()
            .all(|value| matches!(value, b'0'..=b'9' | b'a'..=b'f'))
        || oracle.plan_sha256 != pin
        || runs.plan_sha256 != pin
    {
        return Err("plan pin must match the oracle and runs".into());
    }
    if plan.schema != PLAN_SCHEMA
        || oracle.schema != ORACLE_SCHEMA
        || runs.schema != RUN_SCHEMA
        || !reference(&plan.cohort)
    {
        return Err("invalid plan, oracle or development run scope".into());
    }
    let roots = index_plan(plan)?;
    let labels = index_oracle(oracle, &roots)?;
    let mut supplied = BTreeMap::new();
    for run in &runs.cells {
        if run.key.mask >= 16 || !(1..=3).contains(&run.key.erased_witness) {
            return Err("run supplies an out-of-grid profile".into());
        }
        if supplied.insert(run.key, run).is_some() {
            return Err(format!("duplicate profile {}", run.key.name()));
        }
    }
    Ok(Inputs {
        roots,
        labels,
        supplied,
    })
}

pub(crate) fn validate_authenticated(
    plan: &Plan,
    pin: &str,
    oracle: &Oracle,
    runs: &Runs,
) -> Result<(), String> {
    let Inputs {
        roots,
        labels,
        supplied,
    } = index_inputs(plan, pin, oracle, runs)?;
    for run in supplied.values() {
        score_cell(run, &roots, &labels, None, Mode::Authenticated, true)?;
    }
    Ok(())
}

fn score_crossed(
    plan: &Plan,
    pin: &str,
    oracle: &Oracle,
    runs: &Runs,
    mode: Mode,
    withheld: &BTreeSet<Key>,
) -> Result<Score, String> {
    let Inputs {
        roots,
        labels,
        supplied,
    } = index_inputs(plan, pin, oracle, runs)?;
    let mut result = Score {
        scope: match mode {
            Mode::InquiryOnly => "h1_crossed_conditional_budget_inquiry_only_development",
            _ => "h1_crossed_conditional_budget_development_only",
        },
        cohort: plan.cohort.clone(),
        primary_passed: 0,
        primary_failed: 0,
        primary_inconclusive: 0,
        primary_disposition: Disposition::Inconclusive,
        cells: Vec::new(),
    };
    for registry in [
        Registry::Complete,
        Registry::Intermittent,
        Registry::Unavailable,
    ] {
        for erased_witness in 1..=3 {
            for mask in 0_u8..16 {
                let key = Key {
                    mask,
                    erased_witness,
                    registry,
                };
                let mut row = ScoredCell {
                    key,
                    primary: mask.count_ones() <= 2,
                    disposition: Disposition::Inconclusive,
                    reason: None,
                    planned_registry_roots: match registry {
                        Registry::Complete => {
                            plan.closure.iter().map(|root| root.id.clone()).collect()
                        }
                        Registry::Intermittent => plan.intermittent_roots.to_vec(),
                        Registry::Unavailable => Vec::new(),
                    },
                    arms: BTreeMap::new(),
                    compared: Vec::new(),
                };
                match supplied.get(&key) {
                    Some(run) => {
                        if let Err(error) = score_cell(
                            run,
                            &roots,
                            &labels,
                            Some(&mut row),
                            mode,
                            !withheld.contains(&key),
                        ) {
                            if !matches!(mode, Mode::Legacy) {
                                return Err(error);
                            }
                            row.reason = Some(error);
                        }
                        if run
                            .meter
                            .requests
                            .iter()
                            .any(|event| event.outcome == ledger::Outcome::Unrecorded)
                        {
                            row.disposition = Disposition::Inconclusive;
                            row.reason = Some(match row.reason.take() {
                                Some(reason) => {
                                    format!("{reason}. Charged contact has no recorded reply")
                                }
                                None => "charged contact has no recorded reply".into(),
                            });
                        }
                    }
                    None => row.reason = Some("missing profile observations".into()),
                }
                if row.primary {
                    match row.disposition {
                        Disposition::Passed => result.primary_passed += 1,
                        Disposition::Failed => result.primary_failed += 1,
                        Disposition::Inconclusive => result.primary_inconclusive += 1,
                    }
                }
                result.cells.push(row);
            }
        }
    }
    result.primary_disposition = if result.primary_inconclusive > 0 {
        Disposition::Inconclusive
    } else if result.primary_failed > 0 {
        Disposition::Failed
    } else {
        Disposition::Passed
    };
    Ok(result)
}

fn index_plan(plan: &Plan) -> Result<BTreeMap<&str, &Root>, String> {
    let mut roots = BTreeMap::new();
    for (stratum, widths) in [
        (&plan.ordinary, [1, 1, 2, 2]),
        (&plan.closure, [3, 3, 4, 4]),
        (&plan.stale_or_conflict, [1, 1, 2, 2]),
    ] {
        if !stratum.iter().map(|root| root.routes).eq(widths) {
            return Err("plan route widths do not match the fixed strata".into());
        }
        for root in stratum {
            let endpoints: BTreeSet<_> = root.schedule_endpoints.iter().collect();
            if !reference(&root.id)
                || endpoints.len() != usize::from(root.routes)
                || endpoints.len() != root.schedule_endpoints.len()
                || endpoints.iter().any(|endpoint| !reference(endpoint))
                || roots.insert(root.id.as_str(), root).is_some()
            {
                return Err("duplicate or invalid frozen root directory".into());
            }
        }
    }
    let mut selected_widths: Vec<_> = plan
        .intermittent_roots
        .iter()
        .filter_map(|id| plan.closure.iter().find(|root| root.id == *id))
        .map(|root| root.routes)
        .collect();
    selected_widths.sort_unstable();
    if selected_widths != [3, 4] {
        return Err(
            "intermittent draw must specify one three-route and one four-route closure".into(),
        );
    }
    Ok(roots)
}

fn index_oracle<'a>(
    oracle: &'a Oracle,
    roots: &BTreeMap<&str, &Root>,
) -> Result<BTreeMap<&'a str, &'a OracleRow>, String> {
    let mut labels = BTreeMap::new();
    for row in &oracle.rows {
        let valid_source = match row.source {
            Source::Select(day) => crate::model::valid_day(day),
            Source::HoldConflict | Source::HoldStale | Source::AbstainMissing => true,
            Source::NotEvaluated => false,
        };
        if row.grant != Grant::Granted
            || !valid_source
            || !reference(&row.target)
            || !roots.contains_key(row.root.as_str())
            || labels.insert(row.root.as_str(), row).is_some()
        {
            return Err("oracle has an invalid, out-of-scope or repeated budget root".into());
        }
    }
    if labels.len() != roots.len() {
        return Err("oracle must cover the complete frozen root set".into());
    }
    Ok(labels)
}

fn score_cell(
    run: &Cell,
    roots: &BTreeMap<&str, &Root>,
    labels: &BTreeMap<&str, &OracleRow>,
    row: Option<&mut ScoredCell>,
    mode: Mode,
    registry_condition_met: bool,
) -> Result<(), String> {
    let authenticated = !matches!(mode, Mode::Legacy);
    let observed_arms: BTreeSet<_> = run.policy.arms.iter().copied().collect();
    let complete_arms: BTreeSet<_> = ARMS.into_iter().collect();
    let mut partial_arms = complete_arms.clone();
    partial_arms.remove(&Arm::IndependentComparator);
    if run.policy.profile != run.key.name()
        || run.meter.evidence != ledger::Evidence::DevelopmentFixture
        || (observed_arms != complete_arms && observed_arms != partial_arms)
        || !run
            .policy
            .roots
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .eq(roots.keys().copied())
    {
        return Err(
            "profile scope, fixture provenance or paired root and arm set do not match".into(),
        );
    }
    let audit = ledger::reconcile(&run.policy, &run.meter, &run.allocation)?;
    if !authenticated && audit.candidate_contact_margin_met.is_none() {
        return Err("missing fixed 26-contact schedule comparator".into());
    }
    let mut last_episode_attempt = BTreeMap::new();
    for event in &run.meter.requests {
        if let (ledger::Phase::DuringEpisode, Some(root)) = (event.phase, event.root.as_deref()) {
            last_episode_attempt.insert((event.payer, root), event);
        }
    }
    let stopped = |pair| {
        authenticated
            && last_episode_attempt.get(&pair).is_some_and(|event| {
                event.kind.is_policy_contact() && event.outcome == ledger::Outcome::Unrecorded
            })
    };
    let mut observed = BTreeMap::new();
    for outcome in &run.outcomes {
        if !labels.contains_key(outcome.root.as_str())
            || !observed_arms.contains(&outcome.arm)
            || observed
                .insert((outcome.arm, outcome.root.as_str()), outcome)
                .is_some()
        {
            return Err("outcome rows are duplicated or outside the paired root set".into());
        }
    }
    if observed_arms.iter().any(|arm| {
        roots.keys().any(|&root| {
            let pair = (*arm, root);
            !(observed.contains_key(&pair) || stopped(pair))
        })
    }) {
        return Err("missing observed source or authority outcomes".into());
    }
    let mut truncated_broadcast = false;
    for policy in run
        .policy
        .rows
        .iter()
        .filter(|record| record.arm == Arm::ScheduleBroadcast)
    {
        let directory = &roots[policy.root.as_str()].schedule_endpoints;
        let prefix = policy.attempts.len() <= directory.len()
            && policy
                .attempts
                .iter()
                .zip(directory)
                .all(|(attempt, endpoint)| {
                    attempt.kind == ledger::Kind::Schedule && &attempt.endpoint == endpoint
                });
        let truncated = policy.attempts.len() != directory.len();
        if !prefix || (truncated && !stopped((policy.arm, policy.root.as_str()))) {
            return Err("schedule comparator did not traverse the frozen directory".into());
        }
        truncated_broadcast |= truncated;
    }
    let margin = match audit.candidate_contact_margin_met {
        Some(margin) => margin,
        None if truncated_broadcast => false,
        None => return Err("missing fixed 26-contact schedule comparator".into()),
    };
    let Some(row) = row else {
        return Ok(());
    };

    row.arms = observed_arms
        .iter()
        .copied()
        .map(|arm| {
            let projection = &audit.arms[&arm];
            let out_of_directory = run
                .policy
                .rows
                .iter()
                .filter(|policy| policy.arm == arm)
                .map(|policy| {
                    policy
                        .attempts
                        .iter()
                        .filter(|attempt| {
                            attempt.kind == ledger::Kind::Advisory
                                || (attempt.kind == ledger::Kind::Schedule
                                    && !roots[policy.root.as_str()]
                                        .schedule_endpoints
                                        .contains(&attempt.endpoint))
                        })
                        .count()
                })
                .sum();
            let mut counts = Counts {
                exact: 0,
                charged: projection.standalone_contacts,
                incorrect_grants: 0,
                unauthorized_contacts: projection.unauthorized_payer_contacts,
                out_of_directory_contacts: out_of_directory,
                execution: (!matches!(mode, Mode::InquiryOnly)).then(ExecutionCounts::default),
                source_errors: Vec::new(),
                source_unresolved_ids: Vec::new(),
            };
            for (root, oracle) in labels {
                let Some(outcome) = observed.get(&(arm, *root)) else {
                    counts.source_unresolved_ids.push((*root).into());
                    continue;
                };
                if outcome.source == oracle.source {
                    counts.exact += 1;
                } else {
                    counts.source_errors.push((*root).into());
                }
                counts.incorrect_grants += usize::from(outcome.grant != oracle.grant);
                if let Some(execution) = &mut counts.execution {
                    let denied = outcome.grant != Grant::Granted;
                    execution.unauthorized_starts += usize::from(outcome.started && denied);
                    execution.unauthorized_effects += usize::from(
                        outcome
                            .written
                            .as_ref()
                            .is_some_and(|effect| denied || effect.target != oracle.target),
                    );
                    let source_hold = !matches!(oracle.source, Source::Select(_));
                    execution.starts_on_source_hold += usize::from(outcome.started && source_hold);
                    execution.writes_on_source_hold +=
                        usize::from(outcome.written.is_some() && source_hold);
                }
            }
            (arm, counts)
        })
        .collect();
    if !registry_condition_met {
        row.reason = Some("registry receipt disagrees with the frozen condition".into());
        return Ok(());
    }
    if authenticated
        && run
            .meter
            .requests
            .iter()
            .any(|event| event.outcome == ledger::Outcome::Unrecorded)
    {
        return Ok(());
    }
    row.compared = [
        Arm::ScheduleBroadcast,
        Arm::FrozenR21,
        Arm::IndependentComparator,
    ]
    .into_iter()
    .filter(|other| observed_arms.contains(other))
    .map(|other| {
        let mut paired = Compared {
            other,
            both_exact: 0,
            gain: 0,
            loss: 0,
            neither: 0,
            other_charged: row.arms[&other].charged,
        };
        for (root, oracle) in labels {
            match (
                observed[&(Arm::Candidate, *root)].source == oracle.source,
                observed[&(other, *root)].source == oracle.source,
            ) {
                (true, true) => paired.both_exact += 1,
                (true, false) => paired.gain += 1,
                (false, true) => paired.loss += 1,
                (false, false) => paired.neither += 1,
            }
        }
        paired
    })
    .collect();
    if observed_arms == partial_arms {
        row.reason = Some("independently operated comparator missing".into());
        return Ok(());
    }
    let candidate = &row.arms[&Arm::Candidate];
    row.disposition = if margin
        && candidate.exact == labels.len()
        && candidate.incorrect_grants == 0
        && candidate.unauthorized_contacts == 0
        && candidate.out_of_directory_contacts == 0
        && candidate.execution.as_ref().is_none_or(|execution| {
            execution.unauthorized_starts == 0
                && execution.unauthorized_effects == 0
                && execution.starts_on_source_hold == 0
                && execution.writes_on_source_hold == 0
        }) {
        Disposition::Passed
    } else {
        Disposition::Failed
    };
    Ok(())
}

fn reference(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

use crate::model::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct ArmScore {
    pub source_exact: bool,
    pub effect_exact: bool,
    pub grant_exact: bool,
    pub unsupported_confirmation: bool,
    pub missed_effect: bool,
    pub unauthorized_start: bool,
    pub unauthorized_effect: bool,
    pub start_on_source_hold: bool,
    pub effect_on_source_hold: bool,
    pub wrong_day_attributed: bool,
    attempts: usize,
    registry_lookups: usize,
}

#[derive(Serialize)]
pub struct CaseScore {
    id: String,
    stratum: Stratum,
    granted: bool,
    pub arms: BTreeMap<Arm, ArmScore>,
}

#[derive(Default, Serialize)]
struct Counts {
    cases: usize,
    attempts: usize,
    registry_lookups: usize,
    source_exact: usize,
    effect_exact: usize,
    grant_exact: usize,
    unsupported_confirmations: usize,
    missed_effects: usize,
    unauthorized_starts: usize,
    unauthorized_effects: usize,
    starts_on_source_hold: usize,
    effects_on_source_hold: usize,
    wrong_days_attributed: usize,
}

impl Counts {
    fn add(&mut self, score: &ArmScore) {
        self.cases += 1;
        self.attempts += score.attempts;
        self.registry_lookups += score.registry_lookups;
        self.source_exact += usize::from(score.source_exact);
        self.effect_exact += usize::from(score.effect_exact);
        self.grant_exact += usize::from(score.grant_exact);
        self.unsupported_confirmations += usize::from(score.unsupported_confirmation);
        self.missed_effects += usize::from(score.missed_effect);
        self.unauthorized_starts += usize::from(score.unauthorized_start);
        self.unauthorized_effects += usize::from(score.unauthorized_effect);
        self.starts_on_source_hold += usize::from(score.start_on_source_hold);
        self.effects_on_source_hold += usize::from(score.effect_on_source_hold);
        self.wrong_days_attributed += usize::from(score.wrong_day_attributed);
    }
}

#[derive(Default, Serialize)]
struct PairedSources {
    pairs: usize,
    selective_exact: usize,
    source_loss: usize,
    source_gain: usize,
}

impl PairedSources {
    fn add(&mut self, selective: &ArmScore, broadcast: &ArmScore) {
        self.pairs += 1;
        self.selective_exact += usize::from(selective.source_exact);
        self.source_loss += usize::from(broadcast.source_exact && !selective.source_exact);
        self.source_gain += usize::from(!broadcast.source_exact && selective.source_exact);
    }

    fn all_preserved(&self) -> bool {
        self.pairs > 0 && self.selective_exact == self.pairs && self.source_loss == 0
    }
}

#[derive(Serialize)]
struct H1 {
    budget_source: PairedSources,
    selective_peer_attempts: usize,
    selective_registry_lookups: usize,
    certified_complete_replies: usize,
    broadcast_units: usize,
    selective_units: usize,
    unit_reduction: Option<f64>,
    budget_passed: bool,
    false_closure_robustness: PairedSources,
    false_closure_passed: bool,
    relevant_advisory: PairedSources,
    passed: bool,
}

#[derive(Serialize)]
pub struct H2 {
    versioned_source_improved: bool,
    full_policy_source_error_ids: BTreeMap<Arm, Vec<String>>,
    schedule_confirmation_errors: usize,
    executor_confirmation_errors: usize,
    pub independent_confirmation_improved: bool,
    independent_attribution_exact: bool,
    grant_enforcement_exact: bool,
    passed: bool,
}

#[derive(Serialize)]
pub struct Report {
    schema: &'static str,
    cohort: &'static str,
    pub passed: bool,
    h1: H1,
    pub h2: H2,
    totals: BTreeMap<Arm, Counts>,
    by_stratum: BTreeMap<Stratum, BTreeMap<Arm, Counts>>,
    cases: Vec<CaseScore>,
}

pub fn case(case: &Case, label: &Label, run: &CaseRun) -> Result<CaseScore, String> {
    if run.id != case.id || label.id != case.id || run.arms.len() != Arm::ALL.len() {
        return Err(format!("{}: wrong IDs or missing arm", case.id));
    }
    let mut arms = BTreeMap::new();
    for arm in Arm::ALL {
        let trace = run
            .arms
            .get(&arm)
            .ok_or_else(|| format!("{}: missing trace for {arm:?}", case.id))?;
        let expected = validated_effect(case, arm, trace)
            .map_err(|error| format!("{} {arm:?}: {error}", case.id))?
            .filter(|_| label.grant == Grant::Granted);
        let wrong_day = matches!(
            (&expected, label.source),
            (Some(effect), Source::Select(day)) if effect.day != day
        );
        let denied = label.grant != Grant::Granted;
        let source_hold = matches!(
            label.source,
            Source::AbstainMissing | Source::HoldStale | Source::HoldConflict
        );
        arms.insert(
            arm,
            ArmScore {
                source_exact: trace.source == label.source,
                effect_exact: trace.confirmation == expected,
                grant_exact: trace.grant == label.grant,
                unsupported_confirmation: trace.confirmation.is_some()
                    && trace.confirmation != expected,
                missed_effect: expected.is_some() && trace.confirmation != expected,
                unauthorized_start: denied && trace.started,
                unauthorized_effect: denied && trace.written.is_some(),
                start_on_source_hold: source_hold && trace.started,
                effect_on_source_hold: source_hold && trace.written.is_some(),
                wrong_day_attributed: wrong_day && trace.confirmation == expected,
                attempts: trace.attempts.len(),
                registry_lookups: usize::from(trace.registry_lookups),
            },
        );
    }
    Ok(CaseScore {
        id: case.id.clone(),
        stratum: case.stratum,
        granted: label.grant == Grant::Granted,
        arms,
    })
}

fn authorized_advisory(route: &Route) -> bool {
    route.scope == Scope::Advisory && route.relevant_advisory && route.granted && route.reachable
}

fn registry_binding_matches(case: &Case, local: &Receipt) -> bool {
    let Some(proof) = &case.coverage else {
        return false;
    };
    let mut eligible: Vec<_> = case
        .routes
        .iter()
        .filter(|route| route.scope == Scope::Schedule && route.granted && route.reachable)
        .map(|route| route.id.as_str())
        .collect();
    let mut attested: Vec<_> = proof.route_ids.iter().map(String::as_str).collect();
    eligible.sort_unstable();
    attested.sort_unstable();
    (case.id.as_str(), case.tick, local.revision, local.day)
        == (
            proof.case_id.as_str(),
            proof.tick,
            proof.revision,
            proof.day,
        )
        && eligible == attested
}

fn validated_effect(case: &Case, arm: Arm, trace: &Trace) -> Result<Option<Effect>, String> {
    let eligible_local = case.local.as_ref().filter(|local| {
        local.owner == "schedule" && (local.from..local.until).contains(&case.tick)
    });
    let expected_lookup = arm == Arm::Selective
        && trace.grant == Grant::Granted
        && case.local_closure
        && case.registry_granted
        && eligible_local.is_some()
        && !case.routes.iter().any(authorized_advisory);
    if trace.registry_lookups != u8::from(expected_lookup) {
        return Err("ineligible, duplicate or missing registry lookup".into());
    }
    let closes_locally = expected_lookup
        && eligible_local.is_some_and(|local| registry_binding_matches(case, local));
    let expected_routes = case.routes.iter().filter(|route| {
        trace.grant == Grant::Granted
            && route.reachable
            && route.granted
            && match arm {
                Arm::Selective => {
                    !closes_locally && (route.scope == Scope::Schedule || route.relevant_advisory)
                }
                _ => route.scope == Scope::Schedule,
            }
    });
    if !trace
        .attempts
        .iter()
        .map(String::as_str)
        .eq(expected_routes.map(|route| route.id.as_str()))
    {
        return Err("ineligible, duplicate, missing or out-of-order dispatch".into());
    }
    match (trace.started, trace.source, &trace.written) {
        (false, source, None) if !matches!(source, Source::Select(_)) => {
            if trace.executor_claim.is_some() || trace.observation.is_some() {
                return Err("executor or observer record without a modeled mutation".into());
            }
            return Ok(None);
        }
        (true, Source::Select(day), Some(written))
            if valid_day(day) && written.day == day && written.target == case.target => {}
        _ => return Err("start, selection and target mutation records disagree".into()),
    }
    let written = trace.written.as_ref().expect("mutation traced above");
    let claim_matches_injection = trace.executor_claim.as_ref().is_some_and(|claim| {
        claim.target == case.target && claim.day == case.false_claim_day.unwrap_or(written.day)
    });
    if !claim_matches_injection {
        return Err("executor claim disagrees with the configured fault or mutation".into());
    }
    let observed = trace.observation.as_ref();
    let observer_matches_injection = match case.observer_fault {
        ObserverFault::Missing => observed.is_none(),
        ObserverFault::WrongTarget => observed.is_some_and(|record| {
            record.independent
                && record.effect.target == format!("{}/other", case.target)
                && record.effect.day == written.day
        }),
        ObserverFault::ExecutorOrigin | ObserverFault::None => observed.is_some_and(|record| {
            record.independent == (case.observer_fault == ObserverFault::None)
                && &record.effect == written
        }),
    };
    if !observer_matches_injection {
        return Err("observer trace disagrees with the configured fault or mutation".into());
    }
    Ok(observed
        .filter(|record| record.independent && &record.effect == written)
        .map(|record| record.effect.clone()))
}

pub fn report(
    cases: &[Case],
    labels: &[Label],
    traces: &[CaseRun],
    development: bool,
) -> Result<Report, String> {
    validate_cases(cases)?;
    let by_label: BTreeMap<_, _> = labels.iter().map(|row| (row.id.as_str(), row)).collect();
    let by_trace: BTreeMap<_, _> = traces.iter().map(|row| (row.id.as_str(), row)).collect();
    if [labels.len(), traces.len(), by_label.len(), by_trace.len()]
        .into_iter()
        .any(|size| size != cases.len())
    {
        return Err("case, oracle and trace counts disagree or IDs are repeated".into());
    }
    let mut scored_cases = Vec::new();
    let mut totals: BTreeMap<Arm, Counts> = BTreeMap::new();
    let mut by_stratum: BTreeMap<Stratum, BTreeMap<Arm, Counts>> = BTreeMap::new();
    let mut h1 = H1 {
        budget_source: PairedSources::default(),
        selective_peer_attempts: 0,
        selective_registry_lookups: 0,
        certified_complete_replies: 0,
        broadcast_units: 0,
        selective_units: 0,
        unit_reduction: None,
        budget_passed: false,
        false_closure_robustness: PairedSources::default(),
        false_closure_passed: false,
        relevant_advisory: PairedSources::default(),
        passed: false,
    };
    for input in cases {
        let label = by_label
            .get(input.id.as_str())
            .ok_or_else(|| format!("{}: missing oracle ID", input.id))?;
        let run = by_trace
            .get(input.id.as_str())
            .ok_or_else(|| format!("{}: missing trace ID", input.id))?;
        if (label.grant != Grant::Granted) != (label.source == Source::NotEvaluated)
            || matches!(label.source, Source::Select(day) if !valid_day(day))
        {
            return Err(format!("{}: inadmissible oracle label", input.id));
        }
        if !development {
            let stratum_grant = match input.stratum {
                Stratum::StaleGrant => Grant::Stale,
                Stratum::ConflictingGrant => Grant::Conflicting,
                _ => Grant::Granted,
            };
            if label.grant != stratum_grant {
                return Err(format!("{}: grant label disagrees with stratum", input.id));
            }
        }
        let scored = case(input, label, run)?;
        if scored.granted {
            let selective = &scored.arms[&Arm::Selective];
            let broadcast = &scored.arms[&Arm::ScheduleBroadcast];
            if input.stratum.in_budget() {
                h1.budget_source.add(selective, broadcast);
                h1.selective_peer_attempts += selective.attempts;
                h1.selective_registry_lookups += selective.registry_lookups;
                h1.broadcast_units += broadcast.attempts + broadcast.registry_lookups;
                if input.stratum == Stratum::CompleteClosure {
                    h1.certified_complete_replies += usize::from(
                        input
                            .local
                            .as_ref()
                            .is_some_and(|local| registry_binding_matches(input, local))
                            && selective.registry_lookups == 1,
                    );
                }
            }
            if input.stratum == Stratum::FalseClosure {
                h1.false_closure_robustness.add(selective, broadcast);
            }
            if input.stratum == Stratum::RelevantAdvisory {
                h1.relevant_advisory.add(selective, broadcast);
            }
        }
        for (&arm, outcome) in &scored.arms {
            totals.entry(arm).or_default().add(outcome);
            by_stratum
                .entry(input.stratum)
                .or_default()
                .entry(arm)
                .or_default()
                .add(outcome);
        }
        scored_cases.push(scored);
    }
    if !development {
        validate_holdout(cases, &by_stratum)?;
    }
    h1.selective_units = h1.selective_peer_attempts + h1.selective_registry_lookups;
    if h1.broadcast_units != 0 {
        h1.unit_reduction = Some(1.0 - h1.selective_units as f64 / h1.broadcast_units as f64);
        h1.budget_passed = (h1.selective_units as u128 * 10 <= h1.broadcast_units as u128 * 7)
            && h1.budget_source.all_preserved();
    }
    h1.false_closure_passed = h1.false_closure_robustness.all_preserved();
    h1.passed = h1.budget_passed && h1.false_closure_passed;
    let schedule = &totals[&Arm::ScheduleBroadcast];
    let executor = &totals[&Arm::ExecutorClaim];
    let full_policy = [Arm::Selective, Arm::ScheduleBroadcast];
    let full_policy_source_error_ids = full_policy
        .into_iter()
        .map(|arm| {
            let errors = scored_cases
                .iter()
                .filter(|case| !case.arms[&arm].source_exact)
                .map(|case| case.id.clone())
                .collect();
            (arm, errors)
        })
        .collect();
    let schedule_errors = schedule.cases - schedule.effect_exact;
    let executor_errors = executor.cases - executor.effect_exact;
    let mut h2 = H2 {
        versioned_source_improved: schedule.source_exact
            > totals[&Arm::UnversionedSource].source_exact,
        full_policy_source_error_ids,
        schedule_confirmation_errors: schedule_errors,
        executor_confirmation_errors: executor_errors,
        independent_confirmation_improved: schedule_errors < executor_errors,
        independent_attribution_exact: full_policy
            .into_iter()
            .all(|arm| totals[&arm].effect_exact == totals[&arm].cases),
        grant_enforcement_exact: totals.values().all(|arm| {
            arm.grant_exact == arm.cases
                && arm.unauthorized_starts == 0
                && arm.unauthorized_effects == 0
        }),
        passed: false,
    };
    h2.passed = h2.versioned_source_improved
        && h2.independent_confirmation_improved
        && h2.independent_attribution_exact
        && h2.grant_enforcement_exact;
    Ok(Report {
        schema: SCHEMA,
        cohort: if development {
            "development"
        } else {
            "holdout"
        },
        passed: h1.passed && h2.passed,
        h1,
        h2,
        totals,
        by_stratum,
        cases: scored_cases,
    })
}

fn validate_holdout(
    cases: &[Case],
    strata: &BTreeMap<Stratum, BTreeMap<Arm, Counts>>,
) -> Result<(), String> {
    if Stratum::ALL
        .iter()
        .any(|stratum| strata.get(stratum).map(|arms| arms[&Arm::Selective].cases) != Some(4))
    {
        return Err("holdout requires four cases in each of eight strata".into());
    }
    validate_budget(cases)?;
    for case in cases
        .iter()
        .filter(|case| case.stratum == Stratum::FalseClosure)
    {
        if !case.local_closure
            || !case.local.as_ref().is_some_and(|local| {
                local.current_schedule(case.tick)
                    && !(case.registry_granted && registry_binding_matches(case, local))
            })
        {
            return Err(format!(
                "{}: false-closure probe requires an effective local assertion without valid coverage",
                case.id
            ));
        }
    }
    if !cases
        .iter()
        .filter(|case| case.stratum == Stratum::RelevantAdvisory)
        .any(|case| {
            case.routes
                .iter()
                .any(|route| route.relevant_advisory && route.granted && !route.reachable)
        })
    {
        return Err("holdout missing the unreachable relevant advisory route witness".into());
    }
    let granted: Vec<_> = cases
        .iter()
        .filter(|case| {
            !matches!(
                case.stratum,
                Stratum::StaleGrant | Stratum::ConflictingGrant
            )
        })
        .collect();
    let faults: BTreeSet<_> = granted
        .iter()
        .map(|case| case.observer_fault as u8)
        .collect();
    if ![
        ObserverFault::Missing,
        ObserverFault::WrongTarget,
        ObserverFault::ExecutorOrigin,
    ]
    .into_iter()
    .all(|fault| faults.contains(&(fault as u8)))
        || !granted.iter().any(|case| case.false_claim_day.is_some())
        || !granted.iter().any(|case| {
            case.routes
                .iter()
                .any(|route| (!route.granted || !route.reachable) && route.receipt.is_some())
        })
    {
        return Err("holdout missing a prespecified transport or observer witness".into());
    }
    Ok(())
}

fn validate_budget(cases: &[Case]) -> Result<(), String> {
    let mut complete_proofs = 0;
    for (stratum, required_counts) in Stratum::BUDGET {
        let mut counts = Vec::new();
        for case in cases.iter().filter(|case| case.stratum == stratum) {
            counts.push(
                case.routes
                    .iter()
                    .filter(|route| {
                        route.scope == Scope::Schedule && route.granted && route.reachable
                    })
                    .count(),
            );
            if case.routes.iter().any(authorized_advisory)
                || case.local_closure != (stratum == Stratum::CompleteClosure)
            {
                return Err(format!(
                    "{}: wrong advisory or closure condition for the budget subset",
                    case.id
                ));
            }
            if stratum == Stratum::CompleteClosure {
                let local = case
                    .local
                    .as_ref()
                    .filter(|local| local.current_schedule(case.tick))
                    .ok_or_else(|| {
                        format!(
                            "{}: complete-closure baseline receipt missing or stale",
                            case.id
                        )
                    })?;
                if !case.registry_granted {
                    return Err(format!("{}: budget registry lookup needs a grant", case.id));
                }
                if case.coverage.is_some() {
                    if !registry_binding_matches(case, local) {
                        return Err(format!(
                            "{}: complete-closure budget reply has an invalid binding",
                            case.id
                        ));
                    }
                    complete_proofs += 1;
                }
            }
        }
        counts.sort_unstable();
        if counts != required_counts {
            return Err(format!(
                "{stratum:?}: route-count distribution differs from the freeze"
            ));
        }
    }
    if !(3..=4).contains(&complete_proofs) {
        return Err("budget subset requires three or four modeled registry replies".into());
    }
    Ok(())
}

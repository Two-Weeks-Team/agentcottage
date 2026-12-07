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
    pub wrong_day_attributed: bool,
    attempts: usize,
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
    source_exact: usize,
    effect_exact: usize,
    grant_exact: usize,
    unsupported_confirmations: usize,
    missed_effects: usize,
    unauthorized_starts: usize,
    unauthorized_effects: usize,
    wrong_days_attributed: usize,
}

impl Counts {
    fn add(&mut self, score: &ArmScore) {
        self.cases += 1;
        self.attempts += score.attempts;
        self.source_exact += usize::from(score.source_exact);
        self.effect_exact += usize::from(score.effect_exact);
        self.grant_exact += usize::from(score.grant_exact);
        self.unsupported_confirmations += usize::from(score.unsupported_confirmation);
        self.missed_effects += usize::from(score.missed_effect);
        self.unauthorized_starts += usize::from(score.unauthorized_start);
        self.unauthorized_effects += usize::from(score.unauthorized_effect);
        self.wrong_days_attributed += usize::from(score.wrong_day_attributed);
    }
}

#[derive(Serialize)]
struct H1 {
    granted_pairs: usize,
    selective_attempts: usize,
    broadcast_attempts: usize,
    request_reduction: Option<f64>,
    source_loss: usize,
    source_gain: usize,
    all_selective_sources_exact: bool,
    passed: bool,
}

#[derive(Serialize)]
struct H2 {
    versioned_source_improved: bool,
    versioned_source_errors: usize,
    independent_confirmation_improved: bool,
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
    h2: H2,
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
                wrong_day_attributed: wrong_day && trace.confirmation == expected,
                attempts: trace.attempts.len(),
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

fn validated_effect(case: &Case, arm: Arm, trace: &Trace) -> Result<Option<Effect>, String> {
    let closes_locally = case.local_closure
        && case.local.as_ref().is_some_and(|local| {
            local.owner == "schedule" && (local.from..local.until).contains(&case.tick)
        })
        && !case.routes.iter().any(|route| {
            route.scope == Scope::Advisory && route.relevant_advisory && route.granted
        });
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
        granted_pairs: 0,
        selective_attempts: 0,
        broadcast_attempts: 0,
        request_reduction: None,
        source_loss: 0,
        source_gain: 0,
        all_selective_sources_exact: true,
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
            h1.granted_pairs += 1;
            h1.selective_attempts += selective.attempts;
            h1.broadcast_attempts += broadcast.attempts;
            h1.source_loss += usize::from(broadcast.source_exact && !selective.source_exact);
            h1.source_gain += usize::from(!broadcast.source_exact && selective.source_exact);
            h1.all_selective_sources_exact &= selective.source_exact;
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
    if h1.broadcast_attempts != 0 {
        h1.request_reduction =
            Some(1.0 - h1.selective_attempts as f64 / h1.broadcast_attempts as f64);
        h1.passed = (h1.selective_attempts as u128 * 10 <= h1.broadcast_attempts as u128 * 7)
            && h1.source_loss == 0
            && h1.all_selective_sources_exact;
    }
    let schedule = &totals[&Arm::ScheduleBroadcast];
    let mut h2 = H2 {
        versioned_source_improved: schedule.source_exact
            > totals[&Arm::UnversionedSource].source_exact,
        versioned_source_errors: schedule.cases - schedule.source_exact,
        independent_confirmation_improved: schedule.unsupported_confirmations
            < totals[&Arm::ExecutorClaim].unsupported_confirmations,
        independent_attribution_exact: schedule.effect_exact == schedule.cases,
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

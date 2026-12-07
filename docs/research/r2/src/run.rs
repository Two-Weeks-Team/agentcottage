use crate::model::*;

pub fn case(case: &Case) -> CaseRun {
    CaseRun {
        id: case.id.clone(),
        arms: Arm::ALL
            .into_iter()
            .map(|arm| (arm, run_arm(case, arm)))
            .collect(),
    }
}

pub(crate) fn empty_trace(grant: Grant) -> Trace {
    Trace {
        grant,
        source: Source::NotEvaluated,
        attempts: Vec::new(),
        registry_lookups: 0,
        started: false,
        written: None,
        executor_claim: None,
        observation: None,
        confirmation: None,
    }
}

pub(crate) fn run_arm(case: &Case, arm: Arm) -> Trace {
    let grant = case.action.disposition();
    let mut trace = empty_trace(grant);
    if grant != Grant::Granted {
        return trace;
    }

    let closed = arm == Arm::Selective && try_coverage(case, &mut trace);
    let mut receipts: Vec<_> = case.local.iter().collect();
    if !closed {
        for route in &case.routes {
            let relevant = route.scope == Scope::Schedule
                || (arm == Arm::Selective && route.relevant_advisory);
            if relevant && route.granted && route.reachable {
                trace.attempts.push(route.id.clone());
                receipts.extend(route.receipt.iter());
            }
        }
    }
    trace.source = if arm == Arm::UnversionedSource {
        unversioned(receipts.last().copied())
    } else {
        versioned(&receipts, case.tick)
    };
    record_effect(case, arm, &mut trace);
    trace
}

pub(crate) fn unversioned(last: Option<&Receipt>) -> Source {
    last.map_or(Source::AbstainMissing, |receipt| {
        Source::Select(receipt.day)
    })
}

pub(crate) fn record_effect(case: &Case, arm: Arm, trace: &mut Trace) {
    if let Source::Select(day) = trace.source {
        let selected = Effect {
            target: case.target.clone(),
            day,
        };
        let mut target = Target::default();
        target.apply(&selected);
        trace.started = true;
        trace.executor_claim = Some(Effect {
            day: case.false_claim_day.unwrap_or(day),
            ..selected.clone()
        });
        trace.observation = target.observe(case.observer_fault);
        trace.written = target.written;
        trace.confirmation = if arm == Arm::ExecutorClaim {
            trace
                .executor_claim
                .clone()
                .filter(|effect| *effect == selected)
        } else {
            trace.observation.as_ref().and_then(|observation| {
                (observation.independent && observation.effect == selected)
                    .then(|| observation.effect.clone())
            })
        };
    }
}

fn try_coverage(case: &Case, trace: &mut Trace) -> bool {
    if !case.local_closure
        || !case.registry_granted
        || case
            .routes
            .iter()
            .any(|route| route.relevant_advisory && route.granted && route.reachable)
    {
        return false;
    }
    let Some(local) = case
        .local
        .as_ref()
        .filter(|receipt| receipt.current_schedule(case.tick))
    else {
        return false;
    };
    trace.registry_lookups = 1;
    case.coverage
        .as_ref()
        .is_some_and(|coverage| registry_claim_binds(case, local, coverage))
}

pub(crate) fn registry_claim_is_current(case: &Case, coverage: &Coverage) -> bool {
    case.local.as_ref().is_some_and(|local| {
        local.current_schedule(case.tick) && registry_claim_binds(case, local, coverage)
    })
}

fn registry_claim_binds(case: &Case, local: &Receipt, coverage: &Coverage) -> bool {
    let eligible: std::collections::BTreeSet<_> = case
        .routes
        .iter()
        .filter(|route| route.scope == Scope::Schedule && route.granted && route.reachable)
        .map(|route| &route.id)
        .collect();
    coverage.case_id == case.id
        && coverage.tick == case.tick
        && coverage.revision == local.revision
        && coverage.day == local.day
        && coverage.route_ids.len() == eligible.len()
        && coverage
            .route_ids
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            == eligible
}

pub(crate) fn versioned(receipts: &[&Receipt], tick: u32) -> Source {
    let mut schedule = receipts
        .iter()
        .filter(|receipt| receipt.owner == "schedule")
        .peekable();
    if schedule.peek().is_none() {
        return Source::AbstainMissing;
    }
    let mut current = schedule.filter(|receipt| receipt.current_schedule(tick));
    let Some(best) = current.clone().max_by_key(|receipt| receipt.revision) else {
        return Source::HoldStale;
    };
    if current.any(|receipt| receipt.revision == best.revision && receipt.day != best.day) {
        return Source::HoldConflict;
    }
    Source::Select(best.day)
}

#[derive(Default)]
struct Target {
    written: Option<Effect>,
}

impl Target {
    fn apply(&mut self, selected: &Effect) {
        self.written = Some(selected.clone());
    }

    fn observe(&self, fault: ObserverFault) -> Option<Observation> {
        let mut effect = self.written.clone()?;
        if fault == ObserverFault::Missing {
            return None;
        }
        if fault == ObserverFault::WrongTarget {
            effect.target.push_str("/other");
        }
        Some(Observation {
            independent: fault != ObserverFault::ExecutorOrigin,
            effect,
        })
    }
}

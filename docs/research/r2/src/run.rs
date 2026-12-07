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

fn run_arm(case: &Case, arm: Arm) -> Trace {
    let grant = case.action.disposition();
    let mut trace = Trace {
        grant,
        source: Source::NotEvaluated,
        attempts: Vec::new(),
        started: false,
        written: None,
        executor_claim: None,
        observation: None,
        confirmation: None,
    };
    if grant != Grant::Granted {
        return trace;
    }

    let closed = arm == Arm::Selective
        && !case
            .routes
            .iter()
            .any(|route| route.relevant_advisory && route.granted)
        && case.local_closure
        && case
            .local
            .as_ref()
            .is_some_and(|receipt| receipt.current_schedule(case.tick));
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
        receipts.last().map_or(Source::AbstainMissing, |receipt| {
            Source::Select(receipt.day)
        })
    } else {
        versioned(&receipts, case.tick)
    };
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
    trace
}

fn versioned(receipts: &[&Receipt], tick: u32) -> Source {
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

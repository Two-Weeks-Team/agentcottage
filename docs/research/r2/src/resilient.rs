//! Separate development policy. The transport adapter supplies authenticated
//! witness identities on addressed replies. Native signature verification and
//! a common immutable authority snapshot are outside this fixture interface.

use crate::{
    model::{self, Arm, Case, Coverage, Grant, Manifest, Receipt, Route, Scope, Trace},
    run,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const SCHEMA: &str = "agentcottage-resilient-development-v1";

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Vote {
    pub(crate) witness: u8,
    pub(crate) authenticated: bool,
    pub(crate) binding: Coverage,
    pub(crate) target: String,
    pub(crate) grant_epoch: u32,
    pub(crate) expires_at: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Fixture {
    case: Case,
    relays: BTreeMap<String, Vec<Vote>>,
    proof_dispatches: u32,
}

#[derive(Serialize)]
pub(crate) struct ResultRow {
    id: String,
    candidate: Trace,
    schedule_broadcast: Trace,
    proof_dispatches: u32,
    charged_contacts: usize,
}

pub(crate) fn run_fixtures(fixtures: Vec<Fixture>) -> Result<Manifest<ResultRow>, String> {
    let cases: Vec<_> = fixtures.iter().map(|fixture| &fixture.case).collect();
    model::validate_cases(&cases)?;
    let rows = fixtures
        .into_iter()
        .map(|fixture| {
            let candidate = evaluate(&fixture.case, &fixture.relays);
            let schedule_broadcast = run::run_arm(&fixture.case, Arm::ScheduleBroadcast);
            ResultRow {
                id: fixture.case.id,
                charged_contacts: charged_contacts(&candidate, fixture.proof_dispatches as usize),
                candidate,
                schedule_broadcast,
                proof_dispatches: fixture.proof_dispatches,
            }
        })
        .collect();
    Ok(Manifest {
        schema: SCHEMA.into(),
        rows,
    })
}

pub(crate) fn evaluate(case: &Case, relays: &BTreeMap<String, Vec<Vote>>) -> Trace {
    evaluate_with(case, |route, local, eligible, witnesses| {
        for vote in relays.get(route).into_iter().flatten() {
            if qualified(vote, case, local, eligible) {
                witnesses.insert(vote.witness);
            }
        }
        Ok::<_, std::convert::Infallible>(())
    })
    .unwrap_or_else(|never| match never {})
}

pub(crate) fn evaluate_with<E>(
    case: &Case,
    mut collect: impl FnMut(&str, &Receipt, &[&str], &mut BTreeSet<u8>) -> Result<(), E>,
) -> Result<Trace, E> {
    let grant = case.action.disposition();
    let mut trace = run::empty_trace(grant);
    if grant != Grant::Granted {
        return Ok(trace);
    }

    let eligible = eligible_routes(case);
    let closure = closure_receipt(case, &eligible);
    let eligible_ids: Vec<_> = eligible.iter().map(|route| route.id.as_str()).collect();
    let mut receipts: Vec<_> = case.local.iter().collect();
    let mut witnesses = BTreeSet::new();

    for route in eligible {
        trace.attempts.push(route.id.clone());
        receipts.extend(route.receipt.iter());

        if let Some(local) = closure {
            collect(&route.id, local, &eligible_ids, &mut witnesses)?;
            if witnesses.len() >= 2
                && !receipts
                    .iter()
                    .any(|receipt| contradicts_local(receipt, local, case.tick))
            {
                break;
            }
        }
    }
    trace.source = run::versioned(&receipts, case.tick);
    run::record_effect(case, Arm::Selective, &mut trace);
    Ok(trace)
}

pub(crate) fn eligible_routes(case: &Case) -> Vec<&Route> {
    case.routes
        .iter()
        .filter(|route| {
            route.granted
                && route.reachable
                && (route.scope == Scope::Schedule || route.relevant_advisory)
        })
        .collect()
}

pub(crate) fn closure_receipt<'a>(case: &'a Case, eligible: &[&Route]) -> Option<&'a Receipt> {
    case.local.as_ref().filter(|local| {
        case.local_closure
            && case.registry_granted
            && local.current_schedule(case.tick)
            && eligible.iter().all(|route| route.scope == Scope::Schedule)
    })
}

pub(crate) fn contradicts_local(receipt: &Receipt, local: &Receipt, tick: u32) -> bool {
    receipt.current_schedule(tick)
        && (receipt.revision > local.revision
            || (receipt.revision == local.revision && receipt.day != local.day))
}

fn qualified(vote: &Vote, case: &Case, local: &Receipt, eligible: &[&str]) -> bool {
    let binding = &vote.binding;
    vote.authenticated
        && (1..=3).contains(&vote.witness)
        && binding.case_id == case.id
        && binding.tick == case.tick
        && vote.target == case.target
        && vote.grant_epoch == case.action.current_epoch
        && case.tick < vote.expires_at
        && binding.revision == local.revision
        && binding.day == local.day
        && binding.route_ids.len() == eligible.len()
        && eligible
            .iter()
            .all(|route| binding.route_ids.iter().any(|bound| bound == route))
}

pub(crate) fn charged_contacts(trace: &Trace, upstream: usize) -> usize {
    trace.attempts.len() + usize::from(trace.registry_lookups) + upstream
}

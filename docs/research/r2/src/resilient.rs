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
    let inquiry = inquire(
        case,
        Policy::Candidate,
        BTreeSet::new(),
        |route, local, eligible, witnesses| {
            if let Some(local) = local {
                collect(&route.id, local, eligible, witnesses)?;
            }
            Ok(Response::Delivered(route.receipt.clone()))
        },
    )?;
    let mut trace = run::empty_trace(inquiry.grant);
    trace.source = inquiry.source;
    trace.attempts = inquiry.attempts;
    run::record_effect(case, Arm::Selective, &mut trace);
    Ok(trace)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Policy {
    Candidate,
    ScheduleBroadcast,
    UnversionedSchedule,
}

pub(crate) enum Response {
    Delivered(Option<Receipt>),
    Unavailable,
}

#[derive(Serialize)]
pub(crate) struct Inquiry {
    pub grant: Grant,
    pub source: model::Source,
    pub attempts: Vec<String>,
    pub unavailable: Vec<String>,
    pub relied_on_proof: bool,
}

pub(crate) fn inquire<E>(
    case: &Case,
    policy: Policy,
    mut witnesses: BTreeSet<u8>,
    mut dispatch: impl FnMut(
        &Route,
        Option<&Receipt>,
        &[&str],
        &mut BTreeSet<u8>,
    ) -> Result<Response, E>,
) -> Result<Inquiry, E> {
    let mut result = Inquiry {
        grant: case.action.disposition(),
        source: model::Source::NotEvaluated,
        attempts: Vec::new(),
        unavailable: Vec::new(),
        relied_on_proof: false,
    };
    if result.grant != Grant::Granted {
        return Ok(result);
    }

    let eligible: Vec<_> = eligible_routes(case)
        .into_iter()
        .filter(|route| policy == Policy::Candidate || route.scope == Scope::Schedule)
        .collect();
    let closure = if policy == Policy::Candidate {
        closure_receipt(case, &eligible)
    } else {
        None
    };
    let eligible_ids: Vec<_> = eligible.iter().map(|route| route.id.as_str()).collect();
    let mut receipts: Vec<_> = case.local.iter().cloned().collect();
    let mut complete = closure.is_some() && witnesses.len() >= 2;

    for route in &eligible {
        if complete {
            break;
        }
        result.attempts.push(route.id.clone());
        match dispatch(route, closure, &eligible_ids, &mut witnesses)? {
            Response::Delivered(receipt) => receipts.extend(receipt),
            Response::Unavailable => result.unavailable.push(route.id.clone()),
        }
        if let Some(local) = closure
            && witnesses.len() >= 2
            && !receipts
                .iter()
                .any(|receipt| contradicts_local(receipt, local, case.tick))
        {
            complete = true;
        }
    }
    result.relied_on_proof =
        complete && (!result.unavailable.is_empty() || result.attempts.len() < eligible.len());
    result.source = if !complete && !result.unavailable.is_empty() {
        model::Source::AbstainMissing
    } else if policy == Policy::UnversionedSchedule {
        run::unversioned(receipts.last())
    } else {
        run::versioned(&receipts.iter().collect::<Vec<_>>(), case.tick)
    };
    Ok(result)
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

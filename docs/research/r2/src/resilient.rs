use crate::{
    model::{Arm, Case, Coverage, Trace},
    run,
};
use std::collections::BTreeMap;

#[derive(Clone)]
pub(crate) struct Vote {
    pub(crate) witness: u8,
    pub(crate) authenticated: bool,
    pub(crate) binding: Coverage,
    pub(crate) target: String,
    pub(crate) grant_epoch: u32,
    pub(crate) expires_at: u32,
}

pub(crate) fn evaluate(case: &Case, _relays: &BTreeMap<String, Vec<Vote>>) -> Trace {
    run::case(case).arms.remove(&Arm::Selective).unwrap()
}

pub(crate) fn charged_contacts(trace: &Trace, upstream: usize) -> usize {
    trace.attempts.len() + usize::from(trace.registry_lookups) + upstream
}

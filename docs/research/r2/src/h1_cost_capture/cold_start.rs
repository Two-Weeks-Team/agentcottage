//! Qualify the observed startup inputs of the supported primary interfaces.

use super::{Capture, source::Observations};
use crate::{crossed::Key, ledger::Arm};
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Boundary {
    ObservedPinned,
    ObservedFrozen,
    PinnedStartupDisagrees,
    PreloadInterface,
    OpaqueStartup,
}

impl Boundary {
    fn qualified(self) -> bool {
        matches!(self, Self::ObservedPinned | Self::ObservedFrozen)
    }
}

#[derive(Serialize)]
struct Run<'a> {
    profile: Key,
    arm: Arm,
    root: &'a str,
    run: &'a str,
    boundary: Boundary,
}

#[derive(Serialize)]
pub(crate) struct Report<'a> {
    scope: &'static str,
    assigned: usize,
    observed_proof_free_startups: usize,
    runs: Vec<Run<'a>>,
    withheld_profiles: BTreeSet<Key>,
}

impl Report<'_> {
    pub(crate) fn withheld_profiles(&self) -> impl Iterator<Item = Key> + '_ {
        self.withheld_profiles.iter().copied()
    }
}

pub(crate) fn reconcile<'a>(
    capture: &'a Capture,
    observations: &Observations,
    trust_pin: &str,
) -> Report<'a> {
    let processes = observations.proof_processes();
    let runs: Vec<_> = capture
        .assignments
        .iter()
        .map(|assigned| {
            let boundary = processes
                .get(assigned.run.as_str())
                .map_or(Boundary::OpaqueStartup, |process| {
                    process.cold_start(assigned, trust_pin)
                });
            Run {
                profile: assigned.key,
                arm: assigned.arm,
                root: &assigned.root,
                run: &assigned.run,
                boundary,
            }
        })
        .collect();
    let withheld_profiles = runs
        .iter()
        .filter(|row| !row.boundary.qualified())
        .map(|row| row.profile)
        .collect();
    Report {
        scope: "observed_startup_input_only",
        assigned: runs.len(),
        observed_proof_free_startups: runs.iter().filter(|row| row.boundary.qualified()).count(),
        runs,
        withheld_profiles,
    }
}

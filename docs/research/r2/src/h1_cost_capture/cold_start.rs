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
    AttestedComparator,
    PinnedStartupDisagrees,
    PreloadInterface,
    OpaqueStartup,
}

impl Boundary {
    fn qualified(self) -> bool {
        matches!(
            self,
            Self::ObservedPinned | Self::ObservedFrozen | Self::AttestedComparator
        )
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
    #[serde(skip_serializing_if = "is_zero")]
    attested_comparator_startups: usize,
    runs: Vec<Run<'a>>,
    withheld_profiles: BTreeSet<Key>,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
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
    reconcile_with_comparator(capture, observations, trust_pin, None)
}

pub(crate) fn reconcile_with_comparator<'a>(
    capture: &'a Capture,
    observations: &Observations,
    trust_pin: &str,
    admitted_comparator_runs: Option<&BTreeSet<&str>>,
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
            let boundary = if matches!(boundary, Boundary::OpaqueStartup)
                && assigned.arm == Arm::IndependentComparator
                && admitted_comparator_runs.is_some_and(|runs| runs.contains(assigned.run.as_str()))
            {
                Boundary::AttestedComparator
            } else {
                boundary
            };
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
        observed_proof_free_startups: runs
            .iter()
            .filter(|row| {
                matches!(
                    row.boundary,
                    Boundary::ObservedPinned | Boundary::ObservedFrozen
                )
            })
            .count(),
        attested_comparator_startups: runs
            .iter()
            .filter(|row| matches!(row.boundary, Boundary::AttestedComparator))
            .count(),
        runs,
        withheld_profiles,
    }
}

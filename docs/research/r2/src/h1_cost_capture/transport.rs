use super::{Capture, Roster};
use crate::{
    broker_reply::{Channel, reference},
    ledger::{Outcome, Phase},
    linked_capture::attestation::{Binding, Signer, additional_key, canonical_digest},
    signed::digest_hex,
    signed_broker::Request,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scope {
    schema: String,
    plan_sha256: String,
    cost_roster_sha256: String,
    opened_ms: u64,
    stopped_ms: u64,
    pub(super) observer: Signer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observations {
    schema: String,
    streams: Vec<SignedStream>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedStream {
    stream: Stream,
    signature: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Stream {
    channel: Channel,
    opened_ms: u64,
    stopped_ms: u64,
    stop_ref: String,
    closing_index: usize,
    entries_sha256: String,
    entries: Vec<Entry>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    index: usize,
    observed_ms: u64,
    run: String,
    phase: Phase,
    request_json: String,
    disposition: Boundary,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Boundary {
    Attempted {
        outcome: Outcome,
        dispatch_ordinal: usize,
    },
    CancelledBeforeSend,
    Pending,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum IssueKind {
    UnassignedAttempt,
    UnassignedBoundary,
    TransportOnly,
    MismatchedAttempt,
    DispatchOrderMismatch,
    LedgerOnly,
    PendingBoundary,
}

#[derive(Serialize)]
struct Issue<'a> {
    kind: IssueKind,
    run: &'a str,
    channel: Channel,
    phase: Phase,
    nonce: String,
    request_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    observed: Option<Boundary>,
}

#[derive(Default, Serialize)]
pub(crate) struct Audit<'a> {
    confirmed_attempts: usize,
    matched_attempts: usize,
    cancelled_before_send: usize,
    pending_boundaries: usize,
    issues: Vec<Issue<'a>>,
}

impl Audit<'_> {
    pub(crate) fn permits_score(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Default)]
struct DispatchOrder<'a> {
    by_channel: BTreeMap<(Channel, &'a str, Phase), usize>,
    times: BTreeMap<(&'a str, Phase), BTreeMap<usize, u64>>,
}

impl<'a> DispatchOrder<'a> {
    fn matches(&mut self, channel: Channel, entry: &'a Entry, ordinal: usize) -> bool {
        let scope = (channel, entry.run.as_str(), entry.phase);
        let previous = self.by_channel.entry(scope).or_default();
        if ordinal <= *previous {
            return false;
        }
        *previous = ordinal;
        let times = self
            .times
            .entry((entry.run.as_str(), entry.phase))
            .or_default();
        let before = times.range(..ordinal).next_back();
        let after = times.range(ordinal..).next();
        if before.is_some_and(|(_, at)| *at > entry.observed_ms)
            || after.is_some_and(|(index, at)| *index == ordinal || *at < entry.observed_ms)
        {
            return false;
        }
        times.insert(ordinal, entry.observed_ms);
        true
    }
}

pub(crate) fn audit<'a>(
    cost_binding: &Binding<'_>,
    scope_pin: &str,
    scope: &Scope,
    observations: &'a Observations,
    roster: &Roster,
    cost: &'a Capture,
) -> Result<Audit<'a>, String> {
    if scope.schema != "agentcottage.h1.transport-coverage-scope-development.v1"
        || observations.schema != "agentcottage.h1.transport-observations-development.v2"
        || scope.plan_sha256 != cost_binding.plan_sha256
        || scope.cost_roster_sha256 != cost_binding.roster_sha256
        || scope.opened_ms >= scope.stopped_ms
    {
        return Err("transport scope schema, roster, plan or window mismatch".into());
    }
    let key = additional_key(
        &[&roster.custodian, &roster.launcher, &roster.meter],
        &scope.observer,
    )?;
    let binding = Binding {
        domain: "agentcottage.h1.transport-coverage-signature.v2",
        plan_sha256: cost_binding.plan_sha256,
        roster_sha256: scope_pin,
        broker_cell_sha256: cost_binding.roster_sha256,
    };
    let channels = [Channel::Route, Channel::Registry];
    let actual: BTreeSet<_> = observations
        .streams
        .iter()
        .map(|signed| signed.stream.channel)
        .collect();
    if observations.streams.len() != channels.len() || actual.into_iter().ne(channels) {
        return Err(
            "transport capture requires one closed stream for each authorized channel".into(),
        );
    }
    let assignments: BTreeMap<_, _> = cost
        .assignments
        .iter()
        .map(|row| (row.run.as_str(), row.directory_sha256.as_str()))
        .collect();
    let mut unmatched: BTreeMap<_, _> = cost
        .meter
        .iter()
        .map(|row| (row.nonce.as_str(), row))
        .collect();
    let mut seen = BTreeSet::new();
    let mut dispatch_order = DispatchOrder::default();
    let mut audit = Audit::default();
    for signed in &observations.streams {
        let stream = &signed.stream;
        if !binding.verify("transport_observer", &key, stream, &signed.signature)? {
            return Err("transport observer signature failed".into());
        }
        if stream.opened_ms != scope.opened_ms
            || stream.stopped_ms != scope.stopped_ms
            || !reference(&stream.stop_ref)
            || stream.closing_index != stream.entries.len()
            || stream.entries_sha256 != canonical_digest(&stream.entries)?
        {
            return Err("unverified transport stream closure".into());
        }
        let mut previous_ms = scope.opened_ms;
        for (index, entry) in stream.entries.iter().enumerate() {
            if entry.index != index + 1 {
                return Err("invalid transport stream entry sequence".into());
            }
            if entry.observed_ms < previous_ms || entry.observed_ms >= scope.stopped_ms {
                return Err("invalid transport stream entry window or ordering".into());
            }
            previous_ms = entry.observed_ms;
            let request: Request = serde_json::from_str(&entry.request_json)
                .map_err(|_| "invalid transport request bytes")?;
            request.validate()?;
            if request.channel != stream.channel || !reference(&entry.run) {
                return Err("transport request does not match its channel or run format".into());
            }
            if !seen.insert(request.nonce.clone()) {
                return Err("reused transport nonce across observation streams".into());
            }
            let request_sha256 = digest_hex(entry.request_json.as_bytes());
            let assigned = assignments.get(entry.run.as_str());
            let scope_matches = assigned == Some(&request.scope_sha256.as_str());
            let ledger = unmatched.remove(request.nonce.as_str());
            let kind = match entry.disposition {
                Boundary::Attempted {
                    outcome,
                    dispatch_ordinal,
                } => {
                    audit.confirmed_attempts += 1;
                    let chronological =
                        dispatch_order.matches(stream.channel, entry, dispatch_ordinal);
                    match ledger {
                        _ if assigned.is_none() => IssueKind::UnassignedAttempt,
                        _ if !scope_matches => IssueKind::MismatchedAttempt,
                        _ if !chronological || request.sequence != dispatch_ordinal => {
                            IssueKind::DispatchOrderMismatch
                        }
                        None => IssueKind::TransportOnly,
                        Some(row) if row.event.phase != entry.phase => {
                            IssueKind::DispatchOrderMismatch
                        }
                        Some(row)
                            if row.run == entry.run
                                && row.request_sha256 == request_sha256
                                && row.channel == stream.channel
                                && row.event.outcome == outcome =>
                        {
                            audit.matched_attempts += 1;
                            continue;
                        }
                        Some(_) => IssueKind::MismatchedAttempt,
                    }
                }
                Boundary::CancelledBeforeSend => {
                    audit.cancelled_before_send += 1;
                    if ledger.is_some() {
                        IssueKind::MismatchedAttempt
                    } else if !scope_matches {
                        IssueKind::UnassignedBoundary
                    } else {
                        continue;
                    }
                }
                Boundary::Pending => {
                    audit.pending_boundaries += 1;
                    IssueKind::PendingBoundary
                }
            };
            audit.issues.push(Issue {
                kind,
                run: &entry.run,
                channel: stream.channel,
                phase: entry.phase,
                nonce: request.nonce,
                request_sha256,
                observed: Some(entry.disposition),
            });
        }
    }
    audit.issues.extend(unmatched.values().map(|row| Issue {
        kind: IssueKind::LedgerOnly,
        run: &row.run,
        channel: row.channel,
        phase: row.event.phase,
        nonce: row.nonce.clone(),
        request_sha256: row.request_sha256.clone(),
        observed: None,
    }));
    Ok(audit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dispatch(run: &str, phase: Phase, time_ms: u64) -> Entry {
        Entry {
            index: 0,
            observed_ms: time_ms,
            run: run.into(),
            phase,
            request_json: String::new(),
            disposition: Boundary::Pending,
        }
    }

    #[test]
    fn observed_ordinals_increase_within_each_run_phase_and_channel() {
        let first = dispatch("a", Phase::DuringEpisode, 12);
        let second = dispatch("a", Phase::DuringEpisode, 12);
        let alternate = dispatch("a", Phase::BeforeEpisode, 12);
        let mut order = DispatchOrder::default();
        assert!(order.matches(Channel::Route, &first, 2));
        assert!(!order.matches(Channel::Route, &second, 1));
        assert!(order.matches(Channel::Route, &alternate, 1));
    }

    #[test]
    fn independently_observed_cross_channel_dispatch_times_must_match_ordinals() {
        let later = dispatch("a", Phase::DuringEpisode, 12);
        let earlier = dispatch("a", Phase::DuringEpisode, 11);
        let duplicated = dispatch("a", Phase::DuringEpisode, 12);
        let mut good = DispatchOrder::default();
        assert!(good.matches(Channel::Route, &later, 2));
        assert!(good.matches(Channel::Registry, &earlier, 1));
        assert!(!good.matches(Channel::Registry, &duplicated, 2));

        let mut reversed = DispatchOrder::default();
        assert!(reversed.matches(Channel::Route, &earlier, 2));
        assert!(!reversed.matches(Channel::Registry, &later, 1));
    }
}

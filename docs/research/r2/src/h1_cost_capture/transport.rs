use super::{Capture, Roster};
use crate::{
    broker_reply::{Channel, reference},
    ledger::Outcome,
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
    observer: Signer,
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
    request_json: String,
    disposition: Boundary,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Boundary {
    Attempted { outcome: Outcome },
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
    LedgerOnly,
    PendingBoundary,
}

#[derive(Serialize)]
struct Issue<'a> {
    kind: IssueKind,
    run: &'a str,
    channel: Channel,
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

pub(crate) fn audit<'a>(
    cost_binding: &Binding<'_>,
    scope_pin: &str,
    scope: &Scope,
    observations: &'a Observations,
    roster: &Roster,
    cost: &'a Capture,
) -> Result<Audit<'a>, String> {
    if scope.schema != "agentcottage.h1.transport-coverage-scope-development.v1"
        || observations.schema != "agentcottage.h1.transport-observations-development.v1"
        || scope.plan_sha256 != cost_binding.plan_sha256
        || scope.cost_roster_sha256 != cost_binding.roster_sha256
        || scope.opened_ms >= scope.stopped_ms
    {
        return Err("transport scope schema, roster, plan or window mismatch".into());
    }
    let key = additional_key(
        [&roster.custodian, &roster.launcher, &roster.meter],
        &scope.observer,
    )?;
    let binding = Binding {
        domain: "agentcottage.h1.transport-coverage-signature.v1",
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
                Boundary::Attempted { outcome } => {
                    audit.confirmed_attempts += 1;
                    match ledger {
                        _ if assigned.is_none() => IssueKind::UnassignedAttempt,
                        _ if !scope_matches => IssueKind::MismatchedAttempt,
                        None => IssueKind::TransportOnly,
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
        nonce: row.nonce.clone(),
        request_sha256: row.request_sha256.clone(),
        observed: None,
    }));
    Ok(audit)
}

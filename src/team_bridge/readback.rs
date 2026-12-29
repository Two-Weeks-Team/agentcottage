use super::Parent;
use crate::readback_projection::AssignmentAlias;
use crate::{
    DocumentReadbackConsent, DocumentReadbackHostCursor, DocumentReadbackHostRoster,
    DocumentReadbackHostRosterBinding, DocumentReadbackScope, FixtureCaller, Window,
    cache_candidate::readback as cache, team_wire,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::num::NonZeroU64;

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    protocol: Protocol,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Protocol {
    #[serde(rename = "cottage.document-readback.v1")]
    Readback,
    #[serde(rename = "cottage.cache-readback.v1")]
    Cache,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Frame {
    pub(super) sequence: u64,
    pub(super) session_id: String,
    pub(super) expected: Request,
    now: i64,
    // Sequence of the latest response accepted by the consumer on this pipe.
    // The parent leaves this absent to begin or reset with a full read.
    accepted_reply: Option<u64>,
    context: Option<Context>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    registration: Registration,
    current: Option<Roster>,
    consent: Consent,
    cache_scope: Option<cache::Scope>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    id: String,
    owner: String,
    reader_device: String,
    source_device: String,
    physical_id: String,
    window: Window,
    generation: NonZeroU64,
    roster: Roster,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Consent {
    registration_id: String,
    window: Window,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Roster {
    actors: Vec<(String, NonZeroU64)>,
    cases: Vec<(String, NonZeroU64)>,
    assignments: Option<Vec<AssignmentAlias>>,
}

fn ids(pairs: &[(String, NonZeroU64)]) -> Vec<(&str, NonZeroU64)> {
    pairs.iter().map(|(key, id)| (key.as_str(), *id)).collect()
}

enum Cursor {
    Document(DocumentReadbackHostCursor),
    Cache(cache::Cursor),
}

#[derive(Default)]
pub(super) struct State {
    last_now: Option<i64>,
    accepted: Option<(u64, Cursor)>,
    offered: Option<(u64, Cursor)>,
}

impl State {
    pub(super) fn respond(&mut self, parent: &Parent, frame: &Frame) -> Value {
        let (body, next) = if frame.now >= 0 && self.last_now.is_none_or(|now| frame.now >= now) {
            self.last_now = Some(frame.now);
            self.query(parent, frame)
        } else {
            None
        }
        .unwrap_or_else(|| (json!({"status":"unavailable"}), None));
        self.offered = next.map(|cursor| (frame.sequence, cursor));
        if self.offered.is_none() {
            self.accepted = None;
        }
        body
    }

    fn query(&mut self, parent: &Parent, frame: &Frame) -> Option<(Value, Option<Cursor>)> {
        let Context {
            registration,
            current,
            consent,
            cache_scope,
        } = frame.context.as_ref()?;
        let now = frame.now;
        if parent.role_id != "owner"
            || now >= parent.valid_until
            || registration.owner != parent.actor_id
            || registration.reader_device != parent.device_id
            || registration.source_device != parent.machine
            || registration.physical_id != parent.physical_id
            || !team_wire::identifier(&registration.id)
            || registration.window.from < 0
            || registration.window.from > consent.window.from
            || now >= registration.window.until
            || consent.registration_id != registration.id
        {
            return None;
        }
        let owner = FixtureCaller::from_trusted_adapter(&parent.actor_id);
        let scope = DocumentReadbackScope {
            registration_id: &registration.id,
            reader_device: &registration.reader_device,
            source_device: &registration.source_device,
        };
        let mut consent_window = consent.window;
        if current.is_none() {
            // An event at the issuance tick may predate this registration.
            // Wait for a later ledger tick to prove it belongs to this term.
            consent_window.from = consent_window.from.checked_add(1)?;
        }
        let consent = DocumentReadbackConsent::from_trusted_adapter(&owner, scope, consent_window);
        let consent_from = consent.authorized_since(&owner, scope, now)?;

        // Persisted aliases scope the projection. The event parties are
        // checked against the actual ledger in the page's read transaction.
        let binding = DocumentReadbackHostRosterBinding::from_trusted_registration(
            &owner,
            scope,
            registration.generation,
            &ids(&registration.roster.actors),
            &ids(&registration.roster.cases),
        )?;
        let aliases = current.as_ref().unwrap_or(&registration.roster);
        let roster = DocumentReadbackHostRoster::from_trusted_adapter(
            &owner,
            scope,
            binding,
            &ids(&aliases.actors),
            &ids(&aliases.cases),
        )?
        .bind_source_machine(&parent.physical_id);
        let registered = registration.roster.assignments.as_deref();
        let roster = match current {
            Some(current) => roster.bind_assignments(registered, current.assignments.as_deref())?,
            None => roster.bind_ledger_roster(registered?)?,
        };
        let binding = roster.binding();

        if let Some(reply) = frame.accepted_reply {
            if self.offered.as_ref().is_some_and(|(id, _)| *id == reply) {
                self.accepted = self.offered.take();
            }
            self.accepted.as_ref().filter(|(id, _)| *id == reply)?;
        } else {
            self.accepted = None;
        }
        let after = self.accepted.as_ref().map(|(_, cursor)| cursor);

        let ledger = super::open_readback_ledger().ok()?;
        match frame.expected.protocol {
            Protocol::Readback => {
                if cache_scope.is_some() {
                    return None;
                }
                let after = match after {
                    None => None,
                    Some(Cursor::Document(cursor)) => Some(cursor),
                    Some(Cursor::Cache(_)) => return None,
                };
                let reply = ledger.document_readback_host_response(
                    &owner,
                    scope,
                    Some(&consent),
                    Some(&roster),
                    after,
                    now,
                );
                let next = reply.resume_cursor().cloned().map(Cursor::Document);
                Some((serde_json::to_value(&reply).ok()?, next))
            }
            Protocol::Cache => {
                let after = match after {
                    None => None,
                    Some(Cursor::Cache(cursor)) => Some(cursor),
                    Some(Cursor::Document(_)) => return None,
                };
                let query = cache::Query {
                    owner: &owner,
                    channel: scope,
                    roster: &roster,
                    binding,
                    physical_id: &registration.physical_id,
                    consent_from,
                    scope: cache_scope.as_ref()?,
                    now,
                };
                let reply = query.respond(&ledger, after);
                let value = serde_json::to_value(&reply).ok()?;
                let next = match reply {
                    cache::Reply::Full(page) | cache::Reply::Delta(page) => {
                        Some(Cursor::Cache(page.cursor))
                    }
                    _ => None,
                };
                Some((value, next))
            }
        }
    }
}

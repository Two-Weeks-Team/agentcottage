use crate::{
    AppointmentAuthority, DocumentReadback, DocumentReadbackConsent, DocumentReadbackCursor,
    DocumentReadbackEvent, DocumentReadbackScope, DocumentReadbackSnapshot, FixtureCaller, Ledger,
    sha256, team_wire,
};
use crate::{
    readback_agents::{AgentEvidence, AgentEvidenceList},
    readback_source::{DocumentAgentAliases, DocumentHostProjection},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    num::NonZeroU64,
};

/// Public ID assignment from the active trusted registration record,
/// independent of the live roster. The adapter reloads the record on restart
/// and rotates its generation on roster replacement or consent reissue.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DocumentReadbackHostRosterBinding {
    generation: NonZeroU64,
    ids: [u8; 32],
    assignments: Option<[u8; 32]>,
    ledger_roster: bool,
}

impl DocumentReadbackHostRosterBinding {
    pub fn from_trusted_registration(
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        generation: NonZeroU64,
        actors: &[(&str, NonZeroU64)],
        cases: &[(&str, NonZeroU64)],
    ) -> Option<Self> {
        let actors = canonical_ids(actors)?;
        let cases = canonical_ids(cases)?;
        Some(Self {
            generation,
            ids: roster_digest(owner, scope, &actors, &cases)?,
            assignments: None,
            ledger_roster: false,
        })
    }
}

/// The current roster reconciled with the registration record. Only ledger
/// subject and case IDs participate, independently of model or display labels.
pub struct DocumentReadbackHostRoster<'a> {
    owner: &'a FixtureCaller,
    scope: DocumentReadbackScope<'a>,
    binding: DocumentReadbackHostRosterBinding,
    physical_id: Option<&'a str>,
    actors: BTreeMap<&'a str, NonZeroU64>,
    cases: BTreeMap<&'a str, NonZeroU64>,
    assignments: Option<AssignmentMap<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AssignmentAlias {
    actor: String,
    appointment: AppointmentAuthority,
    alias: NonZeroU64,
}

type AssignmentMap<'a> = BTreeMap<(&'a str, &'a str, i64), NonZeroU64>;

fn assignment_ids<'a>(
    rows: &'a [AssignmentAlias],
    actors: &BTreeMap<&str, NonZeroU64>,
) -> Option<AssignmentMap<'a>> {
    let mut result = BTreeMap::new();
    let mut public = HashSet::new();
    for row in rows {
        let id = row.appointment.appointment_id.as_str();
        let key = (row.actor.as_str(), id, row.appointment.epoch);
        if !actors.contains_key(row.actor.as_str())
            || !team_wire::identifier(id)
            || row.appointment.epoch < 0
            || !public.insert(row.alias)
            || result.insert(key, row.alias).is_some()
        {
            return None;
        }
    }
    Some(result)
}

impl<'a> DocumentReadbackHostRoster<'a> {
    pub fn from_trusted_adapter(
        owner: &'a FixtureCaller,
        scope: DocumentReadbackScope<'a>,
        binding: DocumentReadbackHostRosterBinding,
        actors: &[(&'a str, NonZeroU64)],
        cases: &[(&'a str, NonZeroU64)],
    ) -> Option<Self> {
        let actors = canonical_ids(actors)?;
        let cases = canonical_ids(cases)?;
        if roster_digest(owner, scope, &actors, &cases)? != binding.ids {
            return None;
        }
        Some(Self {
            owner,
            scope,
            binding,
            physical_id: None,
            actors,
            cases,
            assignments: None,
        })
    }

    #[cfg(unix)]
    pub(crate) fn bind_source_machine(mut self, physical_id: &'a str) -> Self {
        self.physical_id = Some(physical_id);
        self
    }

    /// An opted-in view joins two trusted alias maps to exact ledger
    /// appointments. The private mapping also scopes the resume cursor.
    pub(crate) fn bind_assignments(
        self,
        registered: Option<&'a [AssignmentAlias]>,
        current: Option<&'a [AssignmentAlias]>,
    ) -> Option<Self> {
        match (registered, current) {
            (None, None) => Some(self),
            (Some(registered), Some(current)) => {
                let expected = assignment_ids(registered, &self.actors)?;
                let actual = assignment_ids(current, &self.actors)?;
                if expected != actual {
                    return None;
                }
                self.with_assignment_aliases(actual)
            }
            _ => None,
        }
    }

    /// The registration supplies aliases. Only the ledger's live event
    /// parties may resolve them when the adapter omits its current map.
    #[cfg(unix)]
    pub(crate) fn bind_ledger_roster(mut self, registered: &'a [AssignmentAlias]) -> Option<Self> {
        let assignments = assignment_ids(registered, &self.actors)?;
        self.binding.ledger_roster = true;
        self.with_assignment_aliases(assignments)
    }

    fn with_assignment_aliases(mut self, assignments: AssignmentMap<'a>) -> Option<Self> {
        let ordered: Vec<_> = assignments.iter().collect();
        self.binding.assignments = Some(sha256(&serde_json::to_vec(&ordered).ok()?));
        self.assignments = Some(assignments);
        Some(self)
    }

    pub(crate) fn allows_assignment(&self, alias: Option<NonZeroU64>) -> bool {
        !self.binding.ledger_roster || alias.is_some()
    }

    pub(crate) fn binding(&self) -> DocumentReadbackHostRosterBinding {
        self.binding
    }

    pub(crate) fn has_agent_view(&self) -> bool {
        self.assignments.is_some()
    }

    pub(crate) fn assignment_alias(
        &self,
        actor: &str,
        authority: &AppointmentAuthority,
    ) -> Option<NonZeroU64> {
        self.assignments
            .as_ref()?
            .get(&(actor, authority.appointment_id.as_str(), authority.epoch))
            .copied()
    }

    pub(crate) fn physical_scope(&self) -> Option<&str> {
        self.physical_id
    }

    pub(crate) fn covers(&self, readback: &DocumentReadback) -> bool {
        self.actors.contains_key(readback.executor.as_str())
            && self.actors.contains_key(readback.receipt.observer.as_str())
            && self.cases.contains_key(readback.case_id.as_str())
    }

    pub(crate) fn public_ids(&self, actor: &str, case: &str) -> Option<(String, String)> {
        Some((
            format!("actor-{}", self.actors.get(actor)?),
            format!("case-{}", self.cases.get(case)?),
        ))
    }

    fn project(&self, device_id: &str, event: DocumentReadbackEvent) -> Option<HostReadbackEvent> {
        let receipt = &event.readback.receipt;
        let executor = self.actors.get(event.readback.executor.as_str())?;
        let observer = self.actors.get(receipt.observer.as_str())?;
        let case = self.cases.get(event.readback.case_id.as_str())?;
        Some(HostReadbackEvent {
            kind: "readback",
            seq: event.seq,
            measured_at: event.measured_at?,
            observed_at: receipt.observed_at,
            executor_id: format!("actor-{executor}"),
            observer_id: format!("actor-{observer}"),
            case_id: format!("case-{case}"),
            source_revision: event.readback.source.revision,
            evidence: HostReadbackReference {
                device_id: device_id.into(),
                seq: event.seq,
            },
        })
    }
}

fn canonical_ids<'a>(entries: &[(&'a str, NonZeroU64)]) -> Option<BTreeMap<&'a str, NonZeroU64>> {
    let mut ids = BTreeMap::new();
    let mut public_ids = HashSet::new();
    for &(name, id) in entries {
        if name.trim().is_empty() || ids.insert(name, id).is_some() || !public_ids.insert(id) {
            return None;
        }
    }
    Some(ids)
}

fn roster_digest(
    owner: &FixtureCaller,
    scope: DocumentReadbackScope<'_>,
    actors: &BTreeMap<&str, NonZeroU64>,
    cases: &BTreeMap<&str, NonZeroU64>,
) -> Option<[u8; 32]> {
    let canonical = serde_json::to_vec(&(
        "document-readback-roster-v1",
        &owner.0,
        scope.registration_id,
        scope.reader_device,
        scope.source_device,
        actors,
        cases,
    ))
    .ok()?;
    Some(sha256(&canonical))
}

/// A locator within a currently authorized page of the same device stream.
/// The host resolves it with a fresh full read for that registration.
#[derive(Serialize)]
struct HostReadbackReference {
    device_id: String,
    seq: u64,
}

#[derive(Serialize)]
struct HostReadbackEvent {
    kind: &'static str,
    seq: u64,
    measured_at: String,
    observed_at: i64,
    executor_id: String,
    observer_id: String,
    case_id: String,
    source_revision: i64,
    #[serde(rename = "ref")]
    evidence: HostReadbackReference,
}

#[derive(Serialize)]
pub struct DocumentReadbackHostPage {
    #[serde(skip)]
    cursor: DocumentReadbackHostCursor,
    device_id: String,
    seq: u64,
    measured_at: String,
    retained_after: u64,
    events: Vec<HostReadbackEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agents: Option<Vec<AgentEvidence>>,
}

/// A position bound to the original registration, roster and consent window.
/// Retained by the trusted adapter outside the public response.
#[derive(Clone)]
pub struct DocumentReadbackHostCursor {
    position: DocumentReadbackCursor,
    binding: DocumentReadbackHostRosterBinding,
    consent_from: i64,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum DocumentReadbackHostResponse {
    Full(DocumentReadbackHostPage),
    Delta(DocumentReadbackHostPage),
    /// Discard the old history and request a full page.
    Gone,
    /// Hide cached facts for this scope until an authorized response arrives.
    Unavailable,
}

impl DocumentReadbackHostResponse {
    /// For the trusted adapter. Keep this cursor with its original scope.
    /// The serialized page omits the registration and reader identifiers.
    pub fn resume_cursor(&self) -> Option<&DocumentReadbackHostCursor> {
        match self {
            Self::Full(page) | Self::Delta(page) => Some(&page.cursor),
            Self::Gone | Self::Unavailable => None,
        }
    }
}

impl Ledger {
    /// Read a minimal host page. The local adapter resolves current consent
    /// and public IDs for this registration on each call. The ledger verifies
    /// current document participants separately from those aliases. An unavailable
    /// source or lookup returns an empty status without ledger error details.
    pub fn document_readback_host_response(
        &self,
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        consent: Option<&DocumentReadbackConsent<'_>>,
        roster: Option<&DocumentReadbackHostRoster<'_>>,
        after_seq: Option<&DocumentReadbackHostCursor>,
        now: i64,
    ) -> DocumentReadbackHostResponse {
        use DocumentReadbackHostResponse::{Delta, Full, Gone, Unavailable};

        let (Some(roster), Some(consent_from)) = (
            roster.filter(|roster| roster.owner.0 == owner.0 && roster.scope == scope),
            consent.and_then(|proof| proof.authorized_since(owner, scope, now)),
        ) else {
            return Unavailable;
        };
        if after_seq.is_some_and(|cursor| {
            cursor.binding != roster.binding || cursor.consent_from != consent_from
        }) {
            return Unavailable;
        }
        let mut assignments = roster.has_agent_view().then(DocumentAgentAliases::new);
        let Ok(DocumentReadbackSnapshot::Full(page)) = self.document_readback_machine_snapshot(
            owner,
            scope,
            consent,
            None,
            now,
            Some(DocumentHostProjection {
                roster,
                aliases: assignments.as_mut(),
            }),
        ) else {
            return Unavailable;
        };
        if after_seq.is_some_and(|cursor| {
            !cursor
                .position
                .can_resume(scope, page.cursor.seq, &page.cursor.measured_at)
        }) {
            return Unavailable;
        }
        // Check public IDs for retained events even when the delta is empty.
        let mut agents = assignments
            .as_ref()
            .map(|_| AgentEvidenceList::new("document", &page.cursor.device_id));
        let mut events = Vec::with_capacity(page.events.len());
        for event in page.events {
            let aliases = assignments
                .as_ref()
                .and_then(|values| values.get(&event.readback.receipt.observation.execution_id));
            let Some(projected) = roster.project(&page.cursor.device_id, event) else {
                return Unavailable;
            };
            if let (Some(agents), Some([writer, observer])) = (&mut agents, aliases) {
                agents.observe(*writer, &projected.executor_id, "executor", projected.seq);
                agents.observe(*observer, &projected.observer_id, "observer", projected.seq);
            }
            events.push(projected);
        }
        let agents = agents.map(AgentEvidenceList::into_rows);
        if let Some(after) = after_seq {
            if after.position.seq < page.retained_after {
                return Gone;
            }
            events.retain(|event| event.seq > after.position.seq);
        }

        let result = DocumentReadbackHostPage {
            device_id: page.cursor.device_id.clone(),
            seq: page.cursor.seq,
            measured_at: page.cursor.measured_at.clone(),
            retained_after: page.retained_after,
            events,
            agents,
            cursor: DocumentReadbackHostCursor {
                position: page.cursor,
                binding: roster.binding,
                consent_from,
            },
        };
        if after_seq.is_some() {
            Delta(result)
        } else {
            Full(result)
        }
    }
}

//! Read-only role evidence for the active, event-backed part of a device
//! roster. Neither an alias table alone nor an expired event creates a row.
use serde::Serialize;
use std::{collections::BTreeMap, num::NonZeroU64};

#[derive(Serialize)]
pub(crate) struct AgentEvidence {
    agent_id: String,
    assignment_id: String,
    roles: [String; 1],
    evidence: Vec<Reference>,
}

#[derive(Serialize)]
struct Reference {
    stream: &'static str,
    device_id: String,
    seq: u64,
}

pub(crate) struct AgentEvidenceList<'a> {
    stream: &'static str,
    device_id: &'a str,
    rows: BTreeMap<NonZeroU64, AgentEvidence>,
}

impl<'a> AgentEvidenceList<'a> {
    pub(crate) fn new(stream: &'static str, device_id: &'a str) -> Self {
        Self {
            stream,
            device_id,
            rows: BTreeMap::new(),
        }
    }

    pub(crate) fn observe(&mut self, alias: Option<NonZeroU64>, agent: &str, role: &str, seq: u64) {
        let Some(alias) = alias else { return };
        let row = self.rows.entry(alias).or_insert_with(|| AgentEvidence {
            agent_id: agent.into(),
            assignment_id: format!("assignment-{alias}"),
            roles: [role.into()],
            evidence: Vec::new(),
        });
        // Each stream projects events in sequence order; treat re-evaluation
        // of the same position as the same evidence.
        if row
            .evidence
            .last()
            .is_none_or(|previous| previous.seq != seq)
        {
            row.evidence.push(Reference {
                stream: self.stream,
                device_id: self.device_id.into(),
                seq,
            });
        }
    }

    pub(crate) fn into_rows(self) -> Vec<AgentEvidence> {
        self.rows.into_values().collect()
    }
}

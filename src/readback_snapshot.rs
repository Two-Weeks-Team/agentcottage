use crate::{
    DocumentReadback, DocumentReadbackConsent, DocumentReadbackScope, Error, FixtureCaller, Ledger,
    settlement::document_readback_on, team_wire,
};
use rusqlite::Transaction;
use std::collections::HashSet;

/// A position assigned by the source's readback stream. The retention deadline
/// uses the same trusted local clock as the ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentReadbackEntry<'a> {
    pub seq: u64,
    pub execution_id: &'a str,
    pub retain_until: i64,
}

/// A complete retained window supplied by a trusted adapter for this scope.
/// A receipt keeps the same sequence across delivery and restart. Entries cover
/// every sequence in (retained_after, through_seq] and expire in sequence order.
/// The source supplies measured_at in UTC independently of the request clock.
#[derive(Debug, Clone, Copy)]
pub struct DocumentReadbackWindow<'a> {
    pub scope: DocumentReadbackScope<'a>,
    pub retained_after: u64,
    pub through_seq: u64,
    pub measured_at: &'a str,
    pub entries: &'a [DocumentReadbackEntry<'a>],
}

/// A resume position for one registration and device pair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentReadbackCursor {
    pub registration_id: String,
    pub reader_device: String,
    pub device_id: String,
    pub seq: u64,
    pub measured_at: String,
}

impl DocumentReadbackCursor {
    pub(crate) fn can_resume(
        &self,
        scope: DocumentReadbackScope<'_>,
        through_seq: u64,
        measured_at: &str,
    ) -> bool {
        self.registration_id == scope.registration_id
            && self.reader_device == scope.reader_device
            && self.device_id == scope.source_device
            && self.seq <= through_seq
            && team_wire::utc(&self.measured_at)
            && self.measured_at.as_str() <= measured_at
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentReadbackEvent {
    pub seq: u64,
    /// The device's original sample when the durable source supplies one.
    pub measured_at: Option<String>,
    pub readback: DocumentReadback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentReadbackPage {
    pub cursor: DocumentReadbackCursor,
    /// Discard any cached events through this position, even on an empty delta.
    pub retained_after: u64,
    pub events: Vec<DocumentReadbackEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentReadbackSnapshot {
    Full(DocumentReadbackPage),
    Delta(DocumentReadbackPage),
    /// The cursor predates retained history. Fetch a full snapshot.
    Gone,
    /// Authorization or the source window could not be verified. Hide any
    /// previously displayed facts for this scope until a verified response.
    Unavailable,
}

impl DocumentReadbackWindow<'_> {
    pub(crate) fn retained(&self, now: i64) -> Option<(u64, Vec<DocumentReadbackEntry<'_>>)> {
        let mut entries = self.entries.to_vec();
        entries.sort_unstable_by_key(|entry| entry.seq);
        entries.dedup();
        let mut seq = self.retained_after;
        let mut deadline = i64::MIN;
        let mut executions = HashSet::new();
        for entry in &entries {
            if seq.checked_add(1) != Some(entry.seq)
                || entry.retain_until < deadline
                || !executions.insert(entry.execution_id)
            {
                return None;
            }
            seq = entry.seq;
            deadline = entry.retain_until;
        }
        if seq != self.through_seq {
            return None;
        }
        let expired = entries.partition_point(|entry| entry.retain_until <= now);
        let retained_after = entries[..expired]
            .last()
            .map_or(self.retained_after, |entry| entry.seq);
        entries.drain(..expired);
        Some((retained_after, entries))
    }
}

impl Ledger {
    /// Supply a full page, or events after a scoped cursor. The adapter must
    /// resolve live consent and the retained window for every call. Every
    /// retained receipt is rechecked in one ledger read transaction, including
    /// receipts already seen by the reader.
    pub fn document_readback_snapshot(
        &self,
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        consent: Option<&DocumentReadbackConsent<'_>>,
        window: Option<&DocumentReadbackWindow<'_>>,
        after_seq: Option<&DocumentReadbackCursor>,
        now: i64,
    ) -> Result<DocumentReadbackSnapshot, Error> {
        use DocumentReadbackSnapshot::Unavailable;

        let (Some(window), Some(authorized_since)) = (
            window,
            consent.and_then(|proof| proof.authorized_since(owner, scope, now)),
        ) else {
            return Ok(Unavailable);
        };
        if window.scope != scope {
            return Ok(Unavailable);
        }
        let tx = self.connection.unchecked_transaction()?;
        snapshot_on(&tx, owner, authorized_since, window, after_seq, now, |_| {
            Ok(true)
        })
    }
}

pub(crate) fn snapshot_on(
    tx: &Transaction<'_>,
    owner: &FixtureCaller,
    authorized_since: i64,
    window: &DocumentReadbackWindow<'_>,
    after_seq: Option<&DocumentReadbackCursor>,
    now: i64,
    mut current: impl FnMut(&DocumentReadback) -> Result<bool, Error>,
) -> Result<DocumentReadbackSnapshot, Error> {
    use DocumentReadbackSnapshot::{Delta, Full, Gone, Unavailable};

    let scope = window.scope;
    if !team_wire::identifier(scope.source_device)
        || !team_wire::identifier(scope.reader_device)
        || !team_wire::utc(window.measured_at)
        || after_seq
            .is_some_and(|cursor| !cursor.can_resume(scope, window.through_seq, window.measured_at))
    {
        return Ok(Unavailable);
    }
    let Some((retained_after, entries)) = window.retained(now) else {
        return Ok(Unavailable);
    };
    let after = after_seq.map_or(retained_after, |cursor| cursor.seq);
    let gone = after < retained_after;
    let mut events = Vec::new();
    for entry in entries {
        let Some(readback) =
            document_readback_on(tx, owner, scope, authorized_since, entry.execution_id, now)?
        else {
            return Ok(Unavailable);
        };
        if !current(&readback)? {
            return Ok(Unavailable);
        }
        if !gone && entry.seq > after {
            events.push(DocumentReadbackEvent {
                seq: entry.seq,
                measured_at: None,
                readback,
            });
        }
    }
    if gone {
        return Ok(Gone);
    }
    let page = DocumentReadbackPage {
        cursor: DocumentReadbackCursor {
            registration_id: scope.registration_id.into(),
            reader_device: scope.reader_device.into(),
            device_id: scope.source_device.into(),
            seq: window.through_seq,
            measured_at: window.measured_at.into(),
        },
        retained_after,
        events,
    };
    Ok(if after_seq.is_some() {
        Delta(page)
    } else {
        Full(page)
    })
}

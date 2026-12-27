//! Opt-in team.v1 protocol. Parsing and recording a request confer no
//! authority to approve, start, or write. No transport is enabled here.
use crate::{Decision, Error, FixtureCaller, Ledger, decision, sha256};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum WireError {
    #[error("invalid team.v1 message")]
    Invalid,
    #[error("request unavailable in the current session")]
    Denied,
    #[error("inconsistent request or operation")]
    Conflict,
    #[error(transparent)]
    Ledger(#[from] Error),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Action {
    Inspect,
    Prepare,
    Decide,
    Status,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Choice {
    Approve,
    Reject,
    Revoke,
}

fn choice<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Choice>, D::Error> {
    Choice::deserialize(d).map(Some)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TeamEnvelopeV1 {
    pub schema: String,
    pub project_id: String,
    pub room_id: String,
    pub case_id: String,
    pub request_id: String,
    pub operation_id: String,
    pub revision: i64,
    pub assignment_epoch: i64,
    pub action: Action,
    pub actor_id: String,
    pub device_id: String,
    pub role_id: String,
    pub target_id: String,
    pub source_digest: String,
    pub target_digest: String,
    pub draft_digest: String,
    pub expires_at: String,
    #[serde(
        default,
        deserialize_with = "choice",
        skip_serializing_if = "Option::is_none"
    )]
    pub decision: Option<Choice>,
}

pub(crate) fn identifier(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id.as_bytes()[0].is_ascii_alphanumeric()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

fn digest(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

// Exact UTC seconds give one representation and chronological byte order.
pub(crate) fn utc(time: &str) -> bool {
    let bytes = time.as_bytes();
    if bytes.len() != 20
        || !bytes
            .iter()
            .zip(b"0000-00-00T00:00:00Z")
            .all(|(b, pattern)| {
                if *pattern == b'0' {
                    b.is_ascii_digit()
                } else {
                    b == pattern
                }
            })
    {
        return false;
    }
    let number = |start, end| time[start..end].parse::<u32>().unwrap();
    crate::project_memory::calendar_date(&time[..10])
        && number(11, 13) < 24
        && number(14, 16) < 60
        && number(17, 19) < 60
}

pub fn validate(e: &TeamEnvelopeV1) -> Result<(), WireError> {
    if e.schema != "team.v1"
        || e.target_id != "schedule.md"
        || e.revision <= 0
        || e.assignment_epoch <= 0
        || ![
            &e.project_id,
            &e.room_id,
            &e.case_id,
            &e.request_id,
            &e.operation_id,
            &e.actor_id,
            &e.device_id,
        ]
        .iter()
        .all(|s| identifier(s))
        || ![&e.source_digest, &e.target_digest, &e.draft_digest]
            .iter()
            .all(|s| digest(s))
        || !utc(&e.expires_at)
        || (e.role_id != "owner" && crate::RolePolicy::actions(&e.role_id).is_none())
        || (e.action == Action::Decide) != e.decision.is_some()
        || (e.action == Action::Decide && e.role_id != "owner")
    {
        return Err(WireError::Invalid);
    }
    Ok(())
}

pub fn decode(line: &[u8]) -> Result<TeamEnvelopeV1, WireError> {
    let e = serde_json::from_slice(line).map_err(|_| WireError::Invalid)?;
    validate(&e)?;
    Ok(e)
}

pub(crate) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS team_requests (
        request_id TEXT PRIMARY KEY NOT NULL,
        operation_id TEXT NOT NULL,
        prepared INTEGER NOT NULL,
        body_digest BLOB NOT NULL,
        effect_digest BLOB NOT NULL,
        evidence_id INTEGER NOT NULL REFERENCES project_evidence(id)
    );
    CREATE INDEX IF NOT EXISTS team_request_operation ON team_requests(operation_id);
    CREATE TABLE IF NOT EXISTS bridge_operations (
        operation_id TEXT PRIMARY KEY NOT NULL,
        state TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS team_operation_devices (
        operation_id TEXT PRIMARY KEY NOT NULL,
        origin_device TEXT NOT NULL,
        decision_device TEXT
    );",
    )
}

/// Supplied by the authenticated adapter, independently of the request.
/// UTC is the wall clock, while ledger windows use trusted local ticks.
pub struct Session<'a> {
    pub actor: &'a FixtureCaller,
    pub device: &'a str,
    pub role: &'a str,
    pub assignment_epoch: i64,
    pub utc: &'a str,
    pub now: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Admission {
    New,
    Replay,
}

fn fingerprint<T: Serialize>(value: &T) -> Result<[u8; 32], WireError> {
    Ok(sha256(
        &serde_json::to_vec(value).map_err(|_| WireError::Invalid)?,
    ))
}

// A decision can arrive from the owner's other authenticated device.
// Keep the original device for preparation and pin the first decision
// inside the same immediate transaction as the validated request.
fn bind_device(tx: &Transaction<'_>, e: &TeamEnvelopeV1, existing: bool) -> Result<(), WireError> {
    let devices = tx
        .query_row(
            "SELECT origin_device,decision_device FROM team_operation_devices
             WHERE operation_id=?1",
            [&e.operation_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)),
        )
        .optional()?;
    let Some((origin, decision)) = devices else {
        if existing || !matches!(e.action, Action::Inspect | Action::Prepare) {
            return Err(WireError::Conflict);
        }
        tx.execute(
            "INSERT INTO team_operation_devices(operation_id,origin_device) VALUES(?1,?2)",
            params![e.operation_id, e.device_id],
        )?;
        return Ok(());
    };
    let permitted = match e.action {
        Action::Decide if decision.is_none() => {
            tx.execute(
                "UPDATE team_operation_devices SET decision_device=?2
                WHERE operation_id=?1 AND decision_device IS NULL",
                params![e.operation_id, e.device_id],
            )? == 1
        }
        Action::Decide => decision.as_ref() == Some(&e.device_id),
        Action::Prepare | Action::Inspect => origin == e.device_id,
        Action::Status | Action::Cancel => {
            origin == e.device_id || decision.as_ref() == Some(&e.device_id)
        }
    };
    if !permitted {
        return Err(WireError::Conflict);
    }
    Ok(())
}

/// A refresh can extend the lifetime of an operation but cannot replace its
/// authority. A grant ID has an immutable interval and irreversible revocation.
/// At least one of the grants from the original publication must still be live.
fn require_continuity(
    tx: &Transaction<'_>,
    original: i64,
    current: i64,
    now: i64,
) -> Result<(), WireError> {
    let allowed: bool = tx.query_row(
        "SELECT NOT EXISTS (
            SELECT 1 FROM project_cutoffs c JOIN project_evidence e USING(case_id)
            WHERE e.id=?1 AND e.id<=c.through_id
         ) AND EXISTS (
            SELECT 1 FROM project_reads b JOIN wiki_grants g ON g.id=b.grant_id
            WHERE b.evidence_id=?1 AND g.revoked=0 AND g.valid_from<=?2 AND ?2<g.valid_until
         )",
        params![original, now],
        |r| r.get(0),
    )?;
    if !allowed {
        return Err(WireError::Denied);
    }
    if original == current {
        return Ok(());
    }

    // Compare each consecutive publication with its predecessor. Checking
    // only the endpoints misses a lapse followed by a fresh observation.
    let continuous: bool = tx.query_row(
        "WITH chain AS (
            SELECT e.id, e.shared_at, e.revision, e.digest,
                   LAG(e.expires_at) OVER (ORDER BY e.id) AS previous_expiry
            FROM project_evidence e JOIN project_evidence first ON e.case_id=first.case_id
            WHERE first.id=?1 AND e.id BETWEEN ?1 AND ?2
         )
         SELECT EXISTS (SELECT 1 FROM chain WHERE id=?2) AND NOT EXISTS (
            SELECT 1 FROM chain c JOIN project_evidence first ON first.id=?1
            WHERE c.shared_at>=c.previous_expiry OR c.revision<>first.revision
                OR c.digest<>first.digest
         )",
        params![original, current],
        |r| r.get(0),
    )?;
    if !continuous {
        return Err(WireError::Denied);
    }
    Ok(())
}

// The original preparation must still have a live read grant. A later
// publication or newly issued grant cannot substitute for that preparation.
pub(crate) fn started_receipt_evidence(
    tx: &Transaction<'_>,
    execution_id: &str,
    operation_id: &str,
    case_id: &str,
    now: i64,
) -> rusqlite::Result<Option<i64>> {
    tx.query_row(
        "SELECT q.evidence_id FROM team_writes w
         JOIN execution_outbox x ON x.id=w.execution_id
         JOIN team_requests q ON q.operation_id=w.operation_id AND q.prepared=1
         JOIN project_evidence ev ON ev.id=q.evidence_id
         JOIN project_reads b ON b.evidence_id=ev.id
         JOIN wiki_grants g ON g.id=b.grant_id
         WHERE w.execution_id=?1 AND w.operation_id=?2 AND ev.case_id=?3
           AND x.started_at<=?4 AND x.cancelled_at IS NULL
           AND g.revoked=0 AND g.valid_from<=?4 AND ?4<g.valid_until
           AND NOT EXISTS (SELECT 1 FROM project_removals WHERE case_id=?3)",
        params![execution_id, operation_id, case_id, now],
        |row| row.get(0),
    )
    .optional()
}

impl Ledger {
    /// Records identity only. Even a replay must still resolve the same
    /// authorized reference. Do not return the prior request or any content.
    pub fn admit_team_request(
        &mut self,
        s: &Session<'_>,
        e: &TeamEnvelopeV1,
    ) -> Result<Admission, WireError> {
        let tx = self.write_transaction()?;
        let case = decision::active_case(&tx, &e.case_id, s.now)?;
        decision::require_owner(&case, s.actor)?;
        let result = admit_on(&tx, s, e, None)?;
        tx.commit()?;
        Ok(result)
    }
}

// The caller validates the owner or the live read-only team assignment
// in this same transaction, before looking up even a replay.
pub(crate) fn admit_on(
    tx: &Transaction<'_>,
    s: &Session<'_>,
    e: &TeamEnvelopeV1,
    started_status: Option<&str>,
) -> Result<Admission, WireError> {
    validate(e)?;
    if e.actor_id != s.actor.0
        || e.role_id != s.role
        || e.device_id != s.device
        || e.assignment_epoch != s.assignment_epoch
        || !utc(s.utc)
        || s.utc >= e.expires_at.as_str()
    {
        return Err(WireError::Denied);
    }
    let case = decision::active_case(tx, &e.case_id, s.now)?;
    if case.target != e.target_id {
        return Err(WireError::Denied);
    }
    let evidence = if let Some(id) = started_status {
        // Status discloses receipts only. Use the original preparation and
        // its live read grant, never a new reference or a reissued grant.
        if e.action != Action::Status || e.role_id != "owner" {
            return Err(WireError::Denied);
        }
        decision::require_owner(&case, s.actor)?;
        started_receipt_evidence(tx, id, &e.operation_id, &e.case_id, s.now)?
            .ok_or(WireError::Denied)?
    } else {
        if !crate::attention::case_attention_ready(tx, &case, s.now)? {
            return Err(WireError::Denied);
        }
        let evidence: i64 = tx
            .query_row(
                "SELECT e.id FROM project_current e JOIN project_cases c USING(case_id)
             WHERE c.case_id=?1 AND c.project_id=?2 AND c.room_id=?3
               AND e.revision=?4 AND lower(hex(e.digest))=?5",
                params![
                    e.case_id,
                    e.project_id,
                    e.room_id,
                    e.revision,
                    e.source_digest
                ],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(WireError::Denied)?;
        if !matches!(
            decision::resolve_source(tx, &case, s.now)?,
            Decision::Ready(_)
        ) {
            return Err(WireError::Denied);
        }
        evidence
    };
    let body = fingerprint(e)?;
    // Pre-split receipts included a device string in the immutable
    // tuple. They cannot tell us who decided, so retain that restriction.
    // New receipts use null in that slot and separate device bindings.
    let legacy: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM team_requests WHERE operation_id=?1)
                AND NOT EXISTS (SELECT 1 FROM team_operation_devices WHERE operation_id=?1)",
        [&e.operation_id],
        |r| r.get(0),
    )?;
    let effect = fingerprint(&(
        &e.project_id,
        &e.room_id,
        &e.case_id,
        e.revision,
        e.assignment_epoch,
        &e.actor_id,
        legacy.then_some(&e.device_id),
        &e.role_id,
        &e.target_id,
        &e.source_digest,
        &e.target_digest,
        &e.draft_digest,
    ))?;
    let operation = tx
        .query_row(
            "SELECT MIN(evidence_id), MAX(prepared), MIN(effect_digest=?2)
             FROM team_requests WHERE operation_id=?1 GROUP BY operation_id",
            params![e.operation_id, effect],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, bool>(1)?,
                    r.get::<_, bool>(2)?,
                ))
            },
        )
        .optional()?;
    let (anchor, prepared) = match operation {
        Some((_, _, false)) => return Err(WireError::Conflict),
        Some((first, prepared, true)) => {
            if started_status.is_some() {
                if !prepared || first != evidence || legacy {
                    return Err(WireError::Denied);
                }
            } else {
                require_continuity(tx, first, evidence, s.now)?;
            }
            (first, prepared)
        }
        None => (evidence, false),
    };
    if let Some(prior) = tx
        .query_row(
            "SELECT body_digest FROM team_requests WHERE request_id=?1",
            [&e.request_id],
            |r| r.get::<_, [u8; 32]>(0),
        )
        .optional()?
    {
        if prior != body {
            return Err(WireError::Conflict);
        }
        return Ok(Admission::Replay);
    }
    if !prepared && !matches!(e.action, Action::Inspect | Action::Prepare) {
        return Err(WireError::Conflict);
    }
    if !legacy {
        bind_device(tx, e, operation.is_some())?;
    }
    tx.execute(
        "INSERT INTO team_requests
                (request_id,operation_id,prepared,body_digest,effect_digest,evidence_id)
             VALUES (?1,?2,?3,?4,?5,?6)",
        params![
            e.request_id,
            e.operation_id,
            e.action == Action::Prepare,
            body,
            effect,
            anchor
        ],
    )?;
    Ok(Admission::New)
}

//! The device journals a C5 action only alongside its real provenance write.
//! Reads of the journal resolve current authority and emit public aliases.
use super::{
    CacheCandidateOpinion, CacheCandidatePlan, CacheCandidateReadContext, CacheReviewReason,
    CacheReviewVote, current_project_reference, unavailable,
};
use crate::readback_agents::{AgentEvidence, AgentEvidenceList};
use crate::{
    AppointmentAuthority, DocumentReadbackCursor, DocumentReadbackEntry,
    DocumentReadbackHostRoster, DocumentReadbackHostRosterBinding, DocumentReadbackScope,
    DocumentReadbackWindow, Error, FixtureCaller, Ledger, WikiOperation, Window, appointment,
    decision, team_wire, wiki,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, num::NonZeroU64};

pub(crate) mod consultation;

pub(super) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cache_work_events (
            device TEXT NOT NULL,
            physical_id TEXT NOT NULL,
            registration TEXT NOT NULL,
            seq INTEGER NOT NULL CHECK(seq>0),
            read_id INTEGER NOT NULL REFERENCES cache_candidate_reads(id),
            kind TEXT NOT NULL CHECK(kind IN ('read','opinion')),
            measured_at TEXT NOT NULL,
            retain_until INTEGER NOT NULL,
            PRIMARY KEY(device,physical_id,registration,seq),
            UNIQUE(read_id,kind)
        );",
    )?;
    consultation::install(tx)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Sample {
    device_id: String,
    measured_at: String,
    retain_until: i64,
}

pub(super) enum Kind {
    Read,
    Opinion,
}

pub(super) fn record_on(
    tx: &Transaction<'_>,
    c: &CacheCandidateReadContext<'_>,
    read_id: i64,
    kind: Kind,
    sample: &Sample,
) -> Result<(), Error> {
    let seq = next_seq(tx, c, sample)?;
    let kind = match kind {
        Kind::Read => "read",
        Kind::Opinion => "opinion",
    };
    tx.execute(
        "INSERT INTO cache_work_events(device,physical_id,registration,seq,read_id,kind,measured_at,retain_until)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
        params![c.device, c.physical_id, c.plan.registration, seq, read_id, kind, sample.measured_at, sample.retain_until],
    )?;
    Ok(())
}

fn next_seq(
    tx: &Transaction<'_>,
    c: &CacheCandidateReadContext<'_>,
    sample: &Sample,
) -> Result<i64, Error> {
    if sample.device_id != c.device
        || !team_wire::utc(&sample.measured_at)
        || sample.retain_until <= c.now
    {
        return Err(Error::InvalidTransition);
    }
    let namespace = params![c.device, c.physical_id, c.plan.registration];
    let latest: Option<(i64, String, i64)> = tx
        .query_row(
            "SELECT seq,measured_at,retain_until FROM cache_work_events
             WHERE device=?1 AND physical_id=?2 AND registration=?3
             UNION ALL
             SELECT seq,measured_at,retain_until FROM cache_consultation_events
             WHERE device=?1 AND physical_id=?2 AND registration=?3
             ORDER BY seq DESC LIMIT 1",
            namespace,
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if latest
        .as_ref()
        .is_some_and(|(_, at, until)| sample.measured_at < *at || sample.retain_until < *until)
    {
        return Err(Error::InvalidTransition);
    }
    latest
        .map_or(0, |h| h.0)
        .checked_add(1)
        .ok_or(Error::InvalidTransition)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Scope {
    id: String,
    generation: NonZeroU64,
    registration_window: Window,
    consent_generation: NonZeroU64,
    #[serde(default)]
    consultations: Vec<consultation::Allowed>,
    /// Current consent window of the C5 source registration.
    window: Window,
}

impl Scope {
    fn live(&self, now: i64) -> bool {
        team_wire::identifier(&self.id)
            && 0 <= self.registration_window.from
            && self.registration_window.from <= self.window.from
            && now < self.registration_window.until
            && self.window.from <= now
            && now < self.window.until
    }

    fn namespace(&self) -> String {
        format!(
            "{}.{}.{}.{}",
            self.id, self.generation, self.consent_generation, self.window.from
        )
    }
}

pub(crate) struct Cursor {
    position: DocumentReadbackCursor,
    binding: DocumentReadbackHostRosterBinding,
    consent_from: i64,
    namespace: String,
    visible: Vec<u64>,
}

#[derive(Serialize)]
pub(crate) struct Page {
    #[serde(skip)]
    pub(crate) cursor: Cursor,
    device_id: String,
    seq: u64,
    measured_at: String,
    retained_after: u64,
    events: Vec<Event>,
    #[serde(skip_serializing_if = "Option::is_none")]
    agents: Option<Vec<AgentEvidence>>,
    // Positions covered by the source which carry no public fact in this roster.
    redacted: Vec<u64>,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(crate) enum Reply {
    Full(Page),
    Delta(Page),
    Gone,
    Unavailable {
        #[serde(skip_serializing_if = "Option::is_none")]
        missing: Option<&'static str>,
    },
}

#[derive(Serialize)]
struct Event {
    kind: &'static str,
    seq: u64,
    measured_at: String,
    agent_id: String,
    #[serde(skip)]
    assignment: Option<NonZeroU64>,
    role: String,
    case_id: String,
    source_revision: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    review: Option<Review>,
    #[serde(skip_serializing_if = "Option::is_none")]
    peer_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    previous: Option<Reference>,
    #[serde(rename = "ref")]
    reference: Reference,
}

#[derive(Serialize)]
struct Review {
    vote: CacheReviewVote,
    reason: CacheReviewReason,
}

#[derive(Serialize)]
struct Reference {
    stream: &'static str,
    device_id: String,
    seq: u64,
}

struct Row {
    seq: u64,
    read_id: i64,
    kind: String,
    measured_at: String,
    retain_until: i64,
    plan: String,
    physical_id: String,
    evidence_id: i64,
    case_id: String,
    revision: i64,
    author: String,
    role: String,
    authority: AppointmentAuthority,
    grant_id: String,
    read_at: i64,
    opinion: Option<(i64, String)>,
}

impl Row {
    fn current(
        &self,
        db: &Connection,
        q: &Query<'_>,
        namespace: &str,
    ) -> Result<Option<Event>, Error> {
        let Some((agent_id, case_id)) = q.roster.public_ids(&self.author, &self.case_id) else {
            return Ok(None);
        };
        let plan: CacheCandidatePlan =
            serde_json::from_str(&self.plan).map_err(|_| Error::InvalidTransition)?;
        if plan.mac != q.channel.source_device
            || plan.registration != namespace
            || self.physical_id != q.physical_id
            || self.read_at < q.consent_from
            || self.read_at > q.now
        {
            return Ok(None);
        }
        let case = decision::active_case(db, &self.case_id, q.now)?;
        decision::require_owner(&case, q.owner)?;
        wiki::require_grant(db, q.owner, &case.scope, WikiOperation::Read, q.now)?;
        if case.target != plan.target {
            return Ok(None);
        }
        let (evidence, source) = current_project_reference(db, &case, q.now)?;
        if evidence != self.evidence_id || source.version.revision != self.revision {
            return Ok(None);
        }
        let actor = FixtureCaller::from_trusted_adapter(&self.author);
        let role = appointment::require_read_propose_role(
            db,
            &self.authority,
            &actor,
            &case,
            (&plan.mac, &self.physical_id),
            q.now,
        )?;
        wiki::require_named_read(db, &actor, &case.scope, &self.grant_id, q.now)?;
        if role != self.role || !matches!(role.as_str(), "researcher" | "reviewer") {
            return Ok(None);
        }

        let assignment = q.roster.assignment_alias(&self.author, &self.authority);
        if !q.roster.allows_assignment(assignment) {
            return Ok(None);
        }
        let (kind, review) = if self.kind == "read" {
            ("cache_read", None)
        } else {
            let Some((at, value)) = &self.opinion else {
                return Err(Error::InvalidTransition);
            };
            let opinion: CacheCandidateOpinion =
                serde_json::from_str(value).map_err(|_| Error::InvalidTransition)?;
            if *at < self.read_at || *at > q.now || !opinion.valid_for(&role) {
                return Ok(None);
            }
            match opinion {
                CacheCandidateOpinion::Forecast { .. } => ("cache_opinion", None),
                CacheCandidateOpinion::Review { vote, reason, .. } => {
                    ("cache_review", Some(Review { vote, reason }))
                }
            }
        };
        Ok(Some(Event {
            kind,
            seq: self.seq,
            measured_at: self.measured_at.clone(),
            agent_id,
            assignment,
            role,
            case_id,
            source_revision: self.revision,
            review,
            peer_id: None,
            previous: None,
            reference: Reference {
                stream: "cache",
                device_id: plan.mac,
                seq: self.seq,
            },
        }))
    }
}

pub(crate) struct Query<'a> {
    pub(crate) owner: &'a FixtureCaller,
    pub(crate) channel: DocumentReadbackScope<'a>,
    pub(crate) roster: &'a DocumentReadbackHostRoster<'a>,
    pub(crate) binding: DocumentReadbackHostRosterBinding,
    pub(crate) physical_id: &'a str,
    pub(crate) consent_from: i64,
    pub(crate) scope: &'a Scope,
    pub(crate) now: i64,
}

impl Reply {
    fn unavailable() -> Self {
        Self::Unavailable { missing: None }
    }
}

impl Query<'_> {
    pub(crate) fn respond(&self, db: &Ledger, after: Option<&Cursor>) -> Reply {
        self.page(db, after).unwrap_or(Reply::unavailable())
    }

    fn page(&self, db: &Ledger, after: Option<&Cursor>) -> Result<Reply, Error> {
        if !self.scope.live(self.now) {
            return Ok(Reply::unavailable());
        }
        let namespace = self.scope.namespace();
        if after.is_some_and(|c| {
            c.binding != self.binding
                || c.consent_from != self.consent_from
                || c.namespace != namespace
        }) {
            return Ok(Reply::unavailable());
        }
        let tx = db.connection.unchecked_transaction()?;
        let mut statement = tx.prepare(
            "SELECT w.seq,w.read_id,w.kind,w.measured_at,w.retain_until,r.plan,r.physical_id,
                    r.evidence_id,e.case_id,e.revision,r.author,r.role,r.appointment_id,r.epoch,r.grant_id,
                    r.read_at,o.submitted_at,o.value
             FROM cache_work_events w JOIN cache_candidate_reads r ON w.read_id=r.id
             JOIN project_evidence e ON r.evidence_id=e.id
             LEFT JOIN cache_candidate_opinions o ON r.id=o.read_id
             WHERE w.device=?1 AND w.physical_id=?2 AND w.registration=?3 ORDER BY w.seq",
        )?;
        let scope = params![self.channel.source_device, self.physical_id, namespace];
        let rows = statement
            .query_map(scope, |r| {
                let opinion = r
                    .get::<_, Option<i64>>(16)?
                    .map(|at| Ok::<_, rusqlite::Error>((at, r.get(17)?)))
                    .transpose()?;
                Ok(Row {
                    seq: {
                        let value = r.get::<_, i64>(0)?;
                        u64::try_from(value)
                            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, value))?
                    },
                    read_id: r.get(1)?,
                    kind: r.get(2)?,
                    measured_at: r.get(3)?,
                    retain_until: r.get(4)?,
                    plan: r.get(5)?,
                    physical_id: r.get(6)?,
                    evidence_id: r.get(7)?,
                    case_id: r.get(8)?,
                    revision: r.get(9)?,
                    author: r.get(10)?,
                    role: r.get(11)?,
                    authority: AppointmentAuthority {
                        appointment_id: r.get(12)?,
                        epoch: r.get(13)?,
                    },
                    grant_id: r.get(14)?,
                    read_at: r.get(15)?,
                    opinion,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // A previous or unstamped product write cannot be backfilled from ticks or plan.seq.
        let incomplete: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM cache_candidate_reads r
             LEFT JOIN cache_candidate_opinions o ON r.id=o.read_id
             WHERE json_extract(r.plan,'$.mac')=?1 AND r.physical_id=?2
               AND json_extract(r.plan,'$.registration')=?3
               AND ((NOT EXISTS(SELECT 1 FROM cache_work_events w WHERE w.read_id=r.id AND w.kind='read'))
                 OR (o.read_id IS NOT NULL AND NOT EXISTS(
                   SELECT 1 FROM cache_work_events w WHERE w.read_id=r.id AND w.kind='opinion'))))",
            scope, |r| r.get(0),
        )?;
        if incomplete {
            return Ok(Reply::Unavailable {
                missing: Some("cache_work_measurement"),
            });
        }
        let stages = consultation::load_stages(&tx, self, &namespace)?;
        let mut timeline: Vec<_> = rows
            .iter()
            .map(|r| {
                (
                    r.seq,
                    r.measured_at.as_str(),
                    r.retain_until,
                    format!("candidate-{}-{}", r.kind, r.read_id),
                )
            })
            .chain(stages.iter().map(|s| {
                (
                    s.seq,
                    s.measured_at.as_str(),
                    s.retain_until,
                    format!("consultation-{}-{}", s.kind, s.consultation_id),
                )
            }))
            .collect();
        timeline.sort_unstable_by_key(|entry| entry.0);
        let Some((latest, last_utc, _, _)) = timeline.last() else {
            return Ok(Reply::Unavailable {
                missing: Some("cache_work_source"),
            });
        };
        if timeline.iter().any(|entry| !team_wire::utc(entry.1))
            || timeline.windows(2).any(|p| p[0].1 > p[1].1)
        {
            return Ok(Reply::unavailable());
        }
        let entries: Vec<_> = timeline
            .iter()
            .map(|(seq, _, until, id)| DocumentReadbackEntry {
                seq: *seq,
                execution_id: id,
                retain_until: *until,
            })
            .collect();
        let head = DocumentReadbackWindow {
            scope: self.channel,
            retained_after: 0,
            through_seq: *latest,
            measured_at: last_utc,
            entries: &entries,
        };
        let Some((retained_after, _)) = head.retained(self.now) else {
            return Ok(Reply::unavailable());
        };
        let prior = after.map_or(retained_after, |c| c.position.seq);
        if after.is_some_and(|c| !c.position.can_resume(self.channel, *latest, last_utc)) {
            return Ok(Reply::unavailable());
        }

        let mut public = BTreeMap::new();
        let linked_reviews = consultation::project(
            &tx,
            self,
            &namespace,
            retained_after,
            &rows,
            &stages,
            &mut public,
        )?;
        for row in rows.iter().filter(|r| r.seq > retained_after) {
            if row.kind == "opinion" && linked_reviews.contains(&row.read_id) {
                continue;
            }
            match row.current(&tx, self, &namespace) {
                Ok(Some(event)) => {
                    public.insert(row.seq, event);
                }
                Ok(None) => {}
                Err(error) if unavailable(&error) => {}
                Err(error) => return Err(error),
            }
        }
        let visible: Vec<_> = public.keys().copied().collect();
        if visible.is_empty() && *latest > retained_after {
            return Ok(Reply::unavailable());
        }
        if prior < retained_after {
            return Ok(Reply::Gone);
        }
        // An empty delta must never keep a formerly visible event on screen.
        if after.is_some_and(|c| {
            !c.visible
                .iter()
                .copied()
                .filter(|seq| *seq > retained_after)
                .eq(visible.iter().copied().take_while(|seq| *seq <= prior))
        }) {
            return Ok(Reply::unavailable());
        }
        let redacted = timeline
            .iter()
            .map(|entry| entry.0)
            .filter(|seq| *seq > prior && !public.contains_key(seq))
            .collect();
        let agents = self.roster.has_agent_view().then(|| {
            let mut list = AgentEvidenceList::new("cache", self.channel.source_device);
            for event in public.values() {
                list.observe(event.assignment, &event.agent_id, &event.role, event.seq);
            }
            list.into_rows()
        });
        let events = public
            .into_iter()
            .filter(|(seq, _)| *seq > prior)
            .map(|(_, event)| event)
            .collect();
        let page = Page {
            device_id: self.channel.source_device.into(),
            seq: *latest,
            measured_at: (*last_utc).into(),
            retained_after,
            events,
            agents,
            redacted,
            cursor: Cursor {
                position: DocumentReadbackCursor {
                    registration_id: self.channel.registration_id.into(),
                    reader_device: self.channel.reader_device.into(),
                    device_id: self.channel.source_device.into(),
                    seq: *latest,
                    measured_at: (*last_utc).into(),
                },
                binding: self.binding,
                consent_from: self.consent_from,
                namespace,
                visible,
            },
        };
        Ok(if after.is_some() {
            Reply::Delta(page)
        } else {
            Reply::Full(page)
        })
    }
}

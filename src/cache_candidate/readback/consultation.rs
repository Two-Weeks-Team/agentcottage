//! Stages share the C5 cache cursor. Publish the three positions together
//! only when the real exchange and both authors remain verifiable.
use super::{Event, Query, Reference, Row, Sample, next_seq};
use crate::{
    CacheCandidateOpinion, CacheCandidateReadContext, Error, Window, cache_candidate::unavailable,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cache_consultation_events (
            device TEXT NOT NULL,
            physical_id TEXT NOT NULL,
            registration TEXT NOT NULL,
            seq INTEGER NOT NULL CHECK(seq>0),
            consultation_id INTEGER NOT NULL REFERENCES cache_candidate_consultations(id),
            kind TEXT NOT NULL CHECK(kind IN ('request','read','reply')),
            measured_at TEXT NOT NULL,
            retain_until INTEGER NOT NULL,
            occurred_at INTEGER NOT NULL,
            PRIMARY KEY(device,physical_id,registration,seq),
            UNIQUE(consultation_id,kind)
        );
        CREATE TABLE IF NOT EXISTS cache_consultation_review_links (
            consultation_id INTEGER PRIMARY KEY REFERENCES cache_candidate_consultations(id),
            review_read_id INTEGER NOT NULL UNIQUE REFERENCES cache_candidate_opinions(read_id)
        );",
    )
}

pub(crate) enum Kind {
    Request,
    Read,
    Reply,
}

pub(crate) fn stamp(
    tx: &Transaction<'_>,
    c: &CacheCandidateReadContext<'_>,
    id: i64,
    kind: Kind,
    sample: Option<&Sample>,
) -> Result<(), Error> {
    let Some(sample) = sample else { return Ok(()) };
    let kind = match kind {
        Kind::Request => "request",
        Kind::Read => "read",
        Kind::Reply => "reply",
    };
    let seq = next_seq(tx, c, sample)?;
    tx.execute(
        "INSERT INTO cache_consultation_events
         (device,physical_id,registration,seq,consultation_id,kind,measured_at,retain_until,occurred_at)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
        params![c.device,c.physical_id,c.plan.registration,seq,id,kind,sample.measured_at,sample.retain_until,c.now],
    )?;
    Ok(())
}

pub(crate) fn linked_review(db: &Connection, id: i64) -> rusqlite::Result<Option<i64>> {
    db.query_row(
        "SELECT review_read_id FROM cache_consultation_review_links WHERE consultation_id=?1",
        [id],
        |r| r.get(0),
    )
    .optional()
}

pub(crate) fn link_review(
    tx: &Transaction<'_>,
    id: i64,
    review_read_id: i64,
    payload: &str,
    now: i64,
) -> Result<bool, Error> {
    Ok(tx.execute(
        "INSERT INTO cache_consultation_review_links(consultation_id,review_read_id)
         SELECT ?1,read_id FROM cache_candidate_opinions
         WHERE read_id=?2 AND value=?3 AND submitted_at<=?4 ON CONFLICT DO NOTHING",
        params![id, review_read_id, payload, now],
    )? == 1)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Allowed {
    id: i64,
    generation: i64,
    window: Window,
}

pub(super) struct Stage {
    pub(super) consultation_id: i64,
    pub(super) seq: u64,
    pub(super) kind: String,
    pub(super) measured_at: String,
    pub(super) retain_until: i64,
    tick: i64,
}

pub(super) fn load_stages(
    db: &Connection,
    q: &Query<'_>,
    namespace: &str,
) -> rusqlite::Result<Vec<Stage>> {
    db.prepare(
        "SELECT consultation_id, seq, kind, measured_at, retain_until, occurred_at
         FROM cache_consultation_events WHERE device=?1 AND physical_id=?2 AND registration=?3 ORDER BY seq",
    )?.query_map(params![q.channel.source_device,q.physical_id,namespace], |r| {
        let seq = r.get::<_, i64>(1)?;
        Ok(Stage {
            consultation_id: r.get(0)?,
            seq: u64::try_from(seq).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(1,seq))?,
            kind: r.get(2)?, measured_at: r.get(3)?, retain_until: r.get(4)?, tick: r.get(5)?,
        })
    })?.collect()
}

struct Exchange {
    research: i64,
    reviewer: i64,
    generation: i64,
    permission_from: i64,
    asked: i64,
    heard: i64,
    answered: i64,
    reply: String,
}

fn completed(db: &Connection, id: i64) -> rusqlite::Result<Option<Exchange>> {
    db.query_row(
        "SELECT research_read_id,review_read_id,permission_generation,permission_from,
                requested_at,seen_at,replied_at,reply
         FROM cache_candidate_consultations WHERE id=?1
           AND seen_at IS NOT NULL AND length(citation)=16 AND replied_at IS NOT NULL",
        [id],
        |r| {
            Ok(Exchange {
                research: r.get(0)?,
                reviewer: r.get(1)?,
                generation: r.get(2)?,
                permission_from: r.get(3)?,
                asked: r.get(4)?,
                heard: r.get(5)?,
                answered: r.get(6)?,
                reply: r.get(7)?,
            })
        },
    )
    .optional()
}

pub(super) fn project(
    db: &Connection,
    q: &Query<'_>,
    namespace: &str,
    retained_after: u64,
    rows: &[Row],
    stages: &[Stage],
    public: &mut BTreeMap<u64, Event>,
) -> Result<BTreeSet<i64>, Error> {
    let mut grouped: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for stage in stages {
        grouped
            .entry(stage.consultation_id)
            .or_default()
            .push(stage);
    }
    let readers: BTreeMap<_, _> = rows
        .iter()
        .filter(|r| r.kind == "read")
        .map(|r| (r.read_id, r))
        .collect();
    let mut linked = BTreeSet::new();
    for (id, stages) in grouped {
        let [asked, heard, answered] = stages.as_slice() else {
            continue;
        };
        if asked.seq <= retained_after
            || [
                asked.kind.as_str(),
                heard.kind.as_str(),
                answered.kind.as_str(),
            ] != ["request", "read", "reply"]
        {
            continue;
        }
        let mut grants = q.scope.consultations.iter().filter(|grant| grant.id == id);
        let Some(grant) = grants.next() else { continue };
        if grants.next().is_some()
            || grant.window.until > q.scope.window.until
            || grant.window.until > q.scope.registration_window.until
            || q.now >= grant.window.until
        {
            continue;
        }
        let Some(x) = completed(db, id)? else {
            continue;
        };
        if x.generation != grant.generation
            || x.permission_from != grant.window.from
            || x.permission_from < q.scope.window.from
            || x.asked < q.consent_from
            || x.asked < x.permission_from
            || [asked.tick, heard.tick, answered.tick] != [x.asked, x.heard, x.answered]
            || x.answered > q.now
        {
            continue;
        }
        let Some(&a) = readers.get(&x.research) else {
            continue;
        };
        let Some(&b) = readers.get(&x.reviewer) else {
            continue;
        };
        if a.role != "researcher"
            || b.role != "reviewer"
            || a.author == b.author
            || a.plan != b.plan
            || a.evidence_id != b.evidence_id
            || b.read_at > x.asked
        {
            continue;
        }
        let Some((forecast_at, forecast)) = &a.opinion else {
            continue;
        };
        if *forecast_at < a.read_at
            || *forecast_at > x.asked
            || !matches!(
                serde_json::from_str(forecast),
                Ok(CacheCandidateOpinion::Forecast { .. })
            )
            || !matches!(
                serde_json::from_str(&x.reply),
                Ok(CacheCandidateOpinion::Review { .. })
            )
        {
            continue;
        }

        let (from, to) = match (a.current(db, q, namespace), b.current(db, q, namespace)) {
            (Ok(Some(a)), Ok(Some(b))) => (a, b),
            (Err(e), _) | (_, Err(e)) if !unavailable(&e) => return Err(e),
            _ => continue,
        };
        if let Some(opinion_id) = linked_review(db, id)? {
            if opinion_id != b.read_id
                || !b
                    .opinion
                    .as_ref()
                    .is_some_and(|(at, value)| *at <= x.answered && value == &x.reply)
            {
                return Err(Error::InvalidTransition);
            }
            linked.insert(opinion_id);
        }

        let reference = |seq| Reference {
            stream: "cache",
            device_id: q.channel.source_device.into(),
            seq,
        };
        for (stage, actor, peer, kind, previous) in [
            (asked, &from, &to, "cache_review_requested", None),
            (
                heard,
                &to,
                &from,
                "cache_review_opinion_read",
                Some(reference(asked.seq)),
            ),
            (
                answered,
                &to,
                &from,
                "cache_review_replied",
                Some(reference(heard.seq)),
            ),
        ] {
            public.insert(
                stage.seq,
                Event {
                    kind,
                    seq: stage.seq,
                    measured_at: stage.measured_at.clone(),
                    agent_id: actor.agent_id.clone(),
                    assignment: actor.assignment,
                    role: actor.role.clone(),
                    case_id: actor.case_id.clone(),
                    source_revision: actor.source_revision,
                    review: None,
                    peer_id: Some(peer.agent_id.clone()),
                    previous,
                    reference: reference(stage.seq),
                },
            );
        }
    }
    Ok(linked)
}

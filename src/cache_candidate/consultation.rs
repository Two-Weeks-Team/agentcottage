//! A consultation is a directed exchange between two current C5 readers.
//! The reviewer gets a receipt for this particular disclosure and must cite it
//! in an explicit reply. Independent opinions never occupy a consultation slot.
use super::{
    CacheCandidateOpinion, CacheCandidateOpinionReceipt, CacheCandidateReadContext,
    authorized_binding, history, opinion,
    readback::{Sample, consultation as journal},
    receipt,
};
use crate::{Error, FixtureCaller, Ledger, Window};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

pub(super) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cache_candidate_consultations (
            id INTEGER PRIMARY KEY,
            research_read_id INTEGER NOT NULL REFERENCES cache_candidate_opinions(read_id),
            review_read_id INTEGER NOT NULL REFERENCES cache_candidate_reads(id),
            permission_generation INTEGER NOT NULL CHECK(permission_generation>0),
            permission_from INTEGER NOT NULL CHECK(permission_from>=0),
            requested_at INTEGER NOT NULL CHECK(requested_at>=permission_from),
            seen_at INTEGER CHECK(seen_at>=requested_at),
            citation BLOB CHECK(length(citation)=16),
            replied_at INTEGER CHECK(replied_at IS NULL OR (seen_at IS NOT NULL AND replied_at>=seen_at)),
            reply TEXT,
            UNIQUE(research_read_id,review_read_id,permission_generation,permission_from),
            CHECK(research_read_id<>review_read_id),
            CHECK((seen_at IS NULL)=(citation IS NULL)),
            CHECK((replied_at IS NULL)=(reply IS NULL))
        );",
    )
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Step {
    Request,
    Read {
        consultation_id: i64,
    },
    Reply {
        consultation_id: i64,
        citation: [u8; 16],
        value: CacheCandidateOpinion,
        independent_review_id: Option<i64>,
    },
}

impl Step {
    pub(crate) fn is_researcher_step(&self) -> bool {
        matches!(self, Self::Request)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Permission {
    pub(crate) generation: i64,
    pub(crate) window: Window,
}

impl Permission {
    fn live(&self, now: i64) -> bool {
        self.generation > 0
            && 0 <= self.window.from
            && self.window.from <= now
            && now < self.window.until
    }
}

pub(crate) struct Exchange<'a> {
    pub(crate) research: CacheCandidateReadContext<'a>,
    pub(crate) review: CacheCandidateReadContext<'a>,
    pub(crate) research_read_id: i64,
    pub(crate) review_read_id: i64,
    pub(crate) publication: Option<i64>,
    // The paired parent attests the current permission to share this opinion
    // with this recipient in addition to the ordinary C5 source permission.
    pub(crate) permission: &'a Permission,
    pub(crate) planning: bool,
}

#[derive(Serialize)]
pub(crate) struct Receipt {
    id: i64,
    research_read_id: i64,
    review_read_id: i64,
    requested_at: i64,
}

struct Record {
    request: Receipt,
    seen_at: Option<i64>,
    citation: Option<[u8; 16]>,
    replied_at: Option<i64>,
    reply: Option<String>,
}

#[derive(Serialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub(crate) enum Response {
    Requested {
        receipt: Receipt,
    },
    Read {
        receipt: Receipt,
        seen_at: i64,
        citation: [u8; 16],
        opinion: CacheCandidateOpinion,
    },
    Replied {
        receipt: Receipt,
        seen_at: i64,
        replied_at: i64,
        value: CacheCandidateOpinion,
    },
}

impl Ledger {
    pub(crate) fn cache_candidate_consult(
        &mut self,
        actor: &FixtureCaller,
        exchange: &Exchange<'_>,
        step: &Step,
        sample: Option<&Sample>,
    ) -> Result<Option<Response>, Error> {
        let a = &exchange.research;
        let b = &exchange.review;
        let expected = if step.is_researcher_step() {
            a.actor
        } else {
            b.actor
        };
        if !exchange.permission.live(a.now)
            || actor.0 != expected.0
            || a.actor.0 == b.actor.0
            || a.session == b.session
            || a.now != b.now
            || a.plan != b.plan
            || a.project != b.project
            || a.source != b.source
            || a.device != b.device
            || a.physical_id != b.physical_id
        {
            return Ok(None);
        }

        let now = a.now;
        let tx = self.write_transaction()?;
        let Some(forecast) = participants(&tx, exchange)? else {
            return Ok(None);
        };
        let open = exchange.planning && !history::is_sealed(&tx, a.plan)?;
        let previous = load(&tx, exchange)?;
        if previous.as_ref().is_some_and(|entry| {
            entry.request.requested_at < forecast.submitted_at || entry.request.requested_at > now
        }) {
            return Ok(None);
        }

        let response = match step {
            Step::Request => {
                let request = match previous {
                    Some(entry) => entry.request,
                    None if open => {
                        tx.execute(
                            "INSERT INTO cache_candidate_consultations
                             (research_read_id,review_read_id,permission_generation,permission_from,requested_at)
                             VALUES(?1,?2,?3,?4,?5)",
                            params![exchange.research_read_id, exchange.review_read_id,
                                    exchange.permission.generation, exchange.permission.window.from, now],
                        )?;
                        let id = tx.last_insert_rowid();
                        journal::stamp(&tx, a, id, journal::Kind::Request, sample)?;
                        Receipt {
                            id,
                            research_read_id: exchange.research_read_id,
                            review_read_id: exchange.review_read_id,
                            requested_at: now,
                        }
                    }
                    None => return Ok(None),
                };
                Response::Requested { receipt: request }
            }
            Step::Read { consultation_id } => {
                let Some(entry) = previous.filter(|r| open && r.request.id == *consultation_id)
                else {
                    return Ok(None);
                };
                let (seen_at, citation) = match (entry.seen_at, entry.citation) {
                    (Some(at), Some(token)) if at <= now => (at, token),
                    (None, None) => {
                        let mut citation = [0; 16];
                        getrandom::fill(&mut citation).map_err(|_| Error::InvalidTransition)?;
                        tx.execute(
                            "UPDATE cache_candidate_consultations SET seen_at=?2,citation=?3 WHERE id=?1",
                            params![consultation_id, now, citation.as_slice()],
                        )?;
                        journal::stamp(&tx, b, *consultation_id, journal::Kind::Read, sample)?;
                        (now, citation)
                    }
                    _ => return Ok(None),
                };
                Response::Read {
                    receipt: entry.request,
                    seen_at,
                    citation,
                    opinion: forecast.value,
                }
            }
            Step::Reply {
                consultation_id,
                citation,
                value,
                independent_review_id,
            } => {
                let Some(entry) = previous.filter(|r| {
                    r.request.id == *consultation_id && r.citation.as_ref() == Some(citation)
                }) else {
                    return Ok(None);
                };
                let Some(seen_at) = entry.seen_at.filter(|at| *at <= now) else {
                    return Ok(None);
                };
                if !matches!(value, CacheCandidateOpinion::Review { .. }) {
                    return Ok(None);
                }
                let payload = serde_json::to_string(value).map_err(|_| Error::InvalidTransition)?;
                let at = match (entry.replied_at, entry.reply.as_deref()) {
                    (Some(at), Some(old)) if old == payload && at <= now => {
                        if journal::linked_review(&tx, *consultation_id)? != *independent_review_id
                        {
                            return Ok(None);
                        }
                        at
                    }
                    (None, None) if open => {
                        if let Some(review_id) = independent_review_id
                            && (*review_id != exchange.review_read_id
                                || !journal::link_review(
                                    &tx,
                                    *consultation_id,
                                    *review_id,
                                    &payload,
                                    now,
                                )?)
                        {
                            return Ok(None);
                        }
                        tx.execute(
                            "UPDATE cache_candidate_consultations SET replied_at=?2,reply=?3 WHERE id=?1",
                            params![consultation_id, now, payload],
                        )?;
                        journal::stamp(&tx, b, *consultation_id, journal::Kind::Reply, sample)?;
                        now
                    }
                    _ => return Ok(None),
                };
                Response::Replied {
                    receipt: entry.request,
                    seen_at,
                    replied_at: at,
                    value: *value,
                }
            }
        };
        tx.commit()?;
        Ok(Some(response))
    }
}

fn participants(
    db: &Connection,
    x: &Exchange<'_>,
) -> Result<Option<CacheCandidateOpinionReceipt>, Error> {
    let Some(a) = authorized_binding(db, &x.research)? else {
        return Ok(None);
    };
    let Some(b) = authorized_binding(db, &x.review)? else {
        return Ok(None);
    };
    if a.role != "researcher"
        || b.role != "reviewer"
        || !a.matches_publication(x.publication)
        || a.evidence != b.evidence
        || x.research_read_id == x.review_read_id
    {
        return Ok(None);
    }
    let Some(from) = receipt(db, &x.research, &a, Some(x.research_read_id))? else {
        return Ok(None);
    };
    if receipt(db, &x.review, &b, Some(x.review_read_id))?.is_none() {
        return Ok(None);
    }
    opinion::load_for_read(db, from, x.research.now)
}

fn load(db: &Connection, exchange: &Exchange<'_>) -> rusqlite::Result<Option<Record>> {
    let from = exchange.research_read_id;
    let to = exchange.review_read_id;
    db.query_row(
        "SELECT id,requested_at,seen_at,citation,replied_at,reply
         FROM cache_candidate_consultations WHERE research_read_id=?1 AND review_read_id=?2
           AND permission_generation=?3 AND permission_from=?4",
        params![
            from,
            to,
            exchange.permission.generation,
            exchange.permission.window.from
        ],
        |row| {
            Ok(Record {
                request: Receipt {
                    id: row.get(0)?,
                    research_read_id: from,
                    review_read_id: to,
                    requested_at: row.get(1)?,
                },
                seen_at: row.get(2)?,
                citation: row.get(3)?,
                replied_at: row.get(4)?,
                reply: row.get(5)?,
            })
        },
    )
    .optional()
}

#[cfg(test)]
mod same_source_tests;

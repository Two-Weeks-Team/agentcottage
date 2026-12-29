//! The device records a contribution only upon a separate authenticated
//! submission. The candidate body, user memory and chat are never copied here.
use super::{
    CacheCandidateReadContext, CacheCandidateReadReceipt, current_binding, readback, receipt,
};
use crate::{Error, Ledger};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub enum CacheCandidateOpinion {
    Forecast {
        #[serde(rename = "forecastBytes")]
        forecast_bytes: i64,
    },
    Review {
        vote: CacheReviewVote,
        reason: CacheReviewReason,
        #[serde(skip_serializing_if = "Option::is_none")]
        prediction: Option<CacheReviewPrediction>,
    },
}

impl CacheCandidateOpinion {
    pub(super) fn valid_for(self, role: &str) -> bool {
        match self {
            Self::Forecast { forecast_bytes } => role == "researcher" && forecast_bytes >= 0,
            Self::Review { .. } => role == "reviewer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheReviewVote {
    Agree,
    Disagree,
}

/// The contributor explicitly chooses a candidate-specific reason. This
/// narrow path does not accept free text or import private user context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CacheReviewReason {
    #[serde(rename = "Reproducible cache output")]
    ReproducibleOutput,
    #[serde(rename = "Candidate is still in use")]
    StillInUse,
    #[serde(rename = "Candidate evidence is incomplete")]
    InsufficientEvidence,
    #[serde(rename = "Candidate differs from the evidence")]
    CandidateMismatch,
    #[serde(rename = "Candidate contains required data")]
    RequiredData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CacheReviewPrediction {
    Moved,
    Restored,
    Mismatch,
    Missing,
    OccupiedUnknownOrigin,
    Partial,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CacheCandidateOpinionReceipt {
    pub read: CacheCandidateReadReceipt,
    pub submitted_at: i64,
    pub value: CacheCandidateOpinion,
}

pub(super) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS cache_candidate_opinions (
             read_id INTEGER PRIMARY KEY REFERENCES cache_candidate_reads(id),
             submitted_at INTEGER NOT NULL CHECK(submitted_at>=0),
             value TEXT NOT NULL
         );",
    )
}

impl Ledger {
    /// Called by the trusted local host with the current planning/author
    /// context and the submitting session's original read ID. The same read
    /// and same payload can be retried. A conflicting submission never edits
    /// a recorded contribution.
    pub fn record_cache_candidate_opinion(
        &mut self,
        context: Option<&CacheCandidateReadContext<'_>>,
        read_id: i64,
        value: CacheCandidateOpinion,
    ) -> Result<Option<CacheCandidateOpinionReceipt>, Error> {
        self.record_cache_candidate_opinion_for_publication(context, read_id, value, None)
    }

    pub fn record_cache_candidate_opinion_for_publication(
        &mut self,
        context: Option<&CacheCandidateReadContext<'_>>,
        read_id: i64,
        value: CacheCandidateOpinion,
        publication: Option<i64>,
    ) -> Result<Option<CacheCandidateOpinionReceipt>, Error> {
        self.record_cache_candidate_opinion_with_sample(context, read_id, value, publication, None)
    }

    pub(crate) fn record_cache_candidate_opinion_with_sample(
        &mut self,
        context: Option<&CacheCandidateReadContext<'_>>,
        read_id: i64,
        value: CacheCandidateOpinion,
        publication: Option<i64>,
        sample: Option<&readback::Sample>,
    ) -> Result<Option<CacheCandidateOpinionReceipt>, Error> {
        let Some(c) = context else { return Ok(None) };
        let tx = self.write_transaction()?;
        let Some(binding) =
            current_binding(&tx, c)?.filter(|binding| binding.matches_publication(publication))
        else {
            return Ok(None);
        };
        let Some(read) = receipt(&tx, c, &binding, Some(read_id))? else {
            return Ok(None);
        };
        if !value.valid_for(&read.role) {
            return Ok(None);
        }
        let payload = serde_json::to_string(&value).map_err(|_| Error::InvalidTransition)?;
        let previous = plan_opinions(&tx, c)?;
        if previous
            .iter()
            .any(|entry| entry.plan != binding.plan || entry.evidence_id != read.evidence_id)
        {
            return Ok(None);
        }
        if let Some(prior) = previous.iter().find(|entry| entry.role == read.role) {
            return Ok(
                (prior.read_id == read.id && prior.value == payload && prior.at <= c.now)
                    .then_some(CacheCandidateOpinionReceipt {
                        read,
                        submitted_at: prior.at,
                        value,
                    }),
            );
        }
        match (read.role.as_str(), previous.as_slice()) {
            ("researcher", []) => {}
            ("reviewer", [first])
                if first.role == "researcher"
                    && first.author != read.author
                    && first.session_digest != read.session_digest
                    && first.at <= c.now => {}
            _ => return Ok(None),
        }
        tx.execute(
            "INSERT INTO cache_candidate_opinions(read_id,submitted_at,value) VALUES(?1,?2,?3)",
            params![read.id, c.now, payload],
        )?;
        if let Some(sample) = sample {
            readback::record_on(&tx, c, read_id, readback::Kind::Opinion, sample)?;
        }
        tx.commit()?;
        Ok(Some(CacheCandidateOpinionReceipt {
            read,
            submitted_at: c.now,
            value,
        }))
    }

    /// Revalidate the original author's current session and source authority.
    /// A read without a stored submission yields no opinion.
    pub fn cache_candidate_opinion_proof(
        &self,
        context: Option<&CacheCandidateReadContext<'_>>,
        read_id: i64,
    ) -> Result<Option<CacheCandidateOpinionReceipt>, Error> {
        let Some(c) = context else { return Ok(None) };
        let tx = self.connection.unchecked_transaction()?;
        let Some(binding) = current_binding(&tx, c)? else {
            return Ok(None);
        };
        let Some(read) = receipt(&tx, c, &binding, Some(read_id))? else {
            return Ok(None);
        };
        load_for_read(&tx, read, c.now)
    }
}

pub(super) fn load_for_read(
    db: &Connection,
    read: CacheCandidateReadReceipt,
    now: i64,
) -> Result<Option<CacheCandidateOpinionReceipt>, Error> {
    let row = db
        .query_row(
            "SELECT submitted_at,value FROM cache_candidate_opinions
         WHERE read_id=?1 AND submitted_at BETWEEN ?2 AND ?3",
            params![read.id, read.read_at, now],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((submitted_at, value)) = row else {
        return Ok(None);
    };
    let value: CacheCandidateOpinion =
        serde_json::from_str(&value).map_err(|_| Error::InvalidTransition)?;
    Ok(value
        .valid_for(&read.role)
        .then_some(CacheCandidateOpinionReceipt {
            read,
            submitted_at,
            value,
        }))
}

struct PriorOpinion {
    read_id: i64,
    evidence_id: i64,
    plan: String,
    author: String,
    role: String,
    session_digest: [u8; 32],
    at: i64,
    value: String,
}

// Match both the event and the stable task revision on the device, as the
// planning ledger does. A copied event or changed plan cannot take an old slot.
fn plan_opinions(
    db: &Connection,
    c: &CacheCandidateReadContext<'_>,
) -> rusqlite::Result<Vec<PriorOpinion>> {
    let mut query = db.prepare(
        "SELECT r.id,r.evidence_id,r.plan,r.author,r.role,r.session_digest,o.submitted_at,o.value
         FROM cache_candidate_opinions o JOIN cache_candidate_reads r ON r.id=o.read_id
         WHERE json_extract(r.plan,'$.event')=?1 OR
            (json_extract(r.plan,'$.mac'), json_extract(r.plan,'$.registration'),
             json_extract(r.plan,'$.task'), json_extract(r.plan,'$.revision')) =
            (?2,?3,?4,?5)",
    )?;
    // The exact plan is already present in the parent read receipt. Only
    // stored contributions, not merely eligible reads, can occupy a slot.
    query
        .query_map(
            params![
                c.plan.event,
                c.plan.mac,
                c.plan.registration,
                c.plan.task,
                c.plan.revision
            ],
            |row| {
                Ok(PriorOpinion {
                    read_id: row.get(0)?,
                    evidence_id: row.get(1)?,
                    plan: row.get(2)?,
                    author: row.get(3)?,
                    role: row.get(4)?,
                    session_digest: row.get(5)?,
                    at: row.get(6)?,
                    value: row.get(7)?,
                })
            },
        )?
        .collect()
}

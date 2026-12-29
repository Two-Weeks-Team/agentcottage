//! Source owners share references, never copies of notes, with a case.
//! Project and room identity come from the trusted local adapter.
use crate::{Decision, HoldReason, ResolvedSource, SourceVersion};
use crate::{
    Error, FixtureCaller, Ledger, SourceObservation, WikiOperation, WikiScope, decision, sha256,
    wiki,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectScope {
    pub project_id: String,
    pub room_id: String,
    pub wiki: WikiScope,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MemoryKind {
    Shared,
    Personal,
    Proposal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceRef {
    pub project_id: String,
    pub room_id: String,
    pub case_id: String,
    pub source_owner: String,
    pub source_id: String,
    pub revision: i64,
    pub digest: [u8; 32],
    pub purpose: String,
    pub expires_at: i64,
}

pub(crate) fn install(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS project_cases (
            case_id TEXT PRIMARY KEY NOT NULL REFERENCES decision_cases(id),
            project_id TEXT NOT NULL CHECK (length(trim(project_id)) > 0),
            room_id TEXT NOT NULL CHECK (length(trim(room_id)) > 0)
        );
        CREATE TABLE IF NOT EXISTS project_evidence (
            id INTEGER PRIMARY KEY,
            case_id TEXT NOT NULL REFERENCES project_cases(case_id),
            revision INTEGER NOT NULL CHECK (revision > 0),
            digest BLOB NOT NULL CHECK (length(digest) = 32),
            observed_at INTEGER NOT NULL,
            shared_at INTEGER NOT NULL,
            expires_at INTEGER NOT NULL,
            UNIQUE(case_id, revision, digest, shared_at)
        );
        CREATE TABLE IF NOT EXISTS project_reads (
            evidence_id INTEGER NOT NULL REFERENCES project_evidence(id),
            grant_id TEXT NOT NULL REFERENCES wiki_grants(id),
            PRIMARY KEY (evidence_id, grant_id)
        );
        CREATE TABLE IF NOT EXISTS project_removals (
            case_id TEXT PRIMARY KEY NOT NULL REFERENCES project_cases(case_id),
            removed_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS project_cutoffs (
            case_id TEXT PRIMARY KEY NOT NULL REFERENCES project_cases(case_id),
            through_id INTEGER NOT NULL REFERENCES project_evidence(id)
        );
        CREATE VIEW IF NOT EXISTS project_current AS
            SELECT e.*, EXISTS(SELECT 1 FROM project_evidence x
                WHERE x.case_id=e.case_id AND x.revision=e.revision AND x.digest<>e.digest) AS conflict
            FROM project_evidence e
            WHERE e.id=(SELECT MAX(x.id) FROM project_evidence x WHERE x.case_id=e.case_id)
              AND NOT EXISTS (SELECT 1 FROM project_removals r WHERE r.case_id=e.case_id);",
    )
}

impl Ledger {
    /// The case owner chooses the room once. An existing approval cannot
    /// be imported into a different authorization context.
    pub fn bind_project_case(
        &mut self,
        owner: &FixtureCaller,
        scope: &ProjectScope,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        Self::bind_case_on(&tx, owner, scope, now)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn bind_case_on(
        tx: &Transaction<'_>,
        owner: &FixtureCaller,
        scope: &ProjectScope,
        now: i64,
    ) -> Result<(), Error> {
        let case = decision::active_case(tx, &scope.wiki.case_id, now)?;
        decision::require_owner(&case, owner)?;
        if case.scope != scope.wiki
            || tx.execute(
                "INSERT INTO project_cases (case_id,project_id,room_id)
             SELECT ?1,?2,?3 WHERE NOT EXISTS (SELECT 1 FROM case_approvals WHERE case_id=?1)
             ON CONFLICT(case_id) DO NOTHING",
                params![scope.wiki.case_id, scope.project_id, scope.room_id],
            )? != 1
        {
            return Err(Error::CaseDenied);
        }
        // Earlier clients select the greatest observed revision, bypassing
        // explicit correction. Fence them only upon opt-in to project cases.
        let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version < crate::PROJECT_SCHEMA_VERSION {
            crate::ensure_team_schema(tx)?;
            tx.pragma_update(None, "user_version", crate::PROJECT_SCHEMA_VERSION)?;
            crate::install_write_fence(tx)?;
        }
        Ok(())
    }

    /// Classifications come from the source adapter. Unpublished material
    /// stays there, including its digest.
    pub fn share_project_source(
        &mut self,
        source: &FixtureCaller,
        scope: &ProjectScope,
        kind: MemoryKind,
        observation: &SourceObservation,
        now: i64,
    ) -> Result<(), Error> {
        if kind != MemoryKind::Shared {
            return Err(Error::WikiDenied);
        }
        self.publish_reference(source, scope, observation, None, now)
    }

    /// Only the source issuer may advance the governing version. A delayed
    /// correction must still name the current revision.
    pub fn correct_project_source(
        &mut self,
        source: &FixtureCaller,
        scope: &ProjectScope,
        previous: i64,
        observation: &SourceObservation,
        now: i64,
    ) -> Result<(), Error> {
        self.publish_reference(source, scope, observation, Some(previous), now)
    }

    fn publish_reference(
        &mut self,
        source: &FixtureCaller,
        scope: &ProjectScope,
        observation: &SourceObservation,
        previous: Option<i64>,
        now: i64,
    ) -> Result<(), Error> {
        if source.0 != scope.wiki.owner || observation.document != scope.wiki.document {
            return Err(Error::WikiDenied);
        }
        let tx = self.write_transaction()?;
        Self::publish_reference_on(&tx, source, scope, observation, previous, now)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn publish_reference_on(
        tx: &Transaction<'_>,
        source: &FixtureCaller,
        scope: &ProjectScope,
        observation: &SourceObservation,
        previous: Option<i64>,
        now: i64,
    ) -> Result<i64, Error> {
        if source.0 != scope.wiki.owner || observation.document != scope.wiki.document {
            return Err(Error::WikiDenied);
        }
        let case = project_case(tx, scope, now)?;
        let expires = observation.effective.until.min(
            observation
                .observed_at
                .saturating_add(case.max_source_age)
                .saturating_add(1),
        );
        if observation.observed_at > now || now < observation.effective.from || now >= expires {
            return Err(Error::WikiDenied);
        }
        wiki::require_grant(tx, &case.owner, &case.scope, WikiOperation::Read, now)?;
        let case_id = &case.scope.case_id;
        let digest = sha256(observation.body.as_bytes());
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM project_removals WHERE case_id=?1)",
            [case_id],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::CaseDenied);
        }
        let current = tx
            .query_row(
                "SELECT revision,digest,shared_at FROM project_current WHERE case_id=?1",
                [case_id],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, [u8; 32]>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()?;
        match (current, previous) {
            (None, None) => {}
            (Some((rev, old, at)), None) if rev == observation.revision && now >= at => {
                // An expired publication breaks continuity even when the
                // source later confirms identical bytes.
                // A reference may exist without its source. Even if that
                // observation is backfilled later, the old review has ended.
                if old != digest
                    || !matches!(resolve(tx, &case, now)?, Some(Decision::Ready(_)))
                    || source_body(
                        tx,
                        &case.scope,
                        SourceVersion {
                            revision: rev,
                            digest,
                        },
                        observation.observed_at,
                        now,
                        expires,
                    )?
                    .is_none()
                {
                    invalidate(tx, case_id, now)?;
                }
            }
            (Some((rev, _, at)), Some(expected))
                if rev == expected && observation.revision > rev && now >= at =>
            {
                invalidate(tx, case_id, now)?;
            }
            _ => return Err(Error::SourceChanged),
        }
        let id: i64 = tx.query_row(
            "INSERT INTO project_evidence(case_id,revision,digest,observed_at,shared_at,expires_at)
             VALUES (?1,?2,?3,?4,?5,?6) RETURNING id",
            params![
                case.scope.case_id,
                observation.revision,
                digest,
                observation.observed_at,
                now,
                expires
            ],
            |r| r.get(0),
        )?;
        // Freeze eligible reads at publication. A later grant cannot revive
        // a reference lost through expiry or revocation.
        tx.execute(
            "INSERT INTO project_reads
            SELECT ?1,g.id FROM wiki_grants g JOIN decision_cases c ON c.id=g.case_id
            WHERE c.id=?2 AND (g.principal,g.owner,g.document,g.purpose) =
              (c.owner,c.source_owner,c.source_document,c.purpose)
              AND g.operation='read' AND g.revoked=0 AND g.valid_from<=?3 AND ?3<g.valid_until",
            params![id, case.scope.case_id, now],
        )?;
        Ok(id)
    }

    pub fn project_memory(
        &self,
        viewer: &FixtureCaller,
        project: &str,
        room: &str,
        purpose: &str,
        now: i64,
    ) -> Result<Vec<EvidenceRef>, Error> {
        let mut stmt = self.connection.prepare(
            "SELECT c.id,c.source_owner,c.source_document,e.revision,e.digest,
                    MAX(MIN(e.expires_at,c.valid_until,g.valid_until))
             FROM project_cases p JOIN decision_cases c ON c.id=p.case_id
             JOIN project_current e ON e.case_id=c.id AND NOT e.conflict
             JOIN project_reads b ON b.evidence_id=e.id JOIN wiki_grants g ON g.id=b.grant_id
             WHERE p.project_id=?1 AND p.room_id=?2 AND c.purpose=?3 AND c.owner=?4
               AND c.valid_from<=?5 AND ?5<c.valid_until AND e.shared_at<=?5 AND ?5<e.expires_at
               AND g.revoked=0 AND g.valid_from<=?5 AND ?5<g.valid_until
             GROUP BY c.id,e.revision,e.digest ORDER BY c.id,e.revision,e.digest",
        )?;
        let refs = stmt.query_map(params![project, room, purpose, viewer.0, now], |r| {
            Ok(EvidenceRef {
                project_id: project.into(),
                room_id: room.into(),
                purpose: purpose.into(),
                case_id: r.get(0)?,
                source_owner: r.get(1)?,
                source_id: r.get(2)?,
                revision: r.get(3)?,
                digest: r.get(4)?,
                expires_at: r.get(5)?,
            })
        })?;
        Ok(refs.collect::<rusqlite::Result<_>>()?)
    }
}

pub(crate) fn project_case(
    db: &Connection,
    scope: &ProjectScope,
    now: i64,
) -> Result<decision::ActiveCase, Error> {
    let case = decision::active_case(db, &scope.wiki.case_id, now)?;
    let bound = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM project_cases WHERE case_id=?1 AND project_id=?2 AND room_id=?3)",
        params![scope.wiki.case_id,scope.project_id,scope.room_id], |r| r.get::<_,bool>(0))?;
    if case.scope != scope.wiki || !bound {
        return Err(Error::CaseDenied);
    }
    Ok(case)
}

// Preserve consumed starts and their claims. Release every unconsumed
// reservation in the same transaction as the correction or removal.
fn invalidate(tx: &Transaction<'_>, case_id: &str, now: i64) -> Result<(), Error> {
    // In the same transaction as approval and reservation invalidation,
    // fence operations bound to any publication up to the outgoing one.
    tx.execute(
        "INSERT INTO project_cutoffs(case_id,through_id)
         SELECT case_id,MAX(id) FROM project_evidence WHERE case_id=?1 GROUP BY case_id
         ON CONFLICT(case_id) DO UPDATE SET through_id=excluded.through_id",
        [case_id],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO revoked_case_approvals(approval_id)
                SELECT id FROM case_approvals WHERE case_id=?1",
        [case_id],
    )?;
    let mut stmt = tx.prepare(
        "UPDATE execution_outbox SET cancelled_at=?2
        WHERE approval_id IN (SELECT id FROM case_approvals WHERE case_id=?1)
        AND started_at IS NULL AND cancelled_at IS NULL RETURNING id",
    )?;
    let ids = stmt
        .query_map(params![case_id, now], |r| r.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for id in ids {
        crate::execution::close_claim(tx, &id)?;
    }
    Ok(())
}

impl Ledger {
    /// Forget the case permanently. Retain audit digests and receipts.
    pub fn forget_project_memory(
        &mut self,
        caller: &FixtureCaller,
        scope: &ProjectScope,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let case = project_case(&tx, scope, now)?;
        if caller.0 != case.owner.0 && caller.0 != case.scope.owner {
            return Err(Error::CaseDenied);
        }
        let id = &case.scope.case_id;
        if tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM project_current WHERE case_id=?1 AND shared_at>?2)",
            params![id, now],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Error::InvalidTransition);
        }
        tx.execute(
            "INSERT OR IGNORE INTO project_removals VALUES(?1,?2)",
            params![id, now],
        )?;
        invalidate(&tx, id, now)?;
        tx.commit()?;
        Ok(())
    }

    /// Build the deadline summary at read time. No derived text outlives
    /// the source read. Never pass through surrounding source text.
    pub fn deadline_summary(
        &self,
        viewer: &FixtureCaller,
        scope: &ProjectScope,
        now: i64,
    ) -> Result<Option<DeadlineSummary>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let case = project_case(&tx, scope, now)?;
        decision::require_owner(&case, viewer)?;
        if !crate::attention::case_attention_ready(&tx, &case, now)? {
            return Ok(None);
        }
        let source = match decision::resolve_source(&tx, &case, now) {
            Ok(Decision::Ready(source)) => source,
            Ok(Decision::Hold(_)) | Err(Error::WikiDenied) => return Ok(None),
            Err(e) => return Err(e),
        };
        if !calendar_date(&source.body) {
            return Ok(None);
        }
        Ok(Some(DeadlineSummary {
            source: source.version,
            deadline: source.body,
        }))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadlineSummary {
    pub source: SourceVersion,
    pub deadline: String,
}

/// Gregorian date with a four-digit year and no surrounding text.
pub(crate) fn calendar_date(date: &str) -> bool {
    if date.len() != 10
        || !date.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 => b == b'-',
            _ => b.is_ascii_digit(),
        })
    {
        return false;
    }
    let year = date[..4].parse::<u32>().unwrap();
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days = match &date[5..7] {
        "02" if leap => 29,
        "02" => 28,
        "04" | "06" | "09" | "11" => 30,
        "01" | "03" | "05" | "07" | "08" | "10" | "12" => 31,
        _ => return false,
    };
    year > 0 && (1..=days).contains(&date[8..].parse::<u32>().unwrap())
}

// A case binding is permanent. A missing or withdrawn project reference
// must never fall through to the unscoped historical source selector.
pub(crate) fn resolve(
    db: &Connection,
    case: &decision::ActiveCase,
    now: i64,
) -> Result<Option<Decision>, Error> {
    let scope = &case.scope;
    if !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM project_cases WHERE case_id=?1)",
        [&scope.case_id],
        |r| r.get::<_, bool>(0),
    )? {
        return Ok(None);
    }
    let live = db
        .query_row(
            "SELECT revision,digest,observed_at,conflict,shared_at,expires_at FROM project_current e
        WHERE case_id=?1 AND shared_at<=?2 AND ?2<expires_at AND EXISTS (
          SELECT 1 FROM project_reads b JOIN wiki_grants g ON g.id=b.grant_id
          WHERE b.evidence_id=e.id AND g.revoked=0 AND g.valid_from<=?2 AND ?2<g.valid_until)",
            params![scope.case_id, now],
            |r| {
                Ok((
                    SourceVersion {
                        revision: r.get(0)?,
                        digest: r.get(1)?,
                    },
                    r.get::<_, i64>(2)?,
                    r.get::<_, bool>(3)?,
                    r.get::<_, i64>(4)?,
                    r.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()?;
    let missing = Some(Decision::Hold(HoldReason::MissingSource));
    let Some((version, at, conflict, from, until)) = live else {
        return Ok(missing);
    };
    if conflict {
        return Ok(Some(Decision::Hold(HoldReason::ConflictingSource)));
    }
    let Some(body) = source_body(db, scope, version, at, from, until)? else {
        return Ok(missing);
    };
    Ok(Some(Decision::Ready(ResolvedSource { version, body })))
}

/// Validate the old publication for a close receipt only. Corrections and
/// removal fence older publications, and later grants cannot revive one.
#[cfg(unix)]
pub(crate) fn historical_publication_available(
    db: &Connection,
    case: &decision::ActiveCase,
    evidence_id: i64,
    now: i64,
) -> Result<bool, Error> {
    let original = db
        .query_row(
            "SELECT e.revision,e.digest,e.observed_at,e.shared_at,e.expires_at
             FROM project_evidence e
             WHERE e.id=?1 AND e.case_id=?2 AND e.shared_at<=?3 AND ?3<e.expires_at
               AND NOT EXISTS (SELECT 1 FROM project_cutoffs c
                   WHERE c.case_id=e.case_id AND e.id<=c.through_id)
               AND NOT EXISTS (SELECT 1 FROM project_removals r WHERE r.case_id=e.case_id)
               AND EXISTS (
                   SELECT 1 FROM project_reads b JOIN wiki_grants g ON g.id=b.grant_id
                   WHERE b.evidence_id=e.id AND g.principal=?4 AND g.operation='read'
                     AND (g.owner,g.document,g.case_id,g.purpose)=(?5,?6,e.case_id,?7)
                     AND g.revoked=0 AND g.valid_from<=?3 AND ?3<g.valid_until
               )",
            params![
                evidence_id,
                case.scope.case_id,
                now,
                case.owner.0,
                case.scope.owner,
                case.scope.document,
                case.scope.purpose,
            ],
            |r| {
                Ok((
                    SourceVersion {
                        revision: r.get(0)?,
                        digest: r.get(1)?,
                    },
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)?,
                    r.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((version, at, from, until)) = original else {
        return Ok(false);
    };
    Ok(source_body(db, &case.scope, version, at, from, until)?.is_some())
}

// The source must cover the lifetime asserted by this publication.
// Disjoint observations of identical bytes cannot fill an earlier gap.
fn source_body(
    db: &Connection,
    scope: &WikiScope,
    version: SourceVersion,
    at: i64,
    from: i64,
    until: i64,
) -> Result<Option<String>, Error> {
    let mut stmt = db.prepare(
        "SELECT body FROM source_observations
         WHERE owner=?1 AND document=?2 AND revision=?3 AND observed_at=?4
           AND effective_from<=?5 AND effective_until>=?6",
    )?;
    let bodies = stmt.query_map(
        params![
            scope.owner,
            scope.document,
            version.revision,
            at,
            from,
            until
        ],
        |r| r.get::<_, String>(0),
    )?;
    for body in bodies {
        let body = body?;
        if sha256(body.as_bytes()) == version.digest {
            return Ok(Some(body));
        }
    }
    Ok(None)
}

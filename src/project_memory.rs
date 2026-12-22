//! Source owners share references, never copies of notes, with a case.
//! Project and room identity come from the trusted local adapter.
use crate::{
    Error, FixtureCaller, Ledger, SourceObservation, WikiOperation, WikiScope, decision, sha256,
    wiki,
};
use rusqlite::{Connection, Transaction, params};

#[derive(Debug, Clone, PartialEq, Eq)]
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
        );",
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
        let case = decision::active_case(&tx, &scope.wiki.case_id, now)?;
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
        tx.commit()?;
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
        if kind != MemoryKind::Shared
            || source.0 != scope.wiki.owner
            || observation.document != scope.wiki.document
        {
            return Err(Error::WikiDenied);
        }
        let tx = self.write_transaction()?;
        let case = project_case(&tx, scope, now)?;
        let expires = observation.effective.until.min(
            observation
                .observed_at
                .saturating_add(case.max_source_age)
                .saturating_add(1),
        );
        if observation.observed_at > now || now < observation.effective.from || now >= expires {
            return Err(Error::WikiDenied);
        }
        wiki::require_grant(&tx, &case.owner, &case.scope, WikiOperation::Read, now)?;
        let id: i64 = tx.query_row(
            "INSERT INTO project_evidence(case_id,revision,digest,observed_at,shared_at,expires_at)
             VALUES (?1,?2,?3,?4,?5,?6) RETURNING id",
            params![
                case.scope.case_id,
                observation.revision,
                sha256(observation.body.as_bytes()),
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
        tx.commit()?;
        Ok(())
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
             JOIN project_evidence e ON e.case_id=c.id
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

fn project_case(
    db: &Connection,
    scope: &ProjectScope,
    now: i64,
) -> Result<decision::ActiveCase, Error> {
    let case = decision::active_case(db, &scope.wiki.case_id, now)?;
    if case.scope!=scope.wiki || !db.query_row(
        "SELECT EXISTS(SELECT 1 FROM project_cases WHERE case_id=?1 AND project_id=?2 AND room_id=?3)",
        params![scope.wiki.case_id,scope.project_id,scope.room_id], |r| r.get::<_,bool>(0))? {
        return Err(Error::CaseDenied);
    }
    Ok(case)
}

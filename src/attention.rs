mod coverage;

use crate::{
    Decision, Error, FixtureCaller, Ledger, ResolvedSource, SourceObservation, SourceVersion,
    Window, decision, sha256,
};
use decision::ActiveCase;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionRoute {
    pub id: String,
    /// Canonical physical endpoint supplied by the trusted local authority.
    pub endpoint: String,
    pub source_owner: String,
    pub document: String,
}

#[derive(Debug, Clone)]
pub struct AttentionQuestion {
    pub id: String,
    pub case_id: String,
    pub fact: String,
    pub routes: Vec<AttentionRoute>,
    /// An empty roster disables selective inquiry. Otherwise three distinct identities are required.
    pub witnesses: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct CoverageVote {
    pub basis: [u8; 32],
    /// Route IDs the witness attests suffice for the complete authorized snapshot.
    pub selected: Vec<String>,
    pub window: Window,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionMode {
    Selective,
    Fallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    Issuance,
    Fallback,
    Retry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionContact {
    pub id: i64,
    pub question_id: String,
    pub route: AttentionRoute,
    pub kind: ContactKind,
    pub retry_of: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AttentionDispatch {
    pub mode: AttentionMode,
    /// New one-time dispatch authorizations. An empty list sends nothing.
    pub contacts: Vec<AttentionContact>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionStatus {
    Pending,
    Held,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionResult {
    pub fact: String,
    pub status: AttentionStatus,
    pub source: Option<ResolvedSource>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttentionContactCounts {
    pub issuance: i64,
    pub fallback: i64,
    pub retry: i64,
    pub suppressed: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionContactLogEntry {
    pub contact: AttentionContact,
    pub issued_at: i64,
    pub finished_at: Option<i64>,
}

impl Ledger {
    pub fn create_attention_question(
        &mut self,
        owner: &FixtureCaller,
        question: &AttentionQuestion,
        now: i64,
    ) -> Result<(), Error> {
        let mut physical = BTreeMap::new();
        if question.routes.is_empty()
            || question.routes.iter().any(|route| {
                let source = (&route.source_owner, &route.document);
                physical
                    .insert(&route.endpoint, source)
                    .is_some_and(|original| original != source)
            })
            || (!question.witnesses.is_empty()
                && (question.witnesses.len() != 3
                    || question.witnesses.iter().collect::<BTreeSet<_>>().len() != 3))
        {
            return Err(Error::InvalidAttentionQuestion);
        }

        let tx = self.write_transaction()?;
        let case = decision::active_case(&tx, &question.case_id, now)?;
        decision::require_owner(&case, owner)?;
        tx.execute(
            "INSERT INTO attention_questions (id, case_id, fact, opened_at) VALUES (?1, ?2, ?3, ?4)",
            params![question.id, question.case_id, question.fact, now],
        )?;
        for route in &question.routes {
            tx.execute(
                "INSERT INTO attention_routes (question_id, id, endpoint, source_owner, document)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    question.id,
                    route.id,
                    route.endpoint,
                    route.source_owner,
                    route.document
                ],
            )?;
        }
        for witness in &question.witnesses {
            tx.execute(
                "INSERT INTO attention_witnesses (question_id, principal) VALUES (?1, ?2)",
                params![question.id, witness],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Plans and records only new addressed contacts. The adapter uses each returned authorization once.
    pub fn advance_attention(
        &mut self,
        owner: &FixtureCaller,
        question_id: &str,
        now: i64,
    ) -> Result<AttentionDispatch, Error> {
        let tx = self.write_transaction()?;
        let (question, case) = load_case_question(&tx, question_id, now)?;
        decision::require_owner(&case, owner)?;
        let evaluation = evaluate(&tx, &question, &case, now)?;
        let mode = evaluation.mode;
        if mode == AttentionMode::Fallback {
            latch_fallback(&tx, &question)?;
        }
        for alias in &evaluation.aliases {
            suppress(&tx, question_id, alias, "alias", now)?;
        }
        let mut contacts = Vec::new();
        for route in &evaluation.routes {
            if evaluation.latest.contains_key(&route.id) {
                suppress(&tx, question_id, &route.id, "issued", now)?;
                continue;
            }
            let kind = match mode {
                AttentionMode::Selective => ContactKind::Issuance,
                AttentionMode::Fallback => ContactKind::Fallback,
            };
            contacts.push(insert_contact(
                &tx,
                question_id,
                route.clone(),
                kind,
                None,
                now,
            )?);
        }
        tx.commit()?;
        Ok(AttentionDispatch { mode, contacts })
    }

    /// Records an explicit retry of a finished or expired answer, once per predecessor.
    pub fn retry_attention_contact(
        &mut self,
        owner: &FixtureCaller,
        previous: i64,
        now: i64,
    ) -> Result<Option<AttentionContact>, Error> {
        let tx = self.write_transaction()?;
        let contact = load_contact(&tx, previous)?;
        let (question, case) = load_case_question(&tx, &contact.question_id, now)?;
        decision::require_owner(&case, owner)?;
        let route = load_route(&tx, &question.id, &contact.route_id)?;
        require_route_grants(&tx, &case, &route, now)?;
        let retried: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM attention_contacts WHERE retry_of = ?1)",
            [previous],
            |row| row.get(0),
        )?;
        if retried {
            suppress(&tx, &question.id, &route.id, "retried", now)?;
            tx.commit()?;
            return Ok(None);
        }
        if contact.finished_at.is_none_or(|finish| finish > now) || contact.fresh(&case, now) {
            return Err(Error::AttentionContactUnavailable);
        }
        latch_fallback(&tx, &question)?;
        let retry = insert_contact(
            &tx,
            &question.id,
            route,
            ContactKind::Retry,
            Some(previous),
            now,
        )?;
        tx.commit()?;
        Ok(Some(retry))
    }

    /// Accepts the reply from the route's authenticated source owner.
    pub fn record_attention_reply(
        &mut self,
        source: &FixtureCaller,
        contact_id: i64,
        observation: &SourceObservation,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let contact = load_contact(&tx, contact_id)?;
        let (question, case) = load_case_question(&tx, &contact.question_id, now)?;
        let route = load_route(&tx, &question.id, &contact.route_id)?;
        if source.0 != route.source_owner
            || observation.document != route.document
            || observation.observed_at > now
        {
            return Err(Error::AttentionContactUnavailable);
        }
        require_route_grants(&tx, &case, &route, now)?;
        let changed = tx.execute(
            "UPDATE attention_contacts
             SET finished_at = ?2, source_revision = ?3, source_digest = ?4,
                 observed_at = ?5, effective_from = ?6, effective_until = ?7
             WHERE id = ?1 AND finished_at IS NULL AND issued_at <= ?2",
            params![
                contact_id,
                now,
                observation.revision,
                sha256(observation.body.as_bytes()),
                observation.observed_at,
                observation.effective.from,
                observation.effective.until,
            ],
        )?;
        if changed == 0 {
            return Err(Error::AttentionContactUnavailable);
        }
        decision::record_source_in(&tx, source, observation)?;
        latch_if_unsafe(&tx, &question, &case, now)?;
        tx.commit()?;
        Ok(())
    }

    /// Records a transport timeout or a reply without usable source evidence.
    pub fn record_attention_no_answer(
        &mut self,
        owner: &FixtureCaller,
        contact_id: i64,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let contact = load_contact(&tx, contact_id)?;
        let (question, case) = load_case_question(&tx, &contact.question_id, now)?;
        decision::require_owner(&case, owner)?;
        let changed = tx.execute(
            "UPDATE attention_contacts SET finished_at = ?2
             WHERE id = ?1 AND finished_at IS NULL AND issued_at <= ?2",
            params![contact_id, now],
        )?;
        if changed == 0 {
            return Err(Error::AttentionContactUnavailable);
        }
        latch_fallback(&tx, &question)?;
        tx.commit()?;
        Ok(())
    }

    pub fn attention_result(
        &self,
        owner: &FixtureCaller,
        question_id: &str,
        now: i64,
    ) -> Result<AttentionResult, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let (question, case) = load_case_question(&tx, question_id, now)?;
        decision::require_owner(&case, owner)?;
        let evaluation = evaluate(&tx, &question, &case, now)?;
        let mut status = evaluation.status;
        let mut source = None;
        if status == AttentionStatus::Complete {
            match decision::resolve_source(&tx, &case, now) {
                Ok(Decision::Ready(resolved)) => source = Some(resolved),
                Ok(Decision::Hold(_)) | Err(Error::WikiDenied) => status = AttentionStatus::Held,
                Err(error) => return Err(error),
            }
        }
        Ok(AttentionResult {
            fact: question.fact,
            status,
            source,
        })
    }

    pub fn attention_contact_counts(
        &self,
        owner: &FixtureCaller,
        question_id: &str,
        now: i64,
    ) -> Result<AttentionContactCounts, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let (_, case) = load_case_question(&tx, question_id, now)?;
        decision::require_owner(&case, owner)?;
        Ok(tx.query_row(
            "SELECT COUNT(CASE WHEN kind = 'issuance' THEN 1 END),
                    COUNT(CASE WHEN kind = 'fallback' THEN 1 END),
                    COUNT(CASE WHEN kind = 'retry' THEN 1 END),
                    (SELECT COALESCE(SUM(count), 0) FROM attention_suppressions WHERE question_id = ?1)
             FROM attention_contacts WHERE question_id = ?1",
            [question_id],
            |row| Ok(AttentionContactCounts {
                issuance: row.get(0)?, fallback: row.get(1)?, retry: row.get(2)?, suppressed: row.get(3)?,
            }),
        )?)
    }

    /// Inspects issued attempts after restart without granting another send.
    pub fn attention_contact_log(
        &self,
        owner: &FixtureCaller,
        question_id: &str,
        now: i64,
    ) -> Result<Vec<AttentionContactLogEntry>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let (_, case) = load_case_question(&tx, question_id, now)?;
        decision::require_owner(&case, owner)?;
        let mut statement = tx.prepare(
            "SELECT c.id, c.kind, c.retry_of, c.issued_at, c.finished_at,
                    r.id, r.endpoint, r.source_owner, r.document
             FROM attention_contacts c JOIN attention_routes r
               ON r.question_id = c.question_id AND r.id = c.route_id
             WHERE c.question_id = ?1 ORDER BY c.id",
        )?;
        let rows = statement.query_map([question_id], |row| {
            let label: String = row.get(1)?;
            let kind = match label.as_str() {
                "issuance" => ContactKind::Issuance,
                "fallback" => ContactKind::Fallback,
                "retry" => ContactKind::Retry,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(AttentionContactLogEntry {
                contact: AttentionContact {
                    id: row.get(0)?,
                    question_id: question_id.into(),
                    route: AttentionRoute {
                        id: row.get(5)?,
                        endpoint: row.get(6)?,
                        source_owner: row.get(7)?,
                        document: row.get(8)?,
                    },
                    kind,
                    retry_of: row.get(2)?,
                },
                issued_at: row.get(3)?,
                finished_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

pub(crate) fn case_attention_ready(
    connection: &Connection,
    case: &ActiveCase,
    now: i64,
) -> Result<bool, Error> {
    let mut statement =
        connection.prepare("SELECT id FROM attention_questions WHERE case_id = ?1")?;
    let ids = statement.query_map([&case.scope.case_id], |row| row.get::<_, String>(0))?;
    for id in ids {
        let question = load_question(connection, &id?, now)?;
        if evaluate(connection, &question, case, now)?.status != AttentionStatus::Complete {
            return Ok(false);
        }
    }
    Ok(true)
}

struct Question {
    id: String,
    case_id: String,
    fact: String,
    opened_at: i64,
    fallback: bool,
}

fn load_question(connection: &Connection, id: &str, now: i64) -> Result<Question, Error> {
    connection
        .query_row(
            "SELECT case_id, fact, opened_at, fallback FROM attention_questions
         WHERE id = ?1 AND opened_at <= ?2",
            params![id, now],
            |row| {
                Ok(Question {
                    id: id.into(),
                    case_id: row.get(0)?,
                    fact: row.get(1)?,
                    opened_at: row.get(2)?,
                    fallback: row.get(3)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::AttentionQuestionUnavailable)
}

fn load_case_question(
    connection: &Connection,
    id: &str,
    now: i64,
) -> Result<(Question, ActiveCase), Error> {
    let question = load_question(connection, id, now)?;
    let case = decision::active_case(connection, &question.case_id, now)?;
    Ok((question, case))
}

const ROUTE_FIELDS: &str = "id, endpoint, source_owner, document";

fn route_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AttentionRoute> {
    Ok(AttentionRoute {
        id: row.get(0)?,
        endpoint: row.get(1)?,
        source_owner: row.get(2)?,
        document: row.get(3)?,
    })
}

fn load_route(
    connection: &Connection,
    question_id: &str,
    id: &str,
) -> rusqlite::Result<AttentionRoute> {
    connection.query_row(
        &format!("SELECT {ROUTE_FIELDS} FROM attention_routes WHERE question_id = ?1 AND id = ?2"),
        params![question_id, id],
        route_from_row,
    )
}

struct AuthorizedRoute {
    route: AttentionRoute,
    grants: Vec<String>,
}

/// Active read and cache grants both apply to this case store.
fn route_grants(
    connection: &Connection,
    case: &ActiveCase,
    route: &AttentionRoute,
    now: i64,
) -> rusqlite::Result<Option<Vec<String>>> {
    let mut statement = connection.prepare(
        "SELECT id, operation FROM wiki_grants
         WHERE principal = ?1 AND owner = ?2 AND document = ?3 AND case_id = ?4 AND purpose = ?5
           AND operation IN ('read', 'cache') AND valid_from <= ?6 AND ?6 < valid_until AND revoked = 0
         ORDER BY id",
    )?;
    let grants = statement.query_map(
        params![
            case.owner.0,
            route.source_owner,
            route.document,
            case.scope.case_id,
            case.scope.purpose,
            now
        ],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
    )?;
    let mut ids = Vec::new();
    let (mut read, mut cache) = (false, false);
    for grant in grants {
        let (id, operation) = grant?;
        read |= operation == "read";
        cache |= operation == "cache";
        ids.push(id);
    }
    Ok((read && cache).then_some(ids))
}

fn require_route_grants(
    connection: &Connection,
    case: &ActiveCase,
    route: &AttentionRoute,
    now: i64,
) -> Result<(), Error> {
    route_grants(connection, case, route, now)?
        .map(|_| ())
        .ok_or(Error::WikiDenied)
}

fn authorized_routes(
    connection: &Connection,
    question: &Question,
    case: &ActiveCase,
    now: i64,
) -> Result<(Vec<AuthorizedRoute>, Vec<String>), Error> {
    let mut statement = connection.prepare(&format!(
        "SELECT {ROUTE_FIELDS} FROM attention_routes WHERE question_id = ?1 ORDER BY id"
    ))?;
    let rows = statement.query_map([&question.id], route_from_row)?;
    let mut endpoints = BTreeSet::new();
    let mut routes = Vec::new();
    let mut aliases = Vec::new();
    for row in rows {
        let route = row?;
        if let Some(grants) = route_grants(connection, case, &route, now)? {
            if endpoints.insert(route.endpoint.clone()) {
                routes.push(AuthorizedRoute { route, grants });
            } else {
                aliases.push(route.id);
            }
        }
    }
    Ok((routes, aliases))
}

fn governing_route(case: &ActiveCase, route: &AttentionRoute) -> bool {
    route.source_owner == case.scope.owner && route.document == case.scope.document
}

fn governing_version(
    connection: &Connection,
    case: &ActiveCase,
    now: i64,
) -> Result<Option<SourceVersion>, Error> {
    match decision::resolve_source(connection, case, now) {
        Ok(Decision::Ready(source)) => Ok(Some(source.version)),
        Ok(Decision::Hold(_)) | Err(Error::WikiDenied) => Ok(None),
        Err(error) => Err(error),
    }
}

struct Evaluation {
    mode: AttentionMode,
    routes: Vec<AttentionRoute>,
    aliases: Vec<String>,
    latest: BTreeMap<String, ContactRecord>,
    status: AttentionStatus,
}

fn evaluate(
    connection: &Connection,
    question: &Question,
    case: &ActiveCase,
    now: i64,
) -> Result<Evaluation, Error> {
    let (authorized, aliases) = authorized_routes(connection, question, case, now)?;
    let latest = latest_contacts(connection, &question.id)?;
    let mut selected = None;
    if !question.fallback
        && let Some(version) = governing_version(connection, case, now)?
    {
        let basis = coverage::basis(question, case, &authorized, version);
        if let Some(routes) = coverage::quorum(connection, question, case, &authorized, basis, now)?
        {
            let contradicts_proof = routes.iter().any(|route| {
                latest.get(&route.id).is_some_and(|contact| {
                    contact.finished_at.is_some()
                        && (!contact.fresh(case, now)
                            || (governing_route(case, route) && contact.version != Some(version)))
                })
            });
            if !contradicts_proof {
                selected = Some(routes);
            }
        }
    }
    let (mode, routes) = match selected {
        Some(routes) => (AttentionMode::Selective, routes),
        None => (
            AttentionMode::Fallback,
            authorized.into_iter().map(|route| route.route).collect(),
        ),
    };
    let status = if !routes.iter().any(|route| governing_route(case, route)) {
        AttentionStatus::Held
    } else if routes.iter().any(|route| {
        latest
            .get(&route.id)
            .is_none_or(|contact| contact.finished_at.is_none())
    }) {
        AttentionStatus::Pending
    } else if routes
        .iter()
        .any(|route| !latest[&route.id].fresh(case, now))
    {
        AttentionStatus::Held
    } else {
        AttentionStatus::Complete
    };
    Ok(Evaluation {
        mode,
        routes,
        aliases,
        latest,
        status,
    })
}

fn latch_fallback(tx: &Transaction<'_>, question: &Question) -> Result<(), Error> {
    if !question.fallback {
        tx.execute(
            "UPDATE attention_questions SET fallback = 1 WHERE id = ?1",
            [&question.id],
        )?;
    }
    Ok(())
}

fn latch_if_unsafe(
    tx: &Transaction<'_>,
    question: &Question,
    case: &ActiveCase,
    now: i64,
) -> Result<(), Error> {
    if !question.fallback && evaluate(tx, question, case, now)?.mode == AttentionMode::Fallback {
        latch_fallback(tx, question)?;
    }
    Ok(())
}

struct ContactRecord {
    question_id: String,
    route_id: String,
    finished_at: Option<i64>,
    version: Option<SourceVersion>,
    observed_at: Option<i64>,
    effective_from: Option<i64>,
    effective_until: Option<i64>,
}

impl ContactRecord {
    fn fresh(&self, case: &ActiveCase, now: i64) -> bool {
        self.finished_at.is_some_and(|finished| finished <= now)
            && self
                .observed_at
                .is_some_and(|observed| observed >= now.saturating_sub(case.max_source_age))
            && self.effective_from.is_some_and(|from| from <= now)
            && self.effective_until.is_some_and(|until| now < until)
    }
}

const CONTACT_FIELDS: &str = "question_id, route_id, finished_at, source_revision, source_digest, observed_at, effective_from, effective_until";

fn contact_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ContactRecord> {
    let revision: Option<i64> = row.get(3)?;
    Ok(ContactRecord {
        question_id: row.get(0)?,
        route_id: row.get(1)?,
        finished_at: row.get(2)?,
        version: revision
            .map(|revision| row.get(4).map(|digest| SourceVersion { revision, digest }))
            .transpose()?,
        observed_at: row.get(5)?,
        effective_from: row.get(6)?,
        effective_until: row.get(7)?,
    })
}

fn load_contact(connection: &Connection, id: i64) -> Result<ContactRecord, Error> {
    connection
        .query_row(
            &format!("SELECT {CONTACT_FIELDS} FROM attention_contacts WHERE id = ?1"),
            [id],
            contact_from_row,
        )
        .optional()?
        .ok_or(Error::AttentionContactUnavailable)
}

fn latest_contacts(
    connection: &Connection,
    question_id: &str,
) -> rusqlite::Result<BTreeMap<String, ContactRecord>> {
    let mut statement = connection.prepare(&format!(
        "SELECT {CONTACT_FIELDS} FROM attention_contacts WHERE question_id = ?1 ORDER BY id"
    ))?;
    statement
        .query_map([question_id], contact_from_row)?
        .map(|row| row.map(|record| (record.route_id.clone(), record)))
        .collect()
}

fn insert_contact(
    tx: &Transaction<'_>,
    question_id: &str,
    route: AttentionRoute,
    kind: ContactKind,
    retry_of: Option<i64>,
    now: i64,
) -> Result<AttentionContact, Error> {
    let label = match kind {
        ContactKind::Issuance => "issuance",
        ContactKind::Fallback => "fallback",
        ContactKind::Retry => "retry",
    };
    let id = tx.query_row(
        "INSERT INTO attention_contacts (question_id, route_id, kind, retry_of, issued_at)
         VALUES (?1, ?2, ?3, ?4, ?5) RETURNING id",
        params![question_id, route.id, label, retry_of, now],
        |row| row.get(0),
    )?;
    Ok(AttentionContact {
        id,
        question_id: question_id.into(),
        route,
        kind,
        retry_of,
    })
}

fn suppress(
    tx: &Transaction<'_>,
    question_id: &str,
    route_id: &str,
    reason: &str,
    now: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO attention_suppressions (question_id, route_id, reason, count, last_at)
         VALUES (?1, ?2, ?3, 1, ?4)
         ON CONFLICT (question_id, route_id, reason) DO UPDATE
             SET count = count + 1, last_at = MAX(last_at, excluded.last_at)",
        params![question_id, route_id, reason, now],
    )?;
    Ok(())
}

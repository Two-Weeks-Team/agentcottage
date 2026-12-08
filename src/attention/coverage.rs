use super::{
    ActiveCase, AttentionRoute, AuthorizedRoute, CoverageVote, Question, authorized_routes,
    governing_route, governing_version, latch_if_unsafe, load_case_question,
};
use crate::{Error, FixtureCaller, Ledger, SourceVersion, decision};
use rusqlite::{Connection, params};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

impl Ledger {
    /// Returns the scope digest for locally authenticated witnesses of this question.
    pub fn attention_coverage_basis(
        &self,
        owner: &FixtureCaller,
        question_id: &str,
        now: i64,
    ) -> Result<Option<[u8; 32]>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let (question, case) = load_case_question(&tx, question_id, now)?;
        decision::require_owner(&case, owner)?;
        let (routes, _) = authorized_routes(&tx, &question, &case, now)?;
        let version = governing_version(&tx, &case, now)?;
        Ok(version.map(|version| basis(&question, &case, &routes, version)))
    }

    /// Records a statement from one independently authenticated enrolled witness.
    pub fn attest_attention_coverage(
        &mut self,
        witness: &FixtureCaller,
        question_id: &str,
        vote: &CoverageVote,
        now: i64,
    ) -> Result<(), Error> {
        let tx = self.write_transaction()?;
        let (question, case) = load_case_question(&tx, question_id, now)?;
        let enrolled: bool = tx.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM attention_witnesses WHERE question_id = ?1 AND principal = ?2
             )",
            params![question_id, witness.0],
            |row| row.get(0),
        )?;
        if !enrolled
            || vote.window.from < earliest_vote(&question, &case, now)
            || vote.window.from > now
            || now >= vote.window.until
        {
            return Err(Error::CoverageDenied);
        }
        let (routes, _) = authorized_routes(&tx, &question, &case, now)?;
        let version = governing_version(&tx, &case, now)?.ok_or(Error::CoverageDenied)?;
        if vote.basis != basis(&question, &case, &routes, version) {
            return Err(Error::CoverageDenied);
        }
        let selected_ids: BTreeSet<_> = vote.selected.iter().map(String::as_str).collect();
        let selection: Vec<_> = routes
            .iter()
            .map(|route| u8::from(selected_ids.contains(route.route.id.as_str())))
            .collect();
        let selected_count = selection.iter().filter(|selected| **selected == 1).count();
        if selected_count != vote.selected.len()
            || retained_routes(&case, &routes, &selection).is_none()
        {
            return Err(Error::CoverageDenied);
        }
        tx.execute(
            "INSERT INTO attention_votes
                (question_id, witness, basis, valid_from, valid_until, selected)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT DO NOTHING",
            params![
                question_id,
                witness.0,
                vote.basis,
                vote.window.from,
                vote.window.until,
                selection
            ],
        )?;
        if !question.fallback {
            let issued: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM attention_contacts WHERE question_id = ?1)",
                [question_id],
                |row| row.get(0),
            )?;
            if issued {
                latch_if_unsafe(&tx, &question, &case, now)?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

pub(super) fn basis(
    question: &Question,
    case: &ActiveCase,
    routes: &[AuthorizedRoute],
    version: SourceVersion,
) -> [u8; 32] {
    let mut hash = Sha256::new();
    add(&mut hash, b"agentcottage-attention-v1");
    for value in [
        &question.id,
        &question.case_id,
        &question.fact,
        &case.owner.0,
        &case.target,
        &case.scope.owner,
        &case.scope.document,
        &case.scope.purpose,
    ] {
        add(&mut hash, value.as_bytes());
    }
    add(&mut hash, &question.opened_at.to_be_bytes());
    add(&mut hash, &case.max_source_age.to_be_bytes());
    add(&mut hash, &version.revision.to_be_bytes());
    add(&mut hash, &version.digest);
    add(&mut hash, &(routes.len() as u64).to_be_bytes());
    for route in routes {
        for value in [
            &route.route.id,
            &route.route.endpoint,
            &route.route.source_owner,
            &route.route.document,
        ] {
            add(&mut hash, value.as_bytes());
        }
        add(&mut hash, &(route.grants.len() as u64).to_be_bytes());
        for grant in &route.grants {
            add(&mut hash, grant.as_bytes());
        }
    }
    hash.finalize().into()
}

fn add(hash: &mut Sha256, value: &[u8]) {
    hash.update((value.len() as u64).to_be_bytes());
    hash.update(value);
}

pub(super) fn quorum(
    connection: &Connection,
    question: &Question,
    case: &ActiveCase,
    routes: &[AuthorizedRoute],
    basis: [u8; 32],
    now: i64,
) -> Result<Option<Vec<AttentionRoute>>, Error> {
    let mut statement = connection.prepare(
        "SELECT selected, COUNT(DISTINCT witness)
         FROM attention_votes
         WHERE question_id = ?1 AND basis = ?2 AND valid_from >= ?3
           AND valid_from <= ?4 AND ?4 < valid_until
         GROUP BY selected, valid_from, valid_until LIMIT 2",
    )?;
    let mut rows = statement.query(params![
        question.id,
        basis,
        earliest_vote(question, case, now),
        now
    ])?;
    let Some(statement) = rows.next()? else {
        return Ok(None);
    };
    let selection: Vec<u8> = statement.get(0)?;
    let witnesses: i64 = statement.get(1)?;
    if witnesses < 2 || rows.next()?.is_some() {
        return Ok(None);
    }
    Ok(retained_routes(case, routes, &selection))
}

fn earliest_vote(question: &Question, case: &ActiveCase, now: i64) -> i64 {
    now.saturating_sub(case.max_source_age)
        .max(question.opened_at)
}

fn retained_routes(
    case: &ActiveCase,
    routes: &[AuthorizedRoute],
    selection: &[u8],
) -> Option<Vec<AttentionRoute>> {
    if selection.len() != routes.len() || selection.iter().any(|flag| *flag > 1) {
        return None;
    }
    let selected: Vec<_> = routes
        .iter()
        .zip(selection)
        .filter(|(_, flag)| **flag == 1)
        .map(|(route, _)| route.route.clone())
        .collect();
    selected
        .iter()
        .any(|route| governing_route(case, route))
        .then_some(selected)
}

//! Owner-mediated, local export. A packet is descriptive, never an approval,
//! a start grant, or a substitute for the recipient's own access checks.
use crate::{AppointmentAuthority, Decision, Error, EvidenceRef, FixtureCaller, Ledger, decision};
use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;
use std::collections::HashSet;

/// Unserializable selection. Pin the publications as well as their public
/// values: identical content may later be shared under different authority.
pub struct HandoffDraft {
    authority: AppointmentAuthority,
    case_id: String,
    refs: Vec<EvidenceRef>,
    publications: Vec<i64>,
    prepared_at: i64,
}

/// Execution ID and open items describe the export (offer) instant.
/// Consult the ledger for current status, even after acceptance.
#[derive(Debug, Serialize)]
pub struct HandoffV1 {
    case_id: String,
    epoch: i64,
    goal: &'static str,
    refs: Vec<Reference>,
    restrictions: [&'static str; 2],
    open_items: Vec<&'static str>,
    execution_id: Option<String>,
}

#[derive(Debug, Serialize)]
struct Reference {
    case_id: String,
    source_id: String,
    revision: i64,
    digest: String,
    expires_at: i64,
}

impl Ledger {
    pub fn prepare_handoff(
        &mut self,
        owner: &FixtureCaller,
        authority: &AppointmentAuthority,
        case_id: &str,
        refs: &[EvidenceRef],
        now: i64,
    ) -> Result<HandoffDraft, Error> {
        let tx = self.write_transaction()?;
        let draft = HandoffDraft {
            authority: authority.clone(),
            case_id: case_id.into(),
            refs: refs.to_vec(),
            publications: Vec::new(),
            prepared_at: now,
        };
        draft.require_role(&tx, owner, now)?;
        let publications = draft.validate_refs(&tx, owner, now)?;
        Ok(HandoffDraft {
            publications,
            ..draft
        })
    }

    pub fn export_handoff(
        &mut self,
        owner: &FixtureCaller,
        draft: &HandoffDraft,
        now: i64,
    ) -> Result<HandoffV1, Error> {
        let tx = self.write_transaction()?;
        draft.export(&tx, owner, now)
    }
}

fn require_answers(
    tx: &Transaction<'_>,
    case: &decision::ActiveCase,
    now: i64,
) -> Result<(), Error> {
    if !crate::attention::case_attention_ready(tx, case, now)? {
        return Err(Error::DecisionHeld(crate::HoldReason::AttentionPending));
    }
    Ok(())
}

// The packet has room for one execution. Never silently choose one of
// several outstanding obligations or confuse a closed claim with payment.
fn outstanding(
    tx: &Transaction<'_>,
    case_id: &str,
) -> Result<(Option<String>, Vec<&'static str>), Error> {
    let mut query = tx.prepare(
        "WITH work AS (
            SELECT e.id, c.execution_closed=0 AS readback,
                   (p.max_units>0 AND r.execution_id IS NULL) OR
                   EXISTS(SELECT 1 FROM cost_disputes d WHERE d.execution_id=e.id) AS settlement
            FROM execution_outbox e JOIN claims c ON c.request_id=e.id
            JOIN execution_plans p ON p.approval_id=e.approval_id
            LEFT JOIN cost_receipts r ON r.execution_id=e.id
            WHERE c.case_id=?1 AND e.started_at IS NOT NULL
         )
         SELECT id,readback,settlement FROM work WHERE readback OR settlement LIMIT 2",
    )?;
    let mut rows = query.query([case_id])?;
    let mut items = vec!["review_required"];
    let Some(row) = rows.next()? else {
        return Ok((None, items));
    };
    let id = row.get(0)?;
    if row.get::<_, bool>(1)? {
        items.push("await_independent_readback");
    }
    if row.get::<_, bool>(2)? {
        items.push("await_cost_settlement");
    }
    if rows.next()?.is_some() {
        return Err(Error::CaseBusy);
    }
    Ok((Some(id), items))
}

impl HandoffDraft {
    fn require_role(
        &self,
        tx: &Transaction<'_>,
        owner: &FixtureCaller,
        now: i64,
    ) -> Result<(), Error> {
        if !crate::team_schema(tx)? || now < self.prepared_at {
            return Err(Error::AppointmentInactive);
        }
        let valid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM team_admissions t JOIN appointments a ON a.id=t.appointment_id
             JOIN roles r ON r.id=a.role_id JOIN decision_cases c ON c.id=?1
             WHERE c.owner=?2 AND r.owner=c.owner AND r.target_id=c.target AND r.purpose=c.purpose
             AND a.id=?3 AND r.epoch=?4 AND a.issued_epoch=r.epoch AND t.epoch=r.epoch
             AND a.state='active' AND a.issued_at<=?5 AND a.valid_from<=?5 AND ?5<a.valid_until)",
            params![self.case_id, owner.0, self.authority.appointment_id, self.authority.epoch, now],
            |r| r.get(0),
        )?;
        if !valid {
            return Err(Error::AppointmentInactive);
        }
        Ok(())
    }

    fn validate_refs(
        &self,
        tx: &Transaction<'_>,
        owner: &FixtureCaller,
        now: i64,
    ) -> Result<Vec<i64>, Error> {
        let root = decision::active_case(tx, &self.case_id, now)?;
        decision::require_owner(&root, owner)?;
        let mut seen = HashSet::new();
        let mut ids = Vec::new();
        for item in &self.refs {
            let case = decision::active_case(tx, &item.case_id, now)?;
            decision::require_owner(&case, owner)?;
            require_answers(tx, &case, now)?;
            let Decision::Ready(src) = decision::resolve_source(tx, &case, now)? else {
                return Err(Error::SourceChanged);
            };
            if !seen.insert(&item.case_id)
                || case.target != root.target
                || case.scope.purpose != root.scope.purpose
                || item.source_owner != case.scope.owner
                || item.source_id != case.scope.document
                || item.purpose != case.scope.purpose
                || src.version.revision != item.revision
                || src.version.digest != item.digest
            {
                return Err(Error::CaseDenied);
            }
            let id = tx.query_row(
                "SELECT e.id FROM project_current e
                 JOIN project_cases p ON p.case_id=e.case_id JOIN decision_cases c ON c.id=e.case_id
                 JOIN project_cases root ON root.case_id=?1 AND root.project_id=p.project_id AND root.room_id=p.room_id
                 JOIN project_reads b ON b.evidence_id=e.id JOIN wiki_grants g ON g.id=b.grant_id
                 WHERE e.case_id=?2 AND p.project_id=?3 AND p.room_id=?4
                   AND g.revoked=0 AND g.valid_from<=?5 AND ?5<g.valid_until
                 GROUP BY e.id HAVING MAX(MIN(e.expires_at,c.valid_until,g.valid_until))=?6",
                 params![self.case_id, item.case_id, item.project_id, item.room_id, now, item.expires_at],
                 |r| r.get(0),
            )
                 .optional()?.ok_or(Error::CaseDenied)?;
            ids.push(id);
        }
        if !seen.contains(&self.case_id) {
            return Err(Error::CaseDenied);
        }
        Ok(ids)
    }

    fn export(
        &self,
        tx: &Transaction<'_>,
        owner: &FixtureCaller,
        now: i64,
    ) -> Result<HandoffV1, Error> {
        self.require_role(tx, owner, now)?;
        if self.validate_refs(tx, owner, now)? != self.publications {
            return Err(Error::SourceChanged);
        }
        let (execution_id, open_items) = outstanding(tx, &self.case_id)?;
        Ok(HandoffV1 {
            case_id: self.case_id.clone(),
            epoch: self.authority.assignment_epoch()?,
            goal: "review_scoped_change",
            refs: self
                .refs
                .iter()
                .map(|r| Reference {
                    case_id: r.case_id.clone(),
                    source_id: r.source_id.clone(),
                    revision: r.revision,
                    digest: r.digest.iter().map(|b| format!("{b:02x}")).collect(),
                    expires_at: r.expires_at,
                })
                .collect(),
            restrictions: ["no_inherited_approval", "no_repeat_execution"],
            open_items,
            execution_id,
        })
    }
}

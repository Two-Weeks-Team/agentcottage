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

// Publication IDs pin immutable revisions. Their usable lifetimes can still
// shrink when one of several frozen read grants is revoked.
fn live_publication(
    tx: &Transaction<'_>,
    root: &str,
    case: &str,
    now: i64,
) -> Result<(i64, String, String, i64), Error> {
    tx.query_row(
        "SELECT e.id, p.project_id, p.room_id, MAX(MIN(e.expires_at,c.valid_until,g.valid_until))
         FROM project_current e
         JOIN project_cases p ON p.case_id=e.case_id JOIN decision_cases c ON c.id=e.case_id
         JOIN project_cases root ON root.case_id=?1 AND root.project_id=p.project_id AND root.room_id=p.room_id
         JOIN project_reads b ON b.evidence_id=e.id JOIN wiki_grants g ON g.id=b.grant_id
         WHERE e.case_id=?2 AND g.revoked=0 AND g.valid_from<=?3 AND ?3<g.valid_until
         GROUP BY e.id",
        params![root, case, now],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    ).optional()?.ok_or(Error::CaseDenied)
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

const OPEN_WORK: &str = "WITH work AS (
            SELECT e.id, c.execution_closed=0 AS readback,
                   (p.max_units>0 AND r.execution_id IS NULL) OR
                   EXISTS(SELECT 1 FROM cost_disputes d WHERE d.execution_id=e.id) AS settlement
            FROM execution_outbox e JOIN claims c ON c.request_id=e.id
            JOIN execution_plans p ON p.approval_id=e.approval_id
            LEFT JOIN cost_receipts r ON r.execution_id=e.id
            WHERE c.case_id=?1 AND e.started_at IS NOT NULL
         )
         SELECT id,readback,settlement FROM work WHERE readback OR settlement";

fn open_items(readback: bool, settlement: bool) -> Vec<&'static str> {
    let mut items = Vec::new();
    if readback {
        items.push("await_independent_readback");
    }
    if settlement {
        items.push("await_cost_settlement");
    }
    items
}

// Owner inspection. Every started execution with an open obligation, in ID
// order, so that none is hidden when several are outstanding.
pub(crate) fn open_executions(
    tx: &Transaction<'_>,
    case_id: &str,
) -> Result<Vec<(String, Vec<&'static str>)>, Error> {
    let mut query = tx.prepare(&format!("{OPEN_WORK} ORDER BY id"))?;
    let rows = query.query_map([case_id], |r| {
        Ok((r.get(0)?, open_items(r.get(1)?, r.get(2)?)))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

// The packet has room for one execution. Never silently choose one of
// several outstanding obligations or confuse a closed claim with payment.
pub(crate) fn outstanding(
    tx: &Transaction<'_>,
    case_id: &str,
) -> Result<(Option<String>, Vec<&'static str>), Error> {
    let mut query = tx.prepare(&format!("{OPEN_WORK} LIMIT 2"))?;
    let mut rows = query.query([case_id])?;
    let mut items = vec!["review_required"];
    let Some(row) = rows.next()? else {
        return Ok((None, items));
    };
    let id = row.get(0)?;
    items.extend(open_items(row.get(1)?, row.get(2)?));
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
        require_accepted_case(tx, &self.authority.appointment_id, &self.case_id)?;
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
            let (id, project, room, expiry) =
                live_publication(tx, &self.case_id, &item.case_id, now)?;
            if project != item.project_id || room != item.room_id || expiry != item.expires_at {
                return Err(Error::CaseDenied);
            }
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

pub(crate) fn require_accepted_case(
    tx: &rusqlite::Connection,
    appointment: &str,
    case_id: &str,
) -> Result<(), Error> {
    if tx.table_exists(None, "team_offers")?
        && tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM team_offers WHERE successor=?1 AND case_id<>?2)",
            params![appointment, case_id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(Error::AppointmentScopeMismatch);
    }
    Ok(())
}

/// Both parties agree on the offer-time snapshot, successor, term and cost.
/// Later settlement stays authoritative in the ledger. Acceptance never
/// reopens a closed execution or replaces the offered packet.
/// The digest is a binding, not a bearer credential.
#[derive(Clone)]
pub struct HandoffTerms {
    pub id: String,
    pub case_id: String,
    pub packet_digest: [u8; 32],
    pub successor: crate::AppointmentSpec,
    pub max_units: i64,
}

impl HandoffV1 {
    pub fn digest(&self) -> [u8; 32] {
        crate::sha256(&serde_json::to_vec(self).expect("packet uses only JSON primitives"))
    }
}

#[cfg(unix)]
mod transfer {
    use super::*;
    use crate::{
        AssignmentError, CutoffReceipt, VerifiedConnection, appointment,
        team_bridge::TeamExtensions,
    };

    impl HandoffTerms {
        fn binding(&self) -> [u8; 32] {
            let s = &self.successor;
            crate::sha256(
                &serde_json::to_vec(&(
                    &self.id,
                    &self.case_id,
                    self.packet_digest,
                    &s.id,
                    &s.principal,
                    &s.role_id,
                    &s.connector,
                    s.window,
                    self.max_units,
                ))
                .expect("fixed terms"),
            )
        }
    }

    // The binding blob holds the fixed-size terms digest followed by the
    // digest of (immutable publication, effective expiry) pairs. Sorting only
    // here keeps SQL row order irrelevant. The packet still pins display order.
    fn lifetime_digest(mut pairs: Vec<(i64, i64)>) -> [u8; 32] {
        pairs.sort_unstable();
        crate::sha256(&serde_json::to_vec(&pairs).expect("integer pairs"))
    }

    fn install(tx: &Transaction<'_>) -> Result<(), Error> {
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS team_offers(
            id TEXT PRIMARY KEY NOT NULL CHECK(length(id)>0),
            binding BLOB NOT NULL,
            case_id TEXT NOT NULL REFERENCES decision_cases(id),
            predecessor TEXT NOT NULL UNIQUE REFERENCES team_admissions(appointment_id),
            offered_at INTEGER NOT NULL,
            successor TEXT UNIQUE REFERENCES team_admissions(appointment_id),
            accepted_at INTEGER CHECK(accepted_at>=offered_at),
            CHECK((successor IS NULL)=(accepted_at IS NULL))
        );
        CREATE TABLE IF NOT EXISTS team_offer_refs(
            offer TEXT NOT NULL REFERENCES team_offers(id),
            publication INTEGER NOT NULL REFERENCES project_evidence(id),
            PRIMARY KEY(offer,publication)
        );
        CREATE TRIGGER IF NOT EXISTS team_successor_scope BEFORE INSERT ON appointment_grants
        WHEN EXISTS(SELECT 1 FROM team_offers h JOIN case_start_grants g ON g.id=NEW.grant_id
                    WHERE h.successor=NEW.appointment_id AND h.case_id<>g.case_id)
        BEGIN SELECT RAISE(ABORT,'handoff scope mismatch'); END;",
        )?;
        crate::install_write_fence(tx)?;
        Ok(())
    }

    fn revalidate(
        tx: &Transaction<'_>,
        terms: &HandoffTerms,
        owner: &FixtureCaller,
        now: i64,
    ) -> Result<Vec<(i64, i64)>, Error> {
        let mut refs = tx.prepare(
            "SELECT e.case_id,t.publication FROM team_offer_refs t
             JOIN project_evidence e ON e.id=t.publication WHERE t.offer=?1",
        )?;
        let mut rows = refs.query([&terms.id])?;
        let mut lifetimes = Vec::new();
        while let Some(row) = rows.next()? {
            let id = row.get::<_, String>(0)?;
            let case = decision::active_case(tx, &id, now)?;
            decision::require_owner(&case, owner)?;
            require_answers(tx, &case, now)?;
            let (current, _, _, expiry) = live_publication(tx, &terms.case_id, &id, now)?;
            if current != row.get::<_, i64>(1)?
                || !matches!(
                    decision::resolve_source(tx, &case, now)?,
                    Decision::Ready(_)
                )
            {
                return Err(Error::SourceChanged);
            }
            lifetimes.push((current, expiry));
        }
        if lifetimes.is_empty() {
            return Err(Error::CaseDenied);
        }
        Ok(lifetimes)
    }

    impl Ledger {
        /// Suspend first. Unstarted reservations are cancelled, consumed starts
        /// keep their original operation, observation and accounting records.
        pub fn handoff_offer(
            &mut self,
            caps: &TeamExtensions,
            owner: &FixtureCaller,
            draft: &HandoffDraft,
            terms: &HandoffTerms,
            now: i64,
        ) -> Result<CutoffReceipt, Error> {
            caps.require_handoff()?;
            let tx = self.write_transaction()?;
            let packet = draft.export(&tx, owner, now)?;
            let next = &terms.successor;
            if terms.id.trim().is_empty()
                || terms.case_id != draft.case_id
                || terms.packet_digest != packet.digest()
                || terms.max_units < 0
                || next.window.until <= now
                || next.window.from >= next.window.until
                || next.id.is_empty()
                || next.principal.is_empty()
                || next.connector.is_empty()
            {
                return Err(Error::AppointmentScopeMismatch);
            }
            // A case-scoped successor cannot take over another case's
            // readback. Check both the initial plan and explicit replacements
            // in the same write transaction, before suspending the whole role.
            if next.role_id == "observer"
                && tx.query_row(
                    "SELECT EXISTS(
                    SELECT 1 FROM execution_outbox e JOIN claims c ON c.request_id=e.id
                    JOIN team_plan_observers o ON o.approval_id=e.approval_id
                    WHERE e.started_at IS NOT NULL AND c.execution_closed=0 AND c.case_id<>?1
                      AND (o.appointment_id=?2 OR EXISTS(
                          SELECT 1 FROM team_readbacks b
                          WHERE b.execution_id=e.id AND b.appointment_id=?2)))",
                    params![terms.case_id, draft.authority.appointment_id],
                    |row| row.get::<_, bool>(0),
                )?
            {
                return Err(Error::CaseBusy);
            }
            // Keep older grant writers inside the accepted case as well.
            install(&tx)?;
            let cutoff = appointment::suspend_for_offer(&tx, owner, &draft.authority, next, now)?;
            let lifetimes = draft
                .publications
                .iter()
                .copied()
                .zip(packet.refs.iter().map(|item| item.expires_at))
                .collect();
            tx.execute(
                "INSERT INTO team_offers(id,binding,predecessor,offered_at,case_id) VALUES(?1,?2,?3,?4,?5)",
                params![terms.id, [terms.binding(), lifetime_digest(lifetimes)].concat(), cutoff.appointment_id, now, terms.case_id],
            )?;
            for publication in &draft.publications {
                tx.execute(
                    "INSERT INTO team_offer_refs VALUES(?1,?2)",
                    params![terms.id, publication],
                )?;
            }
            tx.commit()?;
            Ok(cutoff)
        }

        /// Only this authenticated call is acceptance. No existing grant,
        /// consent, execution or read permission is copied to the successor.
        pub fn handoff_accept(
            &mut self,
            caps: &TeamExtensions,
            actor: &FixtureCaller,
            terms: &HandoffTerms,
            connection: &VerifiedConnection,
            now: i64,
        ) -> Result<AppointmentAuthority, AssignmentError> {
            caps.require_handoff()?;
            let next = &terms.successor;
            if actor.0 != next.principal || now < next.window.from {
                return Err(AssignmentError::IdentityMismatch);
            }
            let tx = self.write_transaction().map_err(Error::from)?;
            if !tx.table_exists(None, "team_offers").map_err(Error::from)? {
                return Err(Error::CaseDenied.into());
            }
            let (prior, successor, binding): (String, Option<String>, Vec<u8>) = tx
                .query_row(
                    "SELECT predecessor,successor,binding FROM team_offers
                     WHERE id=?1 AND case_id=?2 AND offered_at<=?3
                     AND (accepted_at IS NULL OR accepted_at<=?3)",
                    params![terms.id, terms.case_id, now],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(Error::from)?
                .ok_or(Error::CaseDenied)?;
            // Legacy rows only have the terms digest. They can return a
            // committed receipt, never authorize an unproven first transfer.
            let snapshot = binding
                .strip_prefix(terms.binding().as_slice())
                .ok_or(Error::CaseDenied)?;
            if let Some(successor) = successor {
                if successor != next.id || !matches!(snapshot.len(), 0 | 32) {
                    return Err(Error::CaseDenied.into());
                }
                // A lost reply is a read of the existing appointment. Do not
                // resolve or return sources and never issue another grant.
                // The case may have ended. Its owner still anchors the
                // existing receipt; the assignment and connection must be live.
                let owner = tx
                    .query_row(
                        "SELECT owner FROM decision_cases WHERE id=?1",
                        [&terms.case_id],
                        |row| Ok(FixtureCaller(row.get(0)?)),
                    )
                    .map_err(Error::from)?;
                Self::verify_team_on(&tx, &owner, next, connection, terms.max_units, now)?;
                let epoch = tx
                    .query_row(
                        "SELECT epoch FROM team_admissions WHERE appointment_id=?1",
                        [&next.id],
                        |r| r.get(0),
                    )
                    .map_err(Error::from)?;
                let authority = AppointmentAuthority {
                    appointment_id: next.id.clone(),
                    epoch,
                };
                appointment::current_team_member(&tx, &authority, now)?;
                return Ok(authority);
            }
            let owner = decision::active_case(&tx, &terms.case_id, now)?.owner;
            if snapshot.len() != 32
                || snapshot != lifetime_digest(revalidate(&tx, terms, &owner, now)?)
            {
                return Err(Error::SourceChanged.into());
            }
            appointment::finish_cutoff(&tx, &owner, &prior, now)?;
            let authority =
                Self::admit_team_on(&tx, &owner, next, connection, terms.max_units, now)?;
            let changed=tx.execute(
                "UPDATE team_offers SET successor=?2,accepted_at=?3 WHERE id=?1 AND accepted_at IS NULL",
                params![terms.id, next.id, now],
            ).map_err(Error::from)?;
            if changed != 1 {
                return Err(Error::InvalidTransition.into());
            }
            // Publish the successor and the version that understands its
            // case scope in the same transaction.
            crate::require_schema_version(&tx, crate::ACCEPTED_HANDOFF_SCHEMA_VERSION)
                .map_err(Error::from)?;
            tx.commit().map_err(Error::from)?;
            Ok(authority)
        }
    }
}

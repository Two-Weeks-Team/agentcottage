//! C7 statements captured from the two appointed actors on the paired pipe.
//! The local owner can inspect the evidence for one fixed investigation rule.

use super::Parent;
use crate::{
    AppointmentAuthority, Error, FixtureCaller, Ledger, ProjectScope, Window, appointment,
    cache_candidate::current_project_reference, project_memory, team_wire, wiki,
};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const KEY: &str = "cache.min_idle_days";

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    protocol: Protocol,
    action: Action,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Protocol {
    #[serde(rename = "cottage.rule-trial-evidence.v1")]
    RuleTrial,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Action {
    Propose,
    Review,
    Inspect,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Propose => "propose",
            Self::Review => "review",
            Self::Inspect => "inspect",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Frame {
    pub(super) sequence: u64,
    pub(super) session_id: String,
    pub(super) expected: Request,
    now: i64,
    context: Option<Context>,
    statement: Option<Statement>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    device: String,
    registration: String,
    grant: String,
    selection: u64,
    proposal: String,
    evidence: String,
    proposer: String,
    reviewer: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    appointment: AppointmentAuthority,
    read_grant: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    scope: Scope,
    project: ProjectScope,
    publication: i64,
    current_revision: u8,
    window: Window,
    proposer: Member,
    reviewer: Member,
}

/// Published by the source owner from an approved, earlier completed
/// observation. MacLounge proves the receipt and observation before publishing.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    kind: ObservationKind,
    case_id: String,
    rule: String,
    device: String,
    physical_id: String,
    registration: String,
    grant: String,
    selection: u64,
    reference: String,
    receipt: String,
    sequence: u64,
    moved_at: i64,
    observed_at: i64,
    regenerated: bool,
}

#[derive(Deserialize)]
enum ObservationKind {
    #[serde(rename = "c7.cache-observation.v1")]
    Cache,
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Statement {
    source: String,
    session_id: String,
    revision: u8,
    sequence: u64,
    measured_at: String,
    observed_at: i64,
    retain_until: i64,
    value: Value,
}

struct Basis {
    binding: String,
    observation: Observation,
    shared_at: i64,
}

#[derive(Default)]
pub(super) struct State {
    previous_now: i64,
}

impl State {
    pub(super) fn respond(&mut self, parent: &Parent, frame: &Frame) -> Value {
        if frame.now < self.previous_now {
            return json!({"status":"unavailable"});
        }
        self.previous_now = frame.now;
        dispatch(parent, frame).unwrap_or_else(|| json!({"status":"unavailable"}))
    }
}

fn dispatch(parent: &Parent, frame: &Frame) -> Option<Value> {
    let context = frame.context.as_ref()?;
    let scope = &context.scope;
    let action = frame.expected.action;
    let now = frame.now;
    if scope.device != parent.machine
        || parent.device_id != parent.machine
        || context.current_revision != 1
        || context.window.from < 0
        || context.window.from > now
        || now >= context.window.until.min(parent.valid_until)
        || scope.proposer == scope.reviewer
        || ![
            &scope.registration,
            &scope.grant,
            &scope.proposal,
            &scope.evidence,
            &scope.proposer,
            &scope.reviewer,
        ]
        .into_iter()
        .all(|id| team_wire::identifier(id))
    {
        return None;
    }
    match action {
        Action::Inspect => {
            if parent.role_id != "owner" || frame.statement.is_some() {
                return None;
            }
            let db = super::open_readback_ledger().ok()?;
            let tx = db.connection.unchecked_transaction().ok()?;
            let basis = verify_basis(&tx, parent, context, now)?;
            inspect(&tx, context, &basis, now)
        }
        Action::Propose | Action::Review => {
            let (actor, member, role) = match action {
                Action::Propose => (&scope.proposer, &context.proposer, "researcher"),
                _ => (&scope.reviewer, &context.reviewer, "reviewer"),
            };
            let statement = frame.statement.as_ref()?;
            if &parent.actor_id != actor
                || parent.role_id != role
                || parent.appointment_id != member.appointment.appointment_id
                || statement.session_id != parent.session_id
            {
                return None;
            }
            let mut db = Ledger::open_enrolled_for_write("team.sqlite3").ok()?;
            let tx = db.write_transaction().ok()?;
            let basis = verify_basis(&tx, parent, context, now)?;
            record(&tx, context, &basis, action, statement, now)?;
            crate::install_table_write_fences(&tx, Some("rule_trial_statements")).ok()?;
            tx.commit().ok()?;
            Some(json!({"status":"recorded"}))
        }
    }
}

fn verify_basis(db: &Connection, parent: &Parent, context: &Context, now: i64) -> Option<Basis> {
    let s = &context.scope;
    let case = project_memory::project_case(db, &context.project, now).ok()?;
    if parent.role_id == "owner" && case.owner.0 != parent.actor_id {
        return None;
    }
    let (publication, source) = current_project_reference(db, &case, now).ok()?;
    if publication != context.publication {
        return None;
    }
    let observation: Observation = serde_json::from_str(&source.body).ok()?;
    let (observed_at, shared_at): (i64, i64) = db
        .query_row(
            "SELECT observed_at,shared_at FROM project_evidence WHERE id=?1",
            [publication],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok()?;
    if !matches!(observation.kind, ObservationKind::Cache)
        || observation.case_id != case.scope.case_id
        || observation.rule != KEY
        || observation.device != s.device
        || observation.physical_id != parent.physical_id
        || observation.registration != s.registration
        || observation.grant != s.grant
        || observation.selection != s.selection
        || observation.reference != s.evidence
        || !team_wire::identifier(&observation.receipt)
        || observation.receipt == s.evidence
        || observation.sequence == 0
        || observation.moved_at < 0
        || observation.observed_at <= observation.moved_at
        || observation.observed_at > observed_at
        || shared_at > now
    {
        return None;
    }
    for (actor, member, expected) in [
        (&s.proposer, &context.proposer, "researcher"),
        (&s.reviewer, &context.reviewer, "reviewer"),
    ] {
        if !team_wire::identifier(&member.read_grant) {
            return None;
        }
        let caller = FixtureCaller::from_trusted_adapter(actor);
        let actual = appointment::require_read_propose_role(
            db,
            &member.appointment,
            &caller,
            &case,
            (&parent.machine, &parent.physical_id),
            now,
        )
        .ok()?;
        if actual != expected {
            return None;
        }
        wiki::require_named_read(db, &caller, &case.scope, &member.read_grant, now).ok()?;
    }
    let binding = json!({
        "scope":s,"owner":case.owner.0,"physical_id":parent.physical_id,
        "case":case.scope.case_id,"project":context.project.project_id,"room":context.project.room_id,
        "publication":publication,"window":context.window,
        "proposer":context.proposer,"reviewer":context.reviewer,
    }).to_string();
    Some(Basis {
        binding,
        observation,
        shared_at,
    })
}

fn valid_statement(
    context: &Context,
    basis: &Basis,
    action: Action,
    s: &Statement,
    now: i64,
) -> bool {
    let valid_value = match action {
        Action::Propose => s.value.as_object().is_some_and(|object| {
            object.len() == 1 && object.get(KEY).and_then(Value::as_u64) == Some(3)
        }),
        Action::Review => s.value.is_boolean(),
        Action::Inspect => false,
    };
    valid_value
        && s.revision == 2
        && team_wire::identifier(&s.source)
        && s.source != context.scope.evidence
        && s.source != basis.observation.receipt
        && team_wire::identifier(&s.session_id)
        && team_wire::utc(&s.measured_at)
        && s.sequence > basis.observation.sequence
        && s.observed_at > basis.observation.observed_at
        && s.observed_at >= basis.shared_at.max(context.window.from)
        && s.observed_at <= now
        && now < s.retain_until
        && s.retain_until <= context.window.until
}

fn follows(proposal: &Statement, review: &Statement) -> bool {
    proposal.source != review.source
        && proposal.session_id != review.session_id
        && proposal.sequence < review.sequence
        && proposal.observed_at <= review.observed_at
        && proposal.measured_at <= review.measured_at
}

fn load(
    db: &Connection,
    context: &Context,
    basis: &Basis,
    action: Action,
    now: i64,
) -> Result<Option<Statement>, Error> {
    let scope = &context.scope;
    let saved: Option<(String, String)> = db
        .query_row(
            "SELECT binding,statement FROM rule_trial_statements
         WHERE device=?1 AND registration=?2 AND grant=?3 AND proposal=?4 AND action=?5",
            params![
                scope.device,
                scope.registration,
                scope.grant,
                scope.proposal,
                action.label()
            ],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((binding, raw)) = saved else {
        return Ok(None);
    };
    let stored = serde_json::from_str(&raw).map_err(|_| Error::InvalidTransition)?;
    if binding != basis.binding || !valid_statement(context, basis, action, &stored, now) {
        return Err(Error::CaseDenied);
    }
    Ok(Some(stored))
}

fn record(
    db: &Connection,
    context: &Context,
    basis: &Basis,
    action: Action,
    s: &Statement,
    now: i64,
) -> Option<()> {
    if !valid_statement(context, basis, action, s, now) {
        return None;
    }
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS rule_trial_statements(
            device TEXT NOT NULL,
            registration TEXT NOT NULL,
            grant TEXT NOT NULL,
            proposal TEXT NOT NULL,
            action TEXT NOT NULL CHECK(action IN ('propose','review')),
            source TEXT NOT NULL,
            binding TEXT NOT NULL,
            statement TEXT NOT NULL,
            PRIMARY KEY(device,registration,grant,proposal,action),
            UNIQUE(device,source)
        );",
    )
    .ok()?;
    if action == Action::Review {
        let proposal = load(db, context, basis, Action::Propose, now).ok()??;
        if !follows(&proposal, s) {
            return None;
        }
    }
    if let Some(existing) = load(db, context, basis, action, now).ok()? {
        return (existing == *s).then_some(());
    }
    let scope = &context.scope;
    db.execute(
        "INSERT INTO rule_trial_statements(device,registration,grant,proposal,action,source,binding,statement)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![scope.device, scope.registration, scope.grant, scope.proposal, action.label(),
            s.source, basis.binding, serde_json::to_string(s).ok()?],
    ).ok()?;
    Some(())
}

fn inspect(db: &Connection, context: &Context, basis: &Basis, now: i64) -> Option<Value> {
    let proposal = load(db, context, basis, Action::Propose, now).ok()??;
    let review = load(db, context, basis, Action::Review, now).ok()??;
    if !follows(&proposal, &review) {
        return None;
    }
    let scope = &context.scope;
    let origin = |s: &Statement| {
        json!({
            "sequence":s.sequence,"measured_at":s.measured_at,"observed_at":s.observed_at,
            "retain_until":s.retain_until,
        })
    };
    Some(json!({
        "status":"ok",
        "proposal":{"scope":scope,"actor":scope.proposer,"source":proposal.source,"revision":2,
                    "value":proposal.value.to_string()},
        "review":{"scope":scope,"actor":scope.reviewer,"source":review.source,"revision":2,"value":review.value},
        "provenance":{"publication":context.publication,"observation":scope.evidence,
                      "regenerated":basis.observation.regenerated,
                      "proposal":origin(&proposal),"review":origin(&review)}
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_order_disallows_a_reused_session_source_or_an_older_clock() {
        let proposal = Statement {
            source: "p".into(),
            session_id: "planner".into(),
            revision: 2,
            sequence: 41,
            measured_at: "2030-01-01T00:00:24Z".into(),
            observed_at: 24,
            retain_until: 60,
            value: json!({"cache.min_idle_days":3}),
        };
        let mut review = Statement {
            source: "r".into(),
            session_id: "reviewer".into(),
            revision: 2,
            sequence: 42,
            measured_at: proposal.measured_at.clone(),
            observed_at: proposal.observed_at,
            retain_until: 61,
            value: json!(false),
        };
        assert!(follows(&proposal, &review));
        review.measured_at = "2030-01-01T00:00:23Z".into();
        assert!(!follows(&proposal, &review));
        review.measured_at = proposal.measured_at.clone();
        review.source = proposal.source.clone();
        assert!(!follows(&proposal, &review));
        review.source = "independent".into();
        review.session_id = proposal.session_id.clone();
        assert!(!follows(&proposal, &review));
    }
}

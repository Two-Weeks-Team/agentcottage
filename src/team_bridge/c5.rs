//! C5 calls on the existing paired parent pipes. Stdin can name an action;
//! only the private FD 3 frame supplies the current scope or durable ML proof.
//! The registration owner pins a plan's shared source once, while planning,
//! with `source`. Later calls name that pin and are checked against it.
use super::{Parent, line, read, stopped};
use crate::{
    AppointmentAuthority, CacheCandidateCloseBinding, CacheCandidateClosePreparation,
    CacheCandidateCloseSelection, CacheCandidateCommittedClose, CacheCandidateHistoryContext,
    CacheCandidateMlContribution, CacheCandidateOpinion, CacheCandidatePlan,
    CacheCandidateReadContext, FixtureCaller, Ledger, ProjectScope, SourceVersion, Window,
    cache_candidate::{
        current_project_reference,
        history::{self, CloseScope, CloseSource},
        readback::Sample,
    },
    decision, project_memory,
    team_wire::identifier,
};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    num::NonZeroU64,
    path::Path,
};

pub(super) const PARENT_PROTOCOL: &str = "team.parent.c5.v1";

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Request {
    protocol: Protocol,
    action: Action,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Protocol {
    #[serde(rename = "cottage.cache-candidate.v1")]
    CacheCandidate,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Action {
    Source,
    CheckInputs,
    PrepareReceipt,
    PrepareSource,
    Roster,
    Read,
    Opinion,
    Consult,
    PrepareClose,
    ConfirmClose,
    CloseReceipt,
    Citations,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Planning,
    Closing,
    Closed,
    Held,
    Cancelled,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    sequence: u64,
    session_id: String,
    now: i64,
    expected: Request,
    context: Option<Context>,
    call: Option<Call>,
    measurement: Option<Sample>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    registration: Registration,
    consent: Consent,
    phase: Phase,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Registration {
    id: String,
    owner: String,
    device: String,
    physical_id: String,
    generation: NonZeroU64,
    window: Window,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Consent {
    registration_id: String,
    registration_generation: NonZeroU64,
    generation: NonZeroU64,
    window: Window,
}

impl Context {
    fn live(&self, parent: &Parent, now: i64) -> bool {
        let r = &self.registration;
        let c = &self.consent;
        parent.device_id == parent.machine
            && r.device == parent.machine
            && r.physical_id == parent.physical_id
            && identifier(&r.id)
            && identifier(&r.owner)
            && r.id == c.registration_id
            && r.generation == c.registration_generation
            && 0 <= r.window.from
            && r.window.from <= c.window.from
            && c.window.from <= now
            && now < c.window.until
            && now < r.window.until
            && now < parent.valid_until
    }

    fn scope(&self) -> String {
        // The parent's enrollment and consent epochs supply this namespace.
        // An old plan can never be read under the next issuance.
        format!(
            "{}.{}.{}.{}",
            self.registration.id,
            self.registration.generation,
            self.consent.generation,
            self.consent.window.from
        )
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Target {
    plan: CacheCandidatePlan,
    project: ProjectScope,
    source: SourceClaim,
}

/// The exact plan and project a planning parent asks to pin. It names no
/// source: the child reports the current shared publication.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Lookup {
    plan: CacheCandidatePlan,
    project: ProjectScope,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SourceClaim {
    Version(SourceVersion),
    Publication(PublicationClaim),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicationClaim {
    evidence_id: i64,
}

impl SourceClaim {
    fn publication_id(&self) -> Option<i64> {
        match self {
            Self::Version(_) => None,
            Self::Publication(claim) => Some(claim.evidence_id),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Writer {
    actor_id: String,
    role: String,
    appointment: AppointmentAuthority,
    device: String,
    physical_id: String,
    session_id: String,
    window: Window,
    grant_id: String,
}

impl Writer {
    fn matches(&self, parent: &Parent) -> bool {
        self.actor_id == parent.actor_id
            && self.role == parent.role_id
            && self.appointment.appointment_id == parent.appointment_id
            && self.session_id == parent.session_id
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pick {
    writer: Writer,
    read_id: i64,
    ml: CacheCandidateMlContribution,
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
enum Call {
    Source {
        target: Lookup,
    },
    CheckInputs {
        plan: CacheCandidatePlan,
        preparation: Box<setup::Preparation>,
    },
    PrepareReceipt {
        plan: CacheCandidatePlan,
        preparation: Box<setup::Preparation>,
    },
    PrepareSource {
        plan: CacheCandidatePlan,
        preparation: Box<setup::Preparation>,
    },
    Roster {
        project: ProjectScope,
        target_id: String,
    },
    Read {
        target: Target,
        writer: Writer,
    },
    Opinion {
        target: Target,
        writer: Writer,
        read_id: i64,
        value: CacheCandidateOpinion,
    },
    Consult {
        target: Target,
        input: consult::Input,
    },
    PrepareClose {
        target: Target,
        binding: CacheCandidateCloseBinding,
        picks: Vec<Pick>,
    },
    ConfirmClose {
        target: Target,
        close: Box<CacheCandidateCommittedClose>,
    },
    CloseReceipt {
        target: Target,
        close: Box<CacheCandidateCommittedClose>,
    },
    Citations {
        origin: Target,
        next: Target,
        close: Box<CacheCandidateCommittedClose>,
        reusable_authors: Vec<String>,
    },
}

impl Call {
    fn requirements(&self) -> (Action, Phase, bool) {
        match self {
            Self::Source { .. } => (Action::Source, Phase::Planning, true),
            Self::CheckInputs { .. } => (Action::CheckInputs, Phase::Planning, true),
            Self::PrepareReceipt { .. } => (Action::PrepareReceipt, Phase::Planning, true),
            Self::PrepareSource { .. } => (Action::PrepareSource, Phase::Planning, true),
            Self::Roster { .. } => (Action::Roster, Phase::Planning, true),
            Self::Read { .. } => (Action::Read, Phase::Planning, false),
            Self::Opinion { .. } => (Action::Opinion, Phase::Planning, false),
            Self::Consult { .. } => (Action::Consult, Phase::Planning, false),
            Self::PrepareClose { .. } => (Action::PrepareClose, Phase::Closing, true),
            Self::ConfirmClose { .. } => (Action::ConfirmClose, Phase::Closed, true),
            Self::CloseReceipt { .. } => (Action::CloseReceipt, Phase::Closed, true),
            Self::Citations { .. } => (Action::Citations, Phase::Closed, true),
        }
    }
}

fn unavailable() -> Value {
    json!({"status":"unavailable"})
}

pub(super) fn serve(
    parent: Parent,
    mut control: impl BufRead,
    mut input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    let mut previous = 0;
    let mut ledger = None;
    for sequence in 1.. {
        let Some(raw) = line(&mut input)? else { break };
        let frame: Frame = read(&mut control)?;
        if frame.sequence != sequence
            || frame.session_id != parent.session_id
            || serde_json::from_slice::<Request>(&raw).ok().as_ref() != Some(&frame.expected)
        {
            writeln!(output, "{}", unavailable())?;
            output.flush()?;
            return Err(stopped());
        }
        let reply = if frame.now < previous {
            None
        } else {
            previous = frame.now;
            dispatch(&mut ledger, &parent, &frame)
        };
        writeln!(output, "{}", reply.unwrap_or_else(unavailable))?;
        output.flush()?;
    }
    Ok(())
}

/// Current shared evidence for an exact, owner-scoped C5 project case.
/// This is in-process parent material, not a response or a consent proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CacheCandidateParentSource {
    pub evidence_id: i64,
    pub version: SourceVersion,
}

impl Ledger {
    /// Read the exact shared publication once the local parent has confirmed
    /// the registration, consent and plan mapping. No source body is returned.
    pub fn cache_candidate_parent_source(
        &self,
        owner: &FixtureCaller,
        project: &ProjectScope,
        plan: &CacheCandidatePlan,
        now: i64,
    ) -> Result<CacheCandidateParentSource, crate::Error> {
        let tx = self.connection.unchecked_transaction()?;
        parent_source_on(&tx, owner, project, &plan.target, now).map(|(_, source)| source)
    }
}

fn parent_source_on(
    db: &rusqlite::Connection,
    owner: &FixtureCaller,
    project: &ProjectScope,
    target_id: &str,
    now: i64,
) -> Result<(decision::ActiveCase, CacheCandidateParentSource), crate::Error> {
    let case = project_memory::project_case(db, project, now)?;
    decision::require_owner(&case, owner)?;
    if case.target != target_id {
        return Err(crate::Error::CaseDenied);
    }
    let (evidence_id, source) = current_project_reference(db, &case, now)?;
    Ok((
        case,
        CacheCandidateParentSource {
            evidence_id,
            version: source.version,
        },
    ))
}

fn publication(source: CacheCandidateParentSource) -> Value {
    json!({
        "evidence_id":source.evidence_id,
        "version":{"revision":source.version.revision,"digest":source.version.digest},
    })
}

fn current_target_on(
    db: &rusqlite::Connection,
    c: &Context,
    owner: &FixtureCaller,
    target: &Target,
    now: i64,
) -> Option<(decision::ActiveCase, SourceVersion)> {
    if target.plan.registration != c.scope() || target.plan.mac != c.registration.device {
        return None;
    }
    let (case, source) =
        parent_source_on(db, owner, &target.project, &target.plan.target, now).ok()?;
    let matches = match &target.source {
        SourceClaim::Version(expected) => *expected == source.version,
        SourceClaim::Publication(expected) => expected.evidence_id == source.evidence_id,
    };
    matches.then_some((case, source.version))
}

fn writer_context<'a>(
    db: &Ledger,
    c: &Context,
    owner: &FixtureCaller,
    target: &'a Target,
    writer: &'a Writer,
    actor: &'a FixtureCaller,
    now: i64,
) -> Option<CacheCandidateReadContext<'a>> {
    if writer.device != c.registration.device
        || writer.physical_id != c.registration.physical_id
        || !matches!(writer.role.as_str(), "researcher" | "reviewer")
        || !identifier(&writer.actor_id)
        || !identifier(&writer.session_id)
        || writer.window.from < 0
    {
        return None;
    }
    // Prepare one exact writer against the same snapshot as the publication.
    // The actual read/contribution still applies its transactional gates.
    let tx = db.connection.unchecked_transaction().ok()?;
    let (case, source) = current_target_on(&tx, c, owner, target, now)?;
    let role = crate::appointment::require_read_propose_role(
        &tx,
        &writer.appointment,
        actor,
        &case,
        (&writer.device, &writer.physical_id),
        now,
    )
    .ok()?;
    if role != writer.role {
        return None;
    }
    crate::wiki::require_named_read(&tx, actor, &case.scope, &writer.grant_id, now).ok()?;
    Some(CacheCandidateReadContext {
        plan: &target.plan,
        project: &target.project,
        source,
        actor,
        appointment: &writer.appointment,
        grant_id: &writer.grant_id,
        device: &writer.device,
        physical_id: &writer.physical_id,
        session: &writer.session_id,
        session_window: Window {
            from: writer.window.from.max(c.consent.window.from),
            until: writer
                .window
                .until
                .min(c.consent.window.until)
                .min(c.registration.window.until),
        },
        now,
    })
}

fn close_scope<'a>(
    context: &'a Context,
    owner: &'a FixtureCaller,
    target: &'a Target,
    registration: &'a str,
    now: i64,
) -> CloseScope<'a> {
    CloseScope {
        owner,
        project: &target.project,
        registration,
        device: &context.registration.device,
        physical_id: &context.registration.physical_id,
        now,
    }
}

fn close_receipt(
    context: &Context,
    owner: &FixtureCaller,
    target: &Target,
    close: &CacheCandidateCommittedClose,
    now: i64,
) -> Option<Value> {
    let original = target.source.publication_id()?;
    if close.plan != target.plan {
        return None;
    }
    // Even opening an older ledger through Ledger::open_existing can
    // install schema. A receipt must use a physically read-only connection.
    let db = Connection::open_with_flags(
        Path::new("team.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .ok()?;
    let tx = db.unchecked_transaction().ok()?;
    let version: i64 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .ok()?;
    if !(crate::PROJECT_SCHEMA_VERSION..=crate::ACCEPTED_HANDOFF_SCHEMA_VERSION).contains(&version)
    {
        return None;
    }
    let registration = context.scope();
    let scope = close_scope(context, owner, target, &registration, now);
    history::close_receipt_on(&tx, close, &scope, original)
        .ok()?
        .then(|| json!({"status":"recorded"}))
}

fn dispatch(ledger: &mut Option<Ledger>, parent: &Parent, frame: &Frame) -> Option<Value> {
    let c = frame.context.as_ref()?;
    let call = frame.call.as_ref()?;
    let (action, phase, owner_call) = call.requirements();
    let now = frame.now;
    let phase_matches = action == Action::Roster
        || c.phase == phase
        || (action == Action::Consult && matches!(c.phase, Phase::Closing | Phase::Closed));
    if !c.live(parent, now)
        || action != frame.expected.action
        || !phase_matches
        || if owner_call {
            parent.role_id != "owner" || parent.actor_id != c.registration.owner
        } else {
            !matches!(parent.role_id.as_str(), "researcher" | "reviewer")
        }
    {
        return None;
    }
    let owner = FixtureCaller::from_trusted_adapter(&c.registration.owner);
    if let Call::CloseReceipt { target, close } = call {
        return close_receipt(c, &owner, target, close, now);
    }
    if let Call::CheckInputs { plan, preparation }
    | Call::PrepareSource { plan, preparation }
    | Call::PrepareReceipt { plan, preparation } = call
    {
        return setup::respond(parent, c, &owner, plan, preparation, now, action);
    }
    if let Call::Citations {
        origin,
        next,
        close,
        reusable_authors,
    } = call
    {
        if close.plan != origin.plan {
            return None;
        }
        // One snapshot for both source checks and the lookup: a
        // republication between them must not turn into an empty answer.
        let db = super::open_readback_ledger().ok()?;
        let tx = db.connection.unchecked_transaction().ok()?;
        let version: i64 = tx
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .ok()?;
        if !(crate::BASELINE_SCHEMA_VERSION..=crate::ACCEPTED_HANDOFF_SCHEMA_VERSION)
            .contains(&version)
            || !crate::cache_candidate::c5_schema_installed(&tx).ok()?
        {
            return None;
        }
        current_target_on(&tx, c, &owner, origin, now)?;
        current_target_on(&tx, c, &owner, next, now)?;
        let authors: Vec<_> = reusable_authors.iter().map(String::as_str).collect();
        let history = CacheCandidateHistoryContext {
            owner: &owner,
            origin_project: &origin.project,
            next_plan: &next.plan,
            next_project: &next.project,
            physical_id: &c.registration.physical_id,
            reusable_authors: &authors,
            now,
        };
        // An empty set is an explicit answer: the close and next plan are
        // confirmed and no contributor is currently citable.
        return history::citation_set_on(&tx, &history, close.as_ref())
            .ok()?
            .map(|references| json!({"status":"ok", "citations":references}));
    }
    if let Call::Source { target } = call {
        // Read-only planning pin. A sealed plan keeps its original pin.
        if target.plan.registration != c.scope() || target.plan.mac != c.registration.device {
            return None;
        }
        let db = super::open_readback_ledger().ok()?;
        let tx = db.connection.unchecked_transaction().ok()?;
        if !crate::cache_candidate::plan_open(&tx, &target.plan).ok()? {
            return None;
        }
        let (_, source) =
            parent_source_on(&tx, &owner, &target.project, &target.plan.target, now).ok()?;
        return Some(json!({"status":"ok", "publication":publication(source)}));
    }
    if let Call::Roster { project, target_id } = call {
        let db = super::open_readback_ledger().ok()?;
        let tx = db.connection.unchecked_transaction().ok()?;
        let (case, source) = parent_source_on(&tx, &owner, project, target_id, now).ok()?;
        let members = crate::appointment::current_team_case_roster(
            &tx,
            &case,
            (&c.registration.device, &c.registration.physical_id),
            now,
        )
        .ok()?;
        if members.is_empty() {
            return None;
        }
        return Some(json!({
            "status":"ok",
            "device_id":c.registration.device,
            "case_id":case.scope.case_id,
            "publication":publication(source),
            "members":members,
        }));
    }
    if ledger.is_none() {
        *ledger = Some(Ledger::open_existing(Path::new("team.sqlite3")).ok()?);
    }
    let db = ledger.as_mut()?;

    match call {
        Call::Source { .. }
        | Call::CheckInputs { .. }
        | Call::PrepareSource { .. }
        | Call::Roster { .. } => None,
        Call::Consult { target, input } => {
            consult::dispatch(db, parent, c, &owner, target, input, frame)
        }
        Call::Read { target, writer } | Call::Opinion { target, writer, .. } => {
            if !writer.matches(parent) {
                return None;
            }
            let actor = FixtureCaller::from_trusted_adapter(&parent.actor_id);
            let context = writer_context(db, c, &owner, target, writer, &actor, now)?;
            if let Call::Opinion { read_id, value, .. } = call {
                let result = db
                    .record_cache_candidate_opinion_with_sample(
                        Some(&context),
                        *read_id,
                        *value,
                        target.source.publication_id(),
                        frame.measurement.as_ref(),
                    )
                    .ok()??;
                Some(json!({"status":"ok", "opinion":result}))
            } else {
                let result = db
                    .read_cache_candidate_with_sample(
                        Some(&context),
                        target.source.publication_id(),
                        frame.measurement.as_ref(),
                    )
                    .ok()??;
                Some(json!({"status":"ok", "receipt":result.receipt, "body":result.body}))
            }
        }
        Call::PrepareClose {
            target,
            binding,
            picks,
        } => {
            if !(1..=2).contains(&picks.len()) {
                return None;
            }
            let actors: Vec<_> = picks
                .iter()
                .map(|pick| FixtureCaller::from_trusted_adapter(&pick.writer.actor_id))
                .collect();
            let writers = picks
                .iter()
                .zip(&actors)
                .map(|(pick, actor)| {
                    writer_context(db, c, &owner, target, &pick.writer, actor, now)
                })
                .collect::<Option<Vec<_>>>()?;
            let selections: Vec<_> = picks
                .iter()
                .zip(&writers)
                .map(|(pick, context)| CacheCandidateCloseSelection {
                    context,
                    read_id: pick.read_id,
                    ml: &pick.ml,
                })
                .collect();
            db.prepare_cache_candidate_close_for_publication(
                Some(&CacheCandidateClosePreparation {
                    plan: &target.plan,
                    binding,
                    selections: &selections,
                    now,
                }),
                target.source.publication_id(),
            )
            .ok()?
            .then(|| json!({"status":"ok"}))
        }
        Call::ConfirmClose { target, close } => {
            if close.plan != target.plan {
                return None;
            }
            let registration = c.scope();
            let scope = close_scope(c, &owner, target, &registration, now);
            let source = match &target.source {
                SourceClaim::Version(version) => CloseSource::Version(*version),
                SourceClaim::Publication(claim) => CloseSource::Publication(claim.evidence_id),
            };
            db.confirm_close_in_scope(close, &scope, source)
                .ok()?
                .then(|| json!({"status":"ok"}))
        }
        Call::CloseReceipt { .. } | Call::PrepareReceipt { .. } | Call::Citations { .. } => None,
    }
}

mod consult;
mod setup;

//! Local fixture protocol. The trusted Mac adapter starts the child in a
//! dedicated directory with an enrolled team.sqlite3. No caller-supplied
//! filename, socket, command or self-declared pairing on stdin is accepted.
//! FD 3 carries one authenticated session followed by one attestation per
//! input line. It is private to the parent, which verifies pairing and owns
//! the session clock. Running this fixture is not OS-level authentication.
//!
//! The adapter supplies three distinct pipes, UTF-8 JSON lines of at most
//! 8192 bytes including LF. Send Parent (protocol team.parent.v1) once on
//! FD 3. Pair each team.v1 stdin envelope with a Frame on FD 3 containing
//! its exact expected contents, session ID, sequence starting at 1, trusted
//! ledger seconds (now) and UTC seconds (utc). Header and frame ticks use
//! the same persistent time base across child restarts. Missing, truncated
//! or misordered input ends the channel. Never fall back to another writer.
//!
//! An approve only opens the undo window. After ten seconds, resend that
//! exact request with confirmation on FD 3 from the same decision session
//! within five seconds. A lost session requires new review. After a missing
//! reply use status, optionally with an independent observer on FD 3.
//! Preserve the start and target hold until a verified effect is returned.
//! To sample UTC on the verifying machine, the parent can give the observer
//! a local_measurement request with device_id and an explicit retain_until
//! ledger tick. This request carries no timestamp and is separate from the
//! adapter's optional attested measurement.

//! For read-only document history, stdin carries only
//! {"protocol":"cottage.document-readback.v1"}. Its FD 3 frame attests the
//! same request and supplies the current registration, saved aliases and
//! consent. Without an adapter current map the ledger checks each event
//! against the registered appointment aliases at a later tick than issuance.
//! When these cannot be resolved, the parent omits the context. Only the
//! parent tracks which reply was accepted by the consumer on this pipe;
//! public watermarks are never used as cursors. A new pipe starts with full.
use crate::{
    Decision, FixtureCaller, Ledger,
    appointment::AppointmentAuthority,
    decision, readback_source, team_document,
    team_wire::{self, Action, Admission, Choice, Session, TeamEnvelopeV1, WireError},
};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Transaction, params};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    time::Duration,
};

mod read_gap;
mod readback;
mod rule_trial;

fn open_readback_ledger() -> rusqlite::Result<Ledger> {
    // The trusted parent chooses the enrolled work directory. Readback
    // never opens a writable connection, initializes, or runs migrations.
    let connection = Connection::open_with_flags(
        "team.sqlite3",
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(Ledger { connection })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ControlFrame {
    Team(Box<Frame>),
    Readback(Box<readback::Frame>),
    ReadGap(Box<read_gap::Frame>),
    RuleTrial(Box<rule_trial::Frame>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Parent {
    protocol: String,
    session_id: String,
    paired: bool,
    valid_until: i64,
    actor_id: String,
    device_id: String,
    role_id: String,
    appointment_id: String,
    machine: String,
    physical_id: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame {
    sequence: u64,
    session_id: String,
    now: i64,
    utc: String,
    expected: TeamEnvelopeV1,
    confirmation: Option<Confirmation>,
    observer: Option<Observer>,
}

// Only a parent-attested, separate readback session may request a new
// observation. It cannot choose the document, operation, or expected hash.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observer {
    actor_id: String,
    session_id: String,
    appointment_id: String,
    assignment_epoch: i64,
    device_id: String,
    physical_id: String,
    valid_until: i64,
    // The authenticated parent supplies an independent device measurement.
    // Frame.utc is a request clock and cannot fill this field.
    measurement: Option<readback_source::DeviceReadbackMeasurement>,
    local_measurement: Option<readback_source::LocalReadbackRequest>,
}

impl Observer {
    fn observe(
        &self,
        tx: &Transaction<'_>,
        op: &Operation,
        p: &Parent,
        now: i64,
    ) -> Result<(), WireError> {
        let start = op.start.as_ref().ok_or(WireError::Denied)?;
        if now >= self.valid_until
            || self.actor_id == p.actor_id
            || !team_wire::identifier(&self.session_id)
            || self.session_id == op.origin
            || op.decision_session.as_ref() == Some(&self.session_id)
            || self.device_id != p.machine
            || self.physical_id != p.physical_id
        {
            return Err(WireError::Denied);
        }
        let epoch = tx
            .query_row(
                "SELECT a.issued_epoch FROM appointments a
             JOIN roles r ON r.id=a.role_id AND r.epoch=a.issued_epoch
             JOIN team_admissions t ON t.appointment_id=a.id AND t.epoch=r.epoch
             WHERE a.id=?1 AND a.principal=?2 AND r.id='observer'
               AND r.device=?3 AND r.physical_id=?4 AND a.state='active'
               AND a.issued_at<=?5 AND a.valid_from<=?5 AND ?5<a.valid_until",
                params![
                    self.appointment_id,
                    self.actor_id,
                    self.device_id,
                    self.physical_id,
                    now
                ],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(WireError::Denied)?;
        let authority = AppointmentAuthority {
            appointment_id: self.appointment_id.clone(),
            epoch,
        };
        if authority.assignment_epoch()? != self.assignment_epoch {
            return Err(WireError::Denied);
        }
        if let Some(request) = &self.local_measurement {
            if self.measurement.is_some() {
                return Err(WireError::Denied);
            }
            request.require_device(&self.device_id, now)?;
        }
        let intent = crate::execution::require_execution(tx, &start.execution_id)?.intent;
        let observation = crate::EffectObservation {
            execution_id: start.execution_id.clone(),
            device: self.device_id.clone(),
            physical_id: self.physical_id.clone(),
            target: crate::TargetSnapshot {
                id: intent.target.id,
                digest: intent.effect_digest,
            },
        };
        let mut local_seconds = None;
        let attempt = match crate::execution::observe_effect_with_document_on(
            tx,
            &FixtureCaller(self.actor_id.clone()),
            &observation,
            now,
            || {
                if self.local_measurement.is_some() {
                    local_seconds = readback_source::local_utc_seconds();
                }
            },
        ) {
            Ok(attempt) => attempt,
            Err(crate::Error::EffectMismatch | crate::Error::StateFile(_)) => return Ok(()),
            Err(err) => return Err(err.into()),
        };
        if let Some(request) = &self.local_measurement {
            request.record_observation(tx, &attempt, local_seconds)?;
        } else if let (crate::EffectAttempt::Confirmed(receipt), Some(measurement)) =
            (&attempt, &self.measurement)
        {
            readback_source::record_on(tx, receipt, measurement)?;
        }
        Ok(())
    }
}

// Only the parent can confirm the exact existing decision. This is an
// attestation of liveness, never an action in the public envelope.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirmation {
    decision_id: String,
    session_id: String,
    confirmed_at: i64,
    valid: bool,
}

mod c5;
pub use c5::CacheCandidateParentSource;

fn stopped() -> io::Error {
    io::Error::other("unavailable team channel")
}
fn line(input: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut buf = Vec::new();
    let count = input.take(8193).read_until(b'\n', &mut buf)?;
    if count == 0 {
        return Ok(None);
    }
    if count > 8192 || buf.pop() != Some(b'\n') {
        return Err(stopped());
    }
    Ok(Some(buf))
}
fn read<T: serde::de::DeserializeOwned>(input: &mut impl BufRead) -> io::Result<T> {
    serde_json::from_slice(&line(input)?.ok_or_else(stopped)?).map_err(|_| stopped())
}

pub fn serve_stdio() -> io::Result<()> {
    use rustix::fs::{FileType, fstat};
    let (input, output) = (io::stdin(), io::stdout());
    let fd = File::open("/dev/fd/3")?;
    let mut seen = Vec::new();
    for stat in [fstat(&input)?, fstat(&output)?, fstat(&fd)?] {
        let id = (stat.st_dev, stat.st_ino);
        if FileType::from_raw_mode(stat.st_mode) != FileType::Fifo || seen.contains(&id) {
            return Err(stopped());
        }
        seen.push(id);
    }
    let mut control = BufReader::new(fd);
    let parent: Parent = read(&mut control)?;
    let candidate_pipe = parent.protocol == c5::PARENT_PROTOCOL;
    if (!candidate_pipe && parent.protocol != "team.parent.v1")
        || !parent.paired
        || ![
            &parent.session_id,
            &parent.device_id,
            &parent.actor_id,
            &parent.role_id,
            &parent.appointment_id,
            &parent.machine,
            &parent.physical_id,
        ]
        .iter()
        .all(|id| team_wire::identifier(id))
    {
        return Err(stopped());
    }
    if candidate_pipe {
        return c5::serve(parent, control, input.lock(), output.lock());
    }
    let mut input = input.lock();
    let mut output = output.lock();
    let mut ledger = None;
    let mut readback = readback::State::default();
    let mut read_gap = read_gap::State::default();
    let mut rule_trial = rule_trial::State::default();
    for index in 1.. {
        let Some(raw) = line(&mut input)? else { break };
        match read::<ControlFrame>(&mut control)? {
            ControlFrame::Team(frame) => {
                if frame.sequence != index
                    || frame.session_id != parent.session_id
                    || team_wire::decode(&raw).ok().as_ref() != Some(&frame.expected)
                {
                    writeln!(output, "{}", serde_json::json!({"status":"denied"}))?;
                    return Err(stopped());
                }
                if ledger.is_none() {
                    ledger = Some(
                        Ledger::open_existing(Path::new("team.sqlite3")).map_err(|_| stopped())?,
                    );
                }
                let result = submit(ledger.as_mut().ok_or_else(stopped)?, &parent, &frame);
                let reply = match result {
                    Ok(reply) => reply,
                    Err(WireError::Database(_) | WireError::Ledger(crate::Error::Sqlite(_))) => {
                        Reply::new("held")
                    }
                    Err(_) => Reply::new("denied"),
                };
                writeln!(output, "{}", serde_json::to_string(&reply)?)?;
            }
            ControlFrame::ReadGap(frame) => {
                if frame.sequence != index
                    || frame.session_id != parent.session_id
                    || serde_json::from_slice::<read_gap::Request>(&raw)
                        .ok()
                        .as_ref()
                        != Some(&frame.expected)
                {
                    writeln!(output, "{}", serde_json::json!({"status":"unavailable"}))?;
                    return Err(stopped());
                }
                writeln!(output, "{}", read_gap.respond(&parent, &frame))?;
            }
            ControlFrame::RuleTrial(frame) => {
                if frame.sequence != index
                    || frame.session_id != parent.session_id
                    || serde_json::from_slice::<rule_trial::Request>(&raw)
                        .ok()
                        .as_ref()
                        != Some(&frame.expected)
                {
                    writeln!(output, "{}", serde_json::json!({"status":"unavailable"}))?;
                    return Err(stopped());
                }
                writeln!(output, "{}", rule_trial.respond(&parent, &frame))?;
            }
            ControlFrame::Readback(frame) => {
                if frame.sequence != index
                    || frame.session_id != parent.session_id
                    || serde_json::from_slice::<readback::Request>(&raw)
                        .ok()
                        .as_ref()
                        != Some(&frame.expected)
                {
                    writeln!(output, "{}", serde_json::json!({"status":"unavailable"}))?;
                    return Err(stopped());
                }
                let reply = readback.respond(&parent, &frame);
                writeln!(output, "{}", serde_json::to_string(&reply)?)?;
            }
        }
        output.flush()?;
    }
    Ok(())
}

#[derive(Serialize)]
struct Reply {
    status: String,
    replay: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    start: Option<team_document::Start>,
    #[serde(skip_serializing_if = "Option::is_none")]
    effect: Option<serde_json::Value>,
}
impl Reply {
    fn new(status: &str) -> Self {
        Self {
            status: status.to_owned(),
            replay: false,
            start: None,
            effect: None,
        }
    }
}

// Never derive the appointment from the numeric epoch alone. Different
// roles routinely have the same epoch.
fn authorize(
    tx: &Transaction<'_>,
    p: &Parent,
    f: &Frame,
    case: &decision::ActiveCase,
    started_status: Option<&str>,
) -> Result<(), WireError> {
    let e = &f.expected;
    crate::handoff::require_accepted_case(tx, &p.appointment_id, &e.case_id)?;
    let owner = p.role_id == "owner";
    let role = if owner { "executor" } else { &p.role_id };
    // Only status of an existing start can survive the executor cutoff.
    // An attached observer must still pass its own session, appointment,
    // case and execution checks in Observer::observe.
    let handoff_status = owner
        && started_status.is_some()
        && f.confirmation.is_none()
        && tx.table_exists(None, "team_offers")?
        && tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM team_offers h JOIN execution_outbox x ON x.id=?3
             WHERE h.predecessor=?1 AND h.case_id=?2 AND x.started_at<=h.offered_at
               AND h.offered_at<=?4)",
            params![p.appointment_id, e.case_id, started_status, f.now],
            |row| row.get::<_, bool>(0),
        )?;
    let live = tx
        .query_row(
            "SELECT a.issued_epoch, a.principal FROM appointments a
         JOIN roles r ON r.id=a.role_id
         JOIN team_admissions t ON t.appointment_id=a.id AND t.epoch=a.issued_epoch
         WHERE a.id=?1 AND a.role_id=?2 AND r.owner=?3 AND r.purpose=?4
           AND r.device=?5 AND r.physical_id=?6 AND r.target_id=?7
           AND ((a.state='active' AND r.epoch=a.issued_epoch)
                OR (?9 AND a.state IN ('suspended','offboarded')))
           AND a.issued_at<=?8 AND a.valid_from<=?8 AND ?8<a.valid_until",
            params![
                p.appointment_id,
                role,
                case.owner.0,
                case.scope.purpose,
                p.machine,
                p.physical_id,
                e.target_id,
                f.now,
                handoff_status
            ],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?
        .ok_or(WireError::Denied)?;
    let authority = AppointmentAuthority {
        appointment_id: p.appointment_id.clone(),
        epoch: live.0,
    };
    if authority.assignment_epoch()? != e.assignment_epoch {
        return Err(WireError::Denied);
    }
    if owner {
        decision::require_owner(case, &FixtureCaller(p.actor_id.clone()))?;
        if live.1 == p.actor_id
            || (matches!(e.action, Action::Inspect | Action::Prepare) && p.machine != p.device_id)
        {
            return Err(WireError::Denied);
        }
    } else {
        if !matches!(role, "researcher" | "reviewer")
            || e.action != Action::Inspect
            || live.1 != p.actor_id
            || p.machine != p.device_id
        {
            return Err(WireError::Denied);
        }
        crate::wiki::require_grant(
            tx,
            &FixtureCaller(p.actor_id.clone()),
            &case.scope,
            crate::WikiOperation::Read,
            f.now,
        )?;
    }
    Ok(())
}

#[derive(Serialize, Deserialize)]
struct Operation {
    appointment: String,
    origin: String,
    decision_session: Option<String>,
    binding: Option<team_document::Binding>,
    decision: Option<(String, i64)>,
    start: Option<team_document::Start>,
    deadline: String,
    last_tick: i64,
    last_utc: String,
    status: String,
}

impl Operation {
    fn recovery_id(&self, action: Action) -> Option<&str> {
        self.start
            .as_ref()
            .filter(|_| action == Action::Status)
            .map(|start| start.execution_id.as_str())
    }

    fn apply(&mut self, p: &Parent, f: &Frame, replay: bool) -> Result<(), WireError> {
        let e = &f.expected;
        if self.appointment != p.appointment_id
            || f.now < self.last_tick
            || f.utc < self.last_utc
            || (f.utc >= self.deadline && self.recovery_id(e.action).is_none())
        {
            return Err(WireError::Denied);
        }
        let origin = self.origin == p.session_id && p.device_id == p.machine;
        let deciding = self.decision_session.as_ref() == Some(&p.session_id)
            && (origin || p.device_id != p.machine);
        let allowed = match e.action {
            Action::Prepare | Action::Inspect => origin,
            Action::Status | Action::Cancel => origin || deciding,
            Action::Decide if self.decision_session.is_none() => {
                origin || (p.device_id != p.machine && p.session_id != self.origin)
            }
            Action::Decide => deciding,
        };
        if !allowed {
            return Err(WireError::Denied);
        }
        self.last_tick = f.now;
        self.last_utc.clone_from(&f.utc);
        if replay {
            return Ok(());
        }
        let status = match e.action {
            Action::Inspect | Action::Status => return Ok(()),
            Action::Prepare if self.status == "inspected" => {
                self.deadline = e.expires_at.clone();
                "awaiting_decision"
            }
            Action::Cancel
                if matches!(self.status.as_str(), "awaiting_decision" | "pending_undo") =>
            {
                "cancelled"
            }
            Action::Decide => {
                let next = match (self.status.as_str(), e.decision) {
                    ("awaiting_decision", Some(Choice::Approve)) => "pending_undo",
                    ("awaiting_decision", Some(Choice::Reject)) => "denied",
                    ("awaiting_decision" | "pending_undo", Some(Choice::Revoke)) => "cancelled",
                    _ => return Err(WireError::Denied),
                };
                self.decision_session = Some(p.session_id.clone());
                self.decision = Some((e.request_id.clone(), f.now));
                if e.expires_at < self.deadline {
                    self.deadline = e.expires_at.clone();
                }
                next
            }
            _ => return Err(WireError::Denied),
        };
        self.status = status.into();
        Ok(())
    }
}
fn submit(db: &mut Ledger, p: &Parent, f: &Frame) -> Result<Reply, WireError> {
    let e = &f.expected;
    if f.now < 0
        || f.now >= p.valid_until
        || p.actor_id != e.actor_id
        || p.role_id != e.role_id
        || p.device_id != e.device_id
        || !team_wire::utc(&f.utc)
        || f.utc >= e.expires_at
    {
        return Err(WireError::Denied);
    }
    let actor = FixtureCaller(p.actor_id.clone());
    let session = Session {
        actor: &actor,
        device: &p.device_id,
        role: &p.role_id,
        assignment_epoch: e.assignment_epoch,
        utc: &f.utc,
        now: f.now,
    };
    let tx = db.write_transaction()?;
    let case = decision::active_case(&tx, &e.case_id, f.now)?;
    let previous: Option<String> = tx
        .query_row(
            "SELECT state FROM bridge_operations WHERE operation_id=?1",
            [&e.operation_id],
            |r| r.get(0),
        )
        .optional()?;
    let mut op = if let Some(data) = previous {
        serde_json::from_str(&data).map_err(|_| WireError::Denied)?
    } else {
        // A legacy recording lacks a paired session and cannot be adopted.
        if !matches!(e.action, Action::Inspect | Action::Prepare)
            || tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM team_requests WHERE operation_id=?1)",
                [&e.operation_id],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Err(WireError::Denied);
        }
        Operation {
            appointment: p.appointment_id.clone(),
            origin: p.session_id.clone(),
            decision_session: None,
            binding: None,
            decision: None,
            start: None,
            deadline: e.expires_at.clone(),
            last_tick: f.now,
            last_utc: f.utc.clone(),
            status: "inspected".into(),
        }
    };
    let started_status = op.recovery_id(e.action);
    authorize(&tx, p, f, &case, started_status)?;
    if started_status.is_none()
        && (!matches!(
            decision::resolve_source(&tx, &case, f.now)?,
            Decision::Ready(_)
        ) || !crate::attention::case_attention_ready(&tx, &case, f.now)?)
    {
        return Ok(Reply::new("held"));
    }
    let replay = team_wire::admit_on(&tx, &session, e, started_status)? == Admission::Replay;
    op.apply(p, f, replay)?;
    if let Some(observer) = &f.observer {
        if e.action != Action::Status || f.confirmation.is_some() {
            return Err(WireError::Denied);
        }
        observer.observe(&tx, &op, p, f.now)?;
    }
    if !replay && e.action == Action::Prepare {
        // Inspection-only fixtures can still record a proposal, but gaining
        // an execution grant later requires a completely new preparation.
        op.binding = match team_document::binding(&tx, e, &op.appointment, f.now) {
            Ok(binding) => Some(binding),
            Err(crate::Error::CaseGrantDenied) => None,
            Err(err) => return Err(err.into()),
        };
    }
    // The current grant must still be the grant reviewed at preparation.
    // Never make withdrawal depend on the target remaining unchanged.
    if op.start.is_none()
        && let Some(bound) = &op.binding
        && (replay || e.action != Action::Prepare)
        && e.action != Action::Cancel
        && e.decision != Some(Choice::Revoke)
        && team_document::binding(&tx, e, &op.appointment, f.now)? != *bound
    {
        return Err(WireError::Denied);
    }
    let mut publish = false;
    if let Some(proof) = &f.confirmation {
        let (decision_id, accepted) = op.decision.as_ref().ok_or(WireError::Denied)?;
        if !replay
            || e.decision != Some(Choice::Approve)
            || proof.session_id != p.session_id
            || proof.decision_id != e.request_id
            || *decision_id != e.request_id
        {
            return Err(WireError::Denied);
        }
        if op.start.is_none() {
            if op.status != "pending_undo" {
                return Err(WireError::Denied);
            }
            let elapsed = f.now.checked_sub(*accepted).ok_or(WireError::Denied)?;
            if !proof.valid || elapsed > 15 {
                op.status = "cancelled".into();
            } else if elapsed < 10
                || proof.confirmed_at > f.now
                || proof.confirmed_at < accepted.saturating_add(10)
            {
                return Ok(Reply::new("held"));
            } else {
                let bound = op.binding.as_ref().ok_or(WireError::Denied)?;
                op.start = Some(team_document::start(&tx, e, bound, f.now)?);
                op.status = "unknown".into();
                publish = true;
            }
        }
    }
    let effect = if let Some(start) = &op.start {
        crate::execution::effect_receipt(&tx,&start.execution_id)?.map(|receipt| {
            serde_json::json!({"execution_id":start.execution_id,"observer":receipt.observer,"observed_at":receipt.observed_at})
        })
    } else {
        None
    };
    if effect.is_some() {
        op.status = "verified".into();
    }
    tx.execute(
        "INSERT INTO bridge_operations(operation_id,state) VALUES(?1,?2)
       ON CONFLICT(operation_id) DO UPDATE SET state=excluded.state",
        params![
            e.operation_id,
            serde_json::to_string(&op).map_err(|_| WireError::Invalid)?
        ],
    )?;
    tx.commit()?;
    // Any post-commit failure leaves the start and physical hold intact.
    if publish
        && let (Some(start), Some(binding)) = (&op.start, &op.binding)
        && start.publish(db, &e.operation_id, binding).is_ok()
    {
        op.status = "verifying".into();
    }
    Ok(Reply {
        effect,
        start: op.start,
        status: op.status,
        replay,
    })
}

/// Local adapter boundary. This does not extend the team.v1 parser or enable
/// new stdin commands. Both peers must explicitly negotiate each capability.
pub struct TeamExtensions {
    handoff: bool,
    skill: bool,
}

impl TeamExtensions {
    pub fn from_trusted_adapter(local: &[&str], peer: &[&str]) -> Self {
        let both = |name| local.contains(&name) && peer.contains(&name);
        Self {
            skill: both("import_skill"),
            handoff: both("handoff_offer") && both("handoff_accept"),
        }
    }
    pub(crate) fn require_skill(&self) -> Result<(), crate::Error> {
        self.skill
            .then_some(())
            .ok_or(crate::Error::AppointmentScopeMismatch)
    }
    pub(crate) fn require_handoff(&self) -> Result<(), crate::Error> {
        self.handoff
            .then_some(())
            .ok_or(crate::Error::AppointmentScopeMismatch)
    }
}

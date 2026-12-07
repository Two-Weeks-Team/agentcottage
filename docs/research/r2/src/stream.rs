//! Development transport protocol. The broker holds private route reply bytes.

use crate::{
    model::{self, Action, Case, Grant, ObserverFault, Receipt, Route, Scope, Stratum},
    resilient::{self, Inquiry, Policy, Response},
    signed::{Attachment, Check, Trust},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    io::{BufRead, Read, Write},
};

pub(crate) const SCHEMA: &str = "agentcottage.h1.stream-development.v1";
pub(crate) const PINNED_SCHEMA: &str = "agentcottage.h1.pinned-stream-development.v1";
pub(crate) const PRELOADED_SCHEMA: &str = "agentcottage.h1.preloaded-stream-development.v1";
pub(crate) const MAX_LINE_BYTES: usize = 1_048_576;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Arm {
    Candidate,
    ScheduleBroadcast,
    #[serde(skip_deserializing)]
    UnversionedSchedule,
}

impl Arm {
    fn from_launcher(arm: &str) -> Result<Self, String> {
        match arm {
            "candidate" => Ok(Self::Candidate),
            "schedule_broadcast" => Ok(Self::ScheduleBroadcast),
            "unversioned_schedule" => Ok(Self::UnversionedSchedule),
            _ => Err("invalid launcher arm".into()),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Start {
    schema: String,
    arm: Arm,
    directory: Directory,
    trust_json: String,
    trust_sha256: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PinnedStart {
    schema: String,
    directory_json: String,
    trust_json: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PreloadedStart {
    schema: String,
    directory_json: String,
    trust_json: String,
    preloaded_json: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Directory {
    id: String,
    root: String,
    target: String,
    #[serde(default)]
    stratum: Option<Stratum>,
    tick: u32,
    action: Action,
    local_closure: bool,
    local: Option<Receipt>,
    registry_granted: bool,
    routes: Vec<Endpoint>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    id: String,
    scope: Scope,
    granted: bool,
    reachable: bool,
    relevant_advisory: bool,
}

impl From<Directory> for Case {
    fn from(public: Directory) -> Self {
        Self {
            id: public.id,
            root: public.root,
            stratum: Stratum::Ordinary,
            tick: public.tick,
            target: public.target,
            action: public.action,
            local_closure: public.local_closure,
            local: public.local,
            registry_granted: public.registry_granted,
            coverage: None,
            routes: public
                .routes
                .into_iter()
                .map(|route| Route {
                    id: route.id,
                    scope: route.scope,
                    granted: route.granted,
                    reachable: route.reachable,
                    relevant_advisory: route.relevant_advisory,
                    receipt: None,
                })
                .collect(),
            observer_fault: ObserverFault::None,
            false_claim_day: None,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    sequence: usize,
    route: String,
    response: ReplyBody,
}

#[derive(Deserialize, Serialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum ReplyBody {
    Delivered {
        #[serde(deserialize_with = "explicit_receipt")]
        receipt: Option<Receipt>,
        attachments: Vec<Attachment>,
    },
    Unavailable,
}

// A delivered response must acknowledge the receipt field even when empty.
fn explicit_receipt<'de, D: serde::Deserializer<'de>>(
    value: D,
) -> Result<Option<Receipt>, D::Error> {
    Option::<Receipt>::deserialize(value)
}

#[derive(Serialize)]
struct Dispatch<'a> {
    #[serde(rename = "type")]
    frame_type: &'static str,
    sequence: usize,
    route: &'a str,
}

#[derive(Serialize)]
struct Final<'a> {
    #[serde(rename = "type")]
    frame_type: &'static str,
    scope: &'static str,
    case_id: &'a str,
    #[serde(flatten)]
    inquiry: Inquiry,
    checks: Vec<Check>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preloaded_checks: Option<Vec<PreloadedCheck>>,
}

#[derive(Serialize)]
struct PreloadedCheck {
    witness: u8,
    verified: bool,
}

pub(crate) fn serve_pinned(
    input: &mut impl BufRead,
    output: &mut impl Write,
    arm: &str,
    directory_pin: &str,
    trust_pin: &str,
) -> Result<(), String> {
    let arm = Arm::from_launcher(arm)?;
    let start: PinnedStart = read_frame(input, "pinned start")?;
    if start.schema != PINNED_SCHEMA {
        return Err("invalid pinned start schema".into());
    }
    let directory = pinned_directory(start.directory_json.as_bytes(), directory_pin)?;
    serve_session(
        input,
        output,
        arm,
        directory,
        &start.trust_json,
        trust_pin,
        None,
    )
}

fn pinned_directory(directory_bytes: &[u8], directory_pin: &str) -> Result<Directory, String> {
    if crate::signed::digest_hex(directory_bytes) != directory_pin {
        return Err("public directory does not match the launcher pin".into());
    }
    serde_json::from_slice(directory_bytes).map_err(|_| "invalid pinned public directory".into())
}

pub(crate) fn captured_neutral_directory(raw: &str, directory_pin: &str, case_id: &str) -> bool {
    pinned_directory(raw.as_bytes(), directory_pin)
        .and_then(validate_directory)
        .is_ok_and(|case| case.id == case_id)
}

pub(crate) fn captured_pinned_case(raw: &str, directory_pin: &str, case: &str) -> Option<Case> {
    captured_pinned_case_with_trust(raw, directory_pin, case, None)
}

pub(crate) fn captured_pinned_case_with_trust(
    raw: &str,
    directory_pin: &str,
    case: &str,
    trust_pin: Option<&str>,
) -> Option<Case> {
    let mut input = std::io::Cursor::new(raw.as_bytes());
    let start = read_frame::<PinnedStart>(&mut input, "pinned start").ok()?;
    let initialized_case = pinned_directory(start.directory_json.as_bytes(), directory_pin)
        .and_then(validate_directory)
        .ok()?;
    let trust_bytes = start.trust_json.as_bytes();
    (start.schema == PINNED_SCHEMA
        && input.position() == raw.len() as u64
        && initialized_case.id == case
        && Trust::from_pinned_bytes(
            trust_bytes,
            trust_pin.unwrap_or(&crate::signed::digest_hex(trust_bytes)),
        )
        .is_ok())
    .then_some(initialized_case)
}

pub(crate) fn captured_preloaded_scope(
    raw: &str,
    directory_pin: &str,
    trust_pin: &str,
    preload_pin: &str,
) -> Result<(Case, Vec<Attachment>), String> {
    let mut input = std::io::Cursor::new(raw.as_bytes());
    let start = read_frame::<PreloadedStart>(&mut input, "preloaded start")?;
    if input.position() != raw.len() as u64
        || crate::signed::digest_hex(start.trust_json.as_bytes()) != trust_pin
    {
        return Err("observed startup or witness trust pin disagrees".into());
    }
    let (directory, attachments) = preloaded_scope(&start, directory_pin, preload_pin)?;
    Ok((validate_directory(directory)?, attachments))
}

pub(crate) fn replay_pinned_candidate(
    input: &[u8],
    terminal: &str,
    directory_pin: &str,
    trust_pin: &str,
) -> Result<bool, String> {
    #[derive(Deserialize)]
    struct ProofUse {
        relied_on_proof: bool,
    }

    let mut cursor = std::io::Cursor::new(input);
    let mut output = Vec::new();
    serve_pinned(
        &mut cursor,
        &mut output,
        "candidate",
        directory_pin,
        trust_pin,
    )?;
    if cursor.position() != input.len() as u64
        || output
            .strip_suffix(terminal.as_bytes())
            .is_none_or(|prefix| !prefix.is_empty() && !prefix.ends_with(b"\n"))
    {
        return Err("candidate proof replay disagrees with the observed terminal or input".into());
    }
    serde_json::from_str::<ProofUse>(terminal)
        .map(|frame| frame.relied_on_proof)
        .map_err(|_| "candidate proof replay has no typed proof-use result".into())
}

pub(crate) fn serve(input: &mut impl BufRead, output: &mut impl Write) -> Result<(), String> {
    let start: Start = read_frame(input, "start")?;
    if start.schema != SCHEMA {
        return Err("invalid start schema".into());
    }
    serve_session(
        input,
        output,
        start.arm,
        start.directory,
        &start.trust_json,
        &start.trust_sha256,
        None,
    )
}

pub(crate) fn serve_preloaded(
    input: &mut impl BufRead,
    output: &mut impl Write,
    arm: &str,
    directory_pin: &str,
    trust_pin: &str,
    preload_pin: &str,
) -> Result<(), String> {
    let arm = Arm::from_launcher(arm)?;
    let start: PreloadedStart = read_frame(input, "preloaded start")?;
    let (directory, preloaded) = preloaded_scope(&start, directory_pin, preload_pin)?;
    serve_session(
        input,
        output,
        arm,
        directory,
        &start.trust_json,
        trust_pin,
        Some(preloaded),
    )
}

fn preloaded_scope(
    start: &PreloadedStart,
    directory_pin: &str,
    preload_pin: &str,
) -> Result<(Directory, Vec<Attachment>), String> {
    if start.schema != PRELOADED_SCHEMA {
        return Err("invalid preloaded start schema".into());
    }
    let directory = pinned_directory(start.directory_json.as_bytes(), directory_pin)?;
    let preloaded_bytes = start.preloaded_json.as_bytes();
    if crate::signed::digest_hex(preloaded_bytes) != preload_pin {
        return Err("preloaded proof does not match the launcher pin".into());
    }
    let preloaded = serde_json::from_slice(preloaded_bytes)
        .map_err(|_| "invalid preloaded proof attachments")?;
    Ok((directory, preloaded))
}

fn validate_directory(directory: Directory) -> Result<Case, String> {
    if directory
        .stratum
        .is_some_and(|value| value != Stratum::Ordinary)
    {
        return Err("modern startup accepts only the neutral legacy stratum".into());
    }
    let case = Case::from(directory);
    model::validate_cases(std::slice::from_ref(&case)).map_err(|_| "invalid start directory")?;
    Ok(case)
}

fn serve_session(
    input: &mut impl BufRead,
    output: &mut impl Write,
    arm: Arm,
    directory: Directory,
    trust_json: &str,
    trust_pin: &str,
    preloaded: Option<Vec<Attachment>>,
) -> Result<(), String> {
    let case = validate_directory(directory)?;
    let trust = Trust::from_pinned_bytes(trust_json.as_bytes(), trust_pin)?;
    let snapshot = trust.current_snapshot(&case);
    let mut statement = None;
    let mut checks = Vec::new();
    let mut sequence = 0;
    let policy = match arm {
        Arm::Candidate => Policy::Candidate,
        Arm::ScheduleBroadcast => Policy::ScheduleBroadcast,
        Arm::UnversionedSchedule => Policy::UnversionedSchedule,
    };

    let mut witnesses = BTreeSet::new();
    let mut preloaded_checks = preloaded.as_ref().map(|_| Vec::new());
    if let (Some(attachments), Some(preloaded_checks), Some(snapshot)) =
        (preloaded, &mut preloaded_checks, snapshot)
        && !attachments.is_empty()
        && policy == Policy::Candidate
        && case.action.disposition() == Grant::Granted
    {
        let routes = resilient::eligible_routes(&case);
        if let Some(local) = resilient::closure_receipt(&case, &routes) {
            let eligible: Vec<_> = routes.iter().map(|route| route.id.as_str()).collect();
            let message = trust.coverage_statement(&case, snapshot, local, &eligible)?;
            for attachment in attachments {
                let verified = trust.verify_attachment(&message, &attachment);
                if verified {
                    witnesses.insert(attachment.witness);
                }
                preloaded_checks.push(PreloadedCheck {
                    witness: attachment.witness,
                    verified,
                });
            }
            statement = Some(Ok(message));
        }
    }

    let inquiry = resilient::inquire(
        &case,
        policy,
        witnesses,
        |route, local, eligible, witnesses| -> Result<Response, String> {
            sequence += 1;
            write_frame(
                output,
                &Dispatch {
                    frame_type: "dispatch",
                    sequence,
                    route: &route.id,
                },
            )?;
            let reply: Reply = read_frame(input, "reply")?;
            if reply.sequence != sequence || reply.route != route.id {
                return Err("reply does not match the pending dispatch".into());
            }
            match reply.response {
                ReplyBody::Unavailable => Ok(Response::Unavailable),
                ReplyBody::Delivered {
                    receipt,
                    attachments,
                } => {
                    if receipt
                        .as_ref()
                        .is_some_and(|receipt| !model::valid_receipt(receipt))
                    {
                        return Err("invalid reply receipt".into());
                    }
                    if let (Some(snapshot), Some(local)) = (snapshot, local)
                        && !attachments.is_empty()
                    {
                        let message = statement.get_or_insert_with(|| {
                            trust.coverage_statement(&case, snapshot, local, eligible)
                        });
                        let message = message.as_deref().map_err(Clone::clone)?;
                        for attachment in attachments {
                            let verified = trust.verify_attachment(message, &attachment);
                            if verified {
                                witnesses.insert(attachment.witness);
                            }
                            checks.push(Check {
                                route: route.id.clone(),
                                witness: attachment.witness,
                                verified,
                            });
                        }
                    }
                    Ok(Response::Delivered(receipt))
                }
            }
        },
    )?;
    write_frame(
        output,
        &Final {
            frame_type: "finished",
            scope: "h1_streamed_development_inquiry_only",
            case_id: &case.id,
            inquiry,
            checks,
            preloaded_checks,
        },
    )
}

pub(crate) fn read_frame<T: DeserializeOwned>(
    input: &mut impl BufRead,
    name: &str,
) -> Result<T, String> {
    read_frame_with_limit(input, name, MAX_LINE_BYTES)
}

pub(crate) fn read_frame_with_limit<T: DeserializeOwned>(
    input: &mut impl BufRead,
    name: &str,
    max_bytes: usize,
) -> Result<T, String> {
    let mut frame = Vec::new();
    let count = input
        .take((max_bytes + 1) as u64)
        .read_until(b'\n', &mut frame)
        .map_err(|_| format!("unreadable {name} frame"))?;
    if count == 0 {
        return Err(format!("missing {name} frame"));
    }
    if count > max_bytes || frame.last() != Some(&b'\n') {
        return Err(format!("invalid {name} frame length or delimiter"));
    }
    serde_json::from_slice(&frame).map_err(|_| format!("invalid {name} frame"))
}

fn write_frame(output: &mut impl Write, value: &impl Serialize) -> Result<(), String> {
    serde_json::to_writer(&mut *output, value).map_err(|_| "cannot write stream frame")?;
    output
        .write_all(b"\n")
        .map_err(|_| "cannot delimit stream frame")?;
    output
        .flush()
        .map_err(|_| "cannot flush stream frame".into())
}

//! Development transport protocol. The broker holds private route reply bytes.

use crate::{
    model::{self, Action, Case, ObserverFault, Receipt, Route, Scope, Stratum},
    resilient::{self, Inquiry, Policy, Response},
    signed::{Attachment, Check, Trust},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::io::{BufRead, Read, Write};

pub(crate) const SCHEMA: &str = "agentcottage.h1.stream-development.v1";
pub(crate) const PINNED_SCHEMA: &str = "agentcottage.h1.pinned-stream-development.v1";
const MAX_LINE_BYTES: usize = 1_048_576;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Arm {
    Candidate,
    ScheduleBroadcast,
    #[serde(skip_deserializing)]
    UnversionedSchedule,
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
struct Directory {
    id: String,
    root: String,
    target: String,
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
}

pub(crate) fn serve_pinned(
    input: &mut impl BufRead,
    output: &mut impl Write,
    arm: &str,
    directory_pin: &str,
    trust_pin: &str,
) -> Result<(), String> {
    let arm = match arm {
        "candidate" => Arm::Candidate,
        "schedule_broadcast" => Arm::ScheduleBroadcast,
        "unversioned_schedule" => Arm::UnversionedSchedule,
        _ => return Err("invalid launcher arm".into()),
    };
    let start: PinnedStart = read_frame(input, "pinned start")?;
    if start.schema != PINNED_SCHEMA {
        return Err("invalid pinned start schema".into());
    }
    let directory_bytes = start.directory_json.as_bytes();
    if crate::signed::digest_hex(directory_bytes) != directory_pin {
        return Err("public directory does not match the launcher pin".into());
    }
    let directory: Directory =
        serde_json::from_slice(directory_bytes).map_err(|_| "invalid pinned public directory")?;
    serve_session(input, output, arm, directory, &start.trust_json, trust_pin)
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
    )
}

fn serve_session(
    input: &mut impl BufRead,
    output: &mut impl Write,
    arm: Arm,
    directory: Directory,
    trust_json: &str,
    trust_pin: &str,
) -> Result<(), String> {
    let case = Case::from(directory);
    model::validate_cases(std::slice::from_ref(&case)).map_err(|_| "invalid start directory")?;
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

    let inquiry = resilient::inquire(
        &case,
        policy,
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
        },
    )
}

pub(crate) fn read_frame<T: DeserializeOwned>(
    input: &mut impl BufRead,
    name: &str,
) -> Result<T, String> {
    let mut frame = Vec::new();
    let count = input
        .take((MAX_LINE_BYTES + 1) as u64)
        .read_until(b'\n', &mut frame)
        .map_err(|_| format!("unreadable {name} frame"))?;
    if count == 0 {
        return Err(format!("missing {name} frame"));
    }
    if count > MAX_LINE_BYTES || frame.last() != Some(&b'\n') {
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

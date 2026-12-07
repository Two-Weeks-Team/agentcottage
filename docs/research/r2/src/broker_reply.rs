use crate::{
    model::{Coverage, Receipt, valid_receipt},
    signed::Attachment,
    stream::{ReplyBody, read_frame},
};
use serde::{Deserialize, Serialize};
use std::io::BufRead;

const SCHEMA: &str = "agentcottage.broker-response-development.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Frame {
    schema: String,
    scope_sha256: String,
    sequence: usize,
    endpoint: String,
    reply: Incoming,
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "snake_case", deny_unknown_fields)]
enum Incoming {
    DeliveredRoute {
        origin_ref: String,
        receipt: Receipt,
        attachments: Vec<Attachment>,
    },
    DeliveredRegistry {
        origin_ref: String,
        claim_json: String,
    },
    Empty {
        origin_ref: String,
        #[serde(default)]
        attachments: Vec<Attachment>,
    },
    Timeout,
    Unrecorded,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Channel {
    Route,
    Registry,
}

#[derive(Serialize)]
pub(crate) struct Normalized {
    pub(crate) outcome: &'static str,
    pub(crate) stop: bool,
    pub(crate) route_reply: Option<ReplyBody>,
    pub(crate) registry_coverage: Option<Coverage>,
    #[serde(skip)]
    pub(crate) registry_claim_sha256: Option<String>,
}

pub(crate) fn normalize(
    input: &mut impl BufRead,
    position: usize,
    channel: &str,
    endpoint: &str,
    origin: &str,
    scope_pin: &str,
) -> Result<Normalized, String> {
    let channel = match channel {
        "route" => Channel::Route,
        "registry" => Channel::Registry,
        _ => return Err("invalid broker request channel".into()),
    };
    if position == 0
        || !reference(endpoint)
        || !reference(origin)
        || scope_pin.len() != 64
        || !scope_pin
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err("invalid broker request scope".into());
    }
    read_scoped(input, position, endpoint, scope_pin)?.project(channel, origin)
}

pub(crate) fn read_scoped(
    input: &mut impl BufRead,
    position: usize,
    endpoint: &str,
    scope_pin: &str,
) -> Result<Frame, String> {
    let frame: Frame = read_frame(input, "broker response")?;
    if !input
        .fill_buf()
        .map_err(|_| "unreadable broker response")?
        .is_empty()
    {
        return Err("trailing data after broker response".into());
    }
    if frame.schema != SCHEMA
        || frame.scope_sha256 != scope_pin
        || frame.sequence != position
        || frame.endpoint != endpoint
    {
        return Err("broker reply does not match its dispatch".into());
    }
    Ok(frame)
}

impl Frame {
    pub(crate) fn is_observer_disposition(&self) -> bool {
        matches!(self.reply, Incoming::Timeout | Incoming::Unrecorded)
    }

    pub(crate) fn can_withhold_registry_origin(&self, channel: Channel) -> bool {
        channel == Channel::Registry
            && match &self.reply {
                Incoming::DeliveredRegistry { .. } => true,
                Incoming::Empty { attachments, .. } => attachments.is_empty(),
                _ => false,
            }
    }

    pub(crate) fn project(self, channel: Channel, origin: &str) -> Result<Normalized, String> {
        let mut result = Normalized {
            outcome: "delivered",
            stop: false,
            route_reply: None,
            registry_coverage: None,
            registry_claim_sha256: None,
        };
        match self.reply {
            Incoming::DeliveredRoute {
                origin_ref,
                receipt,
                attachments,
            } if channel == Channel::Route => {
                if origin_ref != origin {
                    return Err("broker route origin mismatch".into());
                }
                if !valid_receipt(&receipt) {
                    return Err("invalid broker route receipt".into());
                }
                result.route_reply = Some(ReplyBody::Delivered {
                    receipt: Some(receipt),
                    attachments,
                });
            }
            Incoming::DeliveredRegistry {
                origin_ref,
                claim_json,
            } if channel == Channel::Registry => {
                if origin_ref != origin {
                    result.outcome = "origin_rejected";
                } else if let Ok(coverage) = serde_json::from_str(&claim_json) {
                    result.registry_coverage = Some(coverage);
                    result.registry_claim_sha256 =
                        Some(crate::signed::digest_hex(claim_json.as_bytes()));
                } else {
                    result.outcome = "unrepresentable";
                }
            }
            Incoming::Empty {
                origin_ref,
                attachments,
            } => {
                if channel == Channel::Registry && !attachments.is_empty() {
                    return Err("broker registry empty reply has route attachments".into());
                }
                if origin_ref != origin {
                    if channel == Channel::Route {
                        return Err("broker empty origin mismatch".into());
                    }
                    result.outcome = "origin_rejected";
                    return Ok(result);
                }
                result.outcome = "empty";
                result.route_reply = (channel == Channel::Route).then_some(ReplyBody::Delivered {
                    receipt: None,
                    attachments,
                });
            }
            Incoming::Timeout => {
                result.outcome = "timeout";
                result.route_reply = (channel == Channel::Route).then_some(ReplyBody::Unavailable);
            }
            Incoming::Unrecorded => {
                result.outcome = "unrecorded";
                result.stop = true;
            }
            _ => return Err("broker reply channel mismatch".into()),
        }
        Ok(result)
    }
}

pub(crate) fn reference(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

impl Normalized {
    pub(crate) fn modern_stream_input(&self, sequence: usize, route: &str) -> Option<String> {
        let response = self.route_reply.as_ref()?;
        Some(
            serde_json::json!({"sequence": sequence, "route": route, "response": response})
                .to_string()
                + "\n",
        )
    }

    pub(crate) fn rejected_registry_origin() -> Self {
        Self {
            outcome: "origin_rejected",
            stop: false,
            route_reply: None,
            registry_coverage: None,
            registry_claim_sha256: None,
        }
    }
}

//! The local owner reads an existing C6b assignment on the paired pipe.

use super::Parent;
use crate::{FixtureCaller, ReadGapScope, Window};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Request {
    protocol: Protocol,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Protocol {
    #[serde(rename = "cottage.read-gap-authority.v1")]
    ReadGap,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Frame {
    pub(super) sequence: u64,
    pub(super) session_id: String,
    pub(super) expected: Request,
    now: i64,
    context: Option<Context>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Context {
    scope: ReadGapScope,
    window: Window,
    expected_epoch: Option<i64>,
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
        query(parent, frame).unwrap_or_else(|| json!({"status":"unavailable"}))
    }
}

fn query(parent: &Parent, frame: &Frame) -> Option<Value> {
    // Presence attests that the Mac host checked live registration and
    // observation sharing. A C6b appointment cannot issue either.
    let context = frame.context.as_ref()?;
    let scope = &context.scope;
    let now = frame.now;
    if parent.role_id != "owner"
        || parent.device_id != parent.machine
        || scope.device != parent.machine
        || scope.physical_id != parent.physical_id
        || context.window.from < 0
        || context.window.from > now
        || now >= context.window.until.min(parent.valid_until)
    {
        return None;
    }
    let ledger = super::open_readback_ledger().ok()?;
    let owner = FixtureCaller::from_trusted_adapter(&parent.actor_id);
    let mut grant = ledger
        .current_read_gap(&owner, scope, context.expected_epoch, now)
        .ok()??;
    grant.window.from = grant.window.from.max(context.window.from);
    grant.window.until = grant
        .window
        .until
        .min(context.window.until)
        .min(parent.valid_until);
    Some(json!({
        "status":"ok",
        "session_id":parent.session_id,
        "sequence":frame.sequence,
        "checked_at":now,
        "signal":"free_read_gap",
        "scope":scope,
        "assignment":grant,
        "can_read":true,
        "can_propose":true,
    }))
}

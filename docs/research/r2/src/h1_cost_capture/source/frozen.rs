use super::{Assignment, IssueKind, Observed};
use crate::{
    broker_reply::{Channel, Normalized},
    ledger,
    linked_capture::attestation::canonical_digest,
    model::{self, Arm, Case, CaseRun, Grant, Manifest, Trace},
    signed::digest_hex,
    signed_broker::Request,
    stream::ReplyBody,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt::Write;

const BINARY_SHA256: &str = "9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83";
const ADAPTER_SHA256: &str = "c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Transcript {
    directory_json: String,
    binary_sha256: String,
    adapter_sha256: String,
    invocations: Vec<Invocation>,
}

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Phase {
    Directory,
    Registry,
    Routes,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Invocation {
    phase: Phase,
    input_json: String,
    stdout_json: String,
    stderr: String,
    exit_code: i32,
}

pub(super) struct Reached {
    pub(super) request: Request,
    pub(super) reply: Normalized,
}

fn initial_case(raw: &str, assignment: &Assignment) -> Result<Case, IssueKind> {
    let invalid = IssueKind::StartupMismatch;
    if digest_hex(raw.as_bytes()) != assignment.directory_sha256 {
        return Err(invalid);
    }
    let mut value: Value = serde_json::from_str(raw).map_err(|_| invalid)?;
    if canonical_digest(&value).map_err(|_| invalid)? != assignment.directory_sha256 {
        return Err(invalid);
    }
    let fields = value.as_object_mut().ok_or(invalid)?;
    for (field, neutral) in [
        ("coverage", Value::Null),
        ("observer_fault", json!("none")),
        ("false_claim_day", Value::Null),
    ] {
        if fields.insert(field.into(), neutral).is_some() {
            return Err(invalid);
        }
    }
    let routes = fields
        .get_mut("routes")
        .and_then(Value::as_array_mut)
        .ok_or(invalid)?;
    for route in routes {
        if route
            .as_object_mut()
            .ok_or(invalid)?
            .insert("receipt".into(), Value::Null)
            .is_some()
        {
            return Err(invalid);
        }
    }
    let case: Case = serde_json::from_value(value).map_err(|_| invalid)?;
    if case.id != assignment.root || model::validate_cases(std::slice::from_ref(&case)).is_err() {
        return Err(invalid);
    }
    Ok(case)
}

fn legacy_ascii_json(json: &str) -> String {
    let mut ascii = String::with_capacity(json.len() + 1);
    // Python's JSON encoder escapes DEL and emits supplementary scalars as surrogate pairs.
    for character in json.chars() {
        if character <= '~' {
            ascii.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                write!(&mut ascii, "\\u{unit:04x}").expect("writing to a String is infallible");
            }
        }
    }
    ascii
}

fn read_phase(
    invocations: &mut std::slice::Iter<'_, Invocation>,
    phase: Phase,
    case: &Case,
    arm: Arm,
) -> Result<Trace, IssueKind> {
    let record = invocations.next().ok_or(IssueKind::FrozenPhaseMismatch)?;
    if record.phase != phase {
        return Err(IssueKind::FrozenPhaseMismatch);
    }
    let manifest = json!({"schema": model::SCHEMA, "rows": [case]}).to_string();
    let input = legacy_ascii_json(&manifest) + "\n";
    if record.input_json != input {
        return Err(IssueKind::FrozenInputMismatch);
    }
    if record.exit_code != 0 || !record.stderr.is_empty() {
        return Err(IssueKind::FrozenOutputMismatch);
    }
    let manifest: Manifest<CaseRun> =
        serde_json::from_str(&record.stdout_json).map_err(|_| IssueKind::FrozenOutputMismatch)?;
    let [mut run]: [CaseRun; 1] = manifest
        .rows
        .try_into()
        .map_err(|_| IssueKind::FrozenOutputMismatch)?;
    if manifest.schema != model::SCHEMA || run.id != case.id || run.arms.len() != Arm::ALL.len() {
        return Err(IssueKind::FrozenOutputMismatch);
    }
    run.arms.remove(&arm).ok_or(IssueKind::FrozenOutputMismatch)
}

fn read_contact<'a>(
    replies: &mut std::slice::Iter<'a, Reached>,
    channel: Channel,
    endpoint: &str,
) -> Result<&'a Normalized, IssueKind> {
    let read = replies.next().ok_or(IssueKind::FrozenDispatchMismatch)?;
    if read.request.channel != channel || read.request.endpoint != endpoint {
        return Err(IssueKind::FrozenDispatchMismatch);
    }
    Ok(&read.reply)
}

fn is_eligible(route: &model::Route, arm: Arm) -> bool {
    route.granted
        && route.reachable
        && (route.scope == model::Scope::Schedule
            || (arm == Arm::Selective && route.relevant_advisory))
}

fn check_stop(
    invocations: std::slice::Iter<'_, Invocation>,
    replies: std::slice::Iter<'_, Reached>,
    outcome: Option<&Observed>,
    stopped: bool,
) -> Result<(), IssueKind> {
    if stopped && invocations.len() == 0 && replies.len() == 0 && outcome.is_none() {
        Ok(())
    } else {
        Err(IssueKind::FrozenPhaseMismatch)
    }
}

impl Transcript {
    pub(super) fn verify(
        &self,
        assignment: &Assignment,
        reached: &[Reached],
        outcome: Option<&Observed>,
        stopped: bool,
    ) -> Result<Case, IssueKind> {
        if self.binary_sha256 != BINARY_SHA256 || self.adapter_sha256 != ADAPTER_SHA256 {
            return Err(IssueKind::FrozenIdentityMismatch);
        }
        let arm = match assignment.arm {
            ledger::Arm::FrozenR21 => Arm::Selective,
            ledger::Arm::ScheduleBroadcast => Arm::ScheduleBroadcast,
            _ => return Err(IssueKind::FrozenIdentityMismatch),
        };
        let mut case = initial_case(&self.directory_json, assignment)?;
        let mut invocations = self.invocations.iter();
        let mut replies = reached.iter();
        let mut plan = read_phase(&mut invocations, Phase::Directory, &case, arm)?;
        let grant = case.action.disposition();
        let mut expected_routes = Vec::new();
        if grant == Grant::Granted {
            expected_routes.extend(
                case.routes
                    .iter()
                    .filter(|route| is_eligible(route, arm))
                    .map(|route| route.id.clone()),
            );
        }
        if plan.grant != grant || plan.attempts != expected_routes {
            return Err(IssueKind::FrozenDispatchMismatch);
        }

        let registry_lookups = plan.registry_lookups;
        if registry_lookups != 0 {
            if registry_lookups != 1
                || arm != Arm::Selective
                || grant != Grant::Granted
                || !case.registry_granted
            {
                return Err(IssueKind::FrozenDispatchMismatch);
            }
            let reply = read_contact(&mut replies, Channel::Registry, "registry")?;
            if reply.stop {
                return check_stop(invocations, replies, outcome, stopped).map(|()| case);
            }
            case.coverage = reply.registry_coverage.clone();
            plan = read_phase(&mut invocations, Phase::Registry, &case, arm)?;
            if plan.grant != grant
                || plan.registry_lookups != registry_lookups
                || (!plan.attempts.is_empty() && plan.attempts != expected_routes)
            {
                return Err(IssueKind::FrozenDispatchMismatch);
            }
        }
        let final_inquiry = if plan.attempts.is_empty() {
            plan
        } else {
            for route in case
                .routes
                .iter_mut()
                .filter(|route| is_eligible(route, arm))
            {
                let reply = read_contact(&mut replies, Channel::Route, &route.id)?;
                if reply.stop {
                    return check_stop(invocations, replies, outcome, stopped).map(|()| case);
                }
                route.receipt = match reply.route_reply.as_ref() {
                    Some(ReplyBody::Delivered { receipt, .. }) => receipt.clone(),
                    Some(ReplyBody::Unavailable) => None,
                    None => return Err(IssueKind::FrozenInputMismatch),
                };
            }
            let selected = read_phase(&mut invocations, Phase::Routes, &case, arm)?;
            if selected.grant != grant
                || selected.registry_lookups != registry_lookups
                || selected.attempts != plan.attempts
            {
                return Err(IssueKind::FrozenDispatchMismatch);
            }
            selected
        };
        if invocations.len() != 0 || replies.len() != 0 || stopped {
            return Err(IssueKind::FrozenPhaseMismatch);
        }
        if outcome.is_none_or(|row| {
            row.grant != final_inquiry.grant || row.source != final_inquiry.source
        }) {
            return Err(IssueKind::TerminalMismatch);
        }
        Ok(case)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crossed::{Key, Registry};

    #[test]
    fn frozen_serialization_preserves_json_escapes_and_matches_ascii_unicode_encoding() {
        let value = json!({"target": "서울 🧪\u{7f}\n\"\\"});
        let escaped = legacy_ascii_json(&value.to_string());
        assert_eq!(
            escaped,
            r#"{"target":"\uc11c\uc6b8 \ud83e\uddea\u007f\n\"\\"}"#,
        );
        assert_eq!(serde_json::from_str::<Value>(&escaped).unwrap(), value);
    }

    #[test]
    fn the_signed_startup_directory_cannot_carry_preloaded_route_or_registry_replies() {
        let mut directory = json!({
            "id": "case", "root": "root", "target": "fixture-target", "stratum": "ordinary",
            "tick": 10, "action": {"granted": true, "epoch": 4, "current_epoch": 4, "conflicting": false},
            "local_closure": false, "local": null, "registry_granted": false,
            "routes": [{"id": "r", "scope": "schedule", "granted": true, "reachable": true,
                        "relevant_advisory": false}],
        });
        let mut assignment = Assignment {
            key: Key {
                mask: 0,
                erased_witness: 1,
                registry: Registry::Complete,
            },
            arm: ledger::Arm::FrozenR21,
            root: "case".into(),
            run: "run".into(),
            directory_sha256: digest_hex(directory.to_string().as_bytes()),
        };
        let raw = directory.to_string();
        let case = initial_case(&raw, &assignment).ok().unwrap();
        assert!(case.coverage.is_none());
        assert!(case.routes[0].receipt.is_none());

        directory["routes"][0]["receipt"] = json!({
            "owner": "schedule", "revision": 1, "day": 81, "from": 1, "until": 20,
        });
        let supplied = directory.to_string();
        assignment.directory_sha256 = digest_hex(supplied.as_bytes());
        assert!(matches!(
            initial_case(&supplied, &assignment),
            Err(IssueKind::StartupMismatch)
        ));

        let mut supplied: Value = serde_json::from_str(&raw).unwrap();
        supplied["coverage"] = json!({
            "case_id":"case", "tick":10, "revision":1, "day":81, "route_ids":["r"],
        });
        let supplied = supplied.to_string();
        assignment.directory_sha256 = digest_hex(supplied.as_bytes());
        assert!(matches!(
            initial_case(&supplied, &assignment),
            Err(IssueKind::StartupMismatch)
        ));
    }
}

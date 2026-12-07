use crate::broker_reply;
use serde_json::{Value, json};
use std::io::Cursor;

const SCOPE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn reply(payload: Value) -> Value {
    json!({
        "schema":"agentcottage.broker-response-development.v1","scope_sha256":SCOPE,
        "sequence":1,"endpoint":"fixture-route","reply":payload
    })
}

fn admit(frame: Value, channel: &str) -> Result<Value, String> {
    let mut input = Cursor::new(frame.to_string() + "\n");
    broker_reply::normalize(
        &mut input,
        1,
        channel,
        "fixture-route",
        "enrolled-fixture-origin",
        SCOPE,
    )
    .and_then(|value| serde_json::to_value(value).map_err(|error| error.to_string()))
}

#[test]
fn broker_retains_distinct_empty_timeout_and_unrecorded_outcomes() {
    let empty = admit(
        reply(json!({
            "status":"empty","origin_ref":"enrolled-fixture-origin"
        })),
        "route",
    )
    .unwrap();
    assert_eq!(empty["outcome"], "empty");
    assert_eq!(empty["stop"], false);
    assert_eq!(
        empty["route_reply"],
        json!({"status":"delivered","receipt":null,"attachments":[]})
    );
    let empty_with_proof = reply(json!({
        "status":"empty", "origin_ref":"enrolled-fixture-origin",
        "attachments":[{"witness":1,"signature_hex":"opaque-test-vote"}]
    }));
    let carried = admit(empty_with_proof.clone(), "route").unwrap();
    assert_eq!(carried["route_reply"]["attachments"][0]["witness"], 1);
    assert_eq!(carried["route_reply"]["receipt"], Value::Null);
    assert_eq!(
        admit(empty_with_proof, "registry").unwrap_err(),
        "broker registry empty reply has route attachments"
    );
    let timeout = admit(reply(json!({"status":"timeout"})), "route").unwrap();
    assert_eq!(timeout["outcome"], "timeout");
    assert_eq!(timeout["stop"], false);
    assert_eq!(timeout["route_reply"], json!({"status":"unavailable"}));
    let unrecorded = admit(reply(json!({"status":"unrecorded"})), "route").unwrap();
    assert_eq!(unrecorded["outcome"], "unrecorded");
    assert_eq!(unrecorded["stop"], true);
    assert!(unrecorded["route_reply"].is_null());
}

#[test]
fn broker_rejects_corrupt_route_body_and_mismatched_enrollment() {
    let ordinary = json!({
        "status":"delivered_route","origin_ref":"enrolled-fixture-origin",
        "receipt":{"owner":"schedule","revision":2,"day":81,"from":1,"until":20},
        "attachments":[{"witness":1,"signature_hex":"opaque-test-vote"}]
    });
    let good = admit(reply(ordinary.clone()), "route").unwrap();
    assert_eq!(good["route_reply"]["receipt"]["day"], 81);
    assert_eq!(good["route_reply"]["attachments"], ordinary["attachments"]);
    let mut invalid = ordinary.clone();
    invalid["receipt"]["day"] = 367.into();
    assert_eq!(
        admit(reply(invalid), "route").unwrap_err(),
        "invalid broker route receipt"
    );
    let mut wrong_origin = ordinary.clone();
    wrong_origin["origin_ref"] = "other-origin".into();
    assert_eq!(
        admit(reply(wrong_origin), "route").unwrap_err(),
        "broker route origin mismatch"
    );
    let mut wrong_sequence = reply(ordinary.clone());
    wrong_sequence["sequence"] = 2.into();
    assert_eq!(
        admit(wrong_sequence, "route").unwrap_err(),
        "broker reply does not match its dispatch"
    );
    let mut other_scope = reply(ordinary.clone());
    other_scope["scope_sha256"] = "b".repeat(64).into();
    assert_eq!(
        admit(other_scope, "route").unwrap_err(),
        "broker reply does not match its dispatch"
    );
    assert_eq!(
        admit(reply(ordinary), "registry").unwrap_err(),
        "broker reply channel mismatch"
    );
}

#[test]
fn broker_registry_preserves_literal_scope_and_classifies_withholding() {
    let claim = json!({"case_id":"wrong-case","tick":99,"revision":1,"day":80,
                       "route_ids":["route-2","route-1"]});
    let frame = |origin, claim_json: String| {
        reply(json!({
            "status":"delivered_registry","origin_ref":origin,"claim_json":claim_json,
        }))
    };
    let literal = admit(
        frame("enrolled-fixture-origin", claim.to_string()),
        "registry",
    )
    .unwrap();
    assert_eq!(literal["outcome"], "delivered");
    assert_eq!(literal["registry_coverage"], claim);
    let foreign = admit(frame("other-origin", claim.to_string()), "registry").unwrap();
    assert_eq!(foreign["outcome"], "origin_rejected");
    assert!(foreign["registry_coverage"].is_null());
    let foreign_empty = reply(json!({"status":"empty","origin_ref":"other-origin"}));
    let refused = admit(foreign_empty.clone(), "registry").unwrap();
    assert_eq!(refused, foreign);
    assert_eq!(
        admit(foreign_empty, "route").unwrap_err(),
        "broker empty origin mismatch"
    );
    let duplicate = "{\"case_id\":\"first\",\"case_id\":\"second\",\"tick\":1,\"revision\":1,\"day\":80,\"route_ids\":[]}";
    let unavailable = admit(
        frame("enrolled-fixture-origin", duplicate.into()),
        "registry",
    )
    .unwrap();
    assert_eq!(unavailable["outcome"], "unrepresentable");
    assert!(unavailable["registry_coverage"].is_null());
}

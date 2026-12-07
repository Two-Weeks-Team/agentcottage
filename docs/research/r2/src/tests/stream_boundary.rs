use crate::{signed, stream};
use serde_json::{Value, json};
use std::io::Cursor;

const TRUST: &str = include_str!("../../../development/h1-signed/trust.fixture.json");
const FIXTURES: &str = include_str!("../../../development/h1-signed/signed.fixture.json");

fn start(arm: &str) -> Value {
    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    let mut directory = fixtures["rows"][0]["case"].clone();
    let root = directory.as_object_mut().unwrap();
    for field in ["stratum", "coverage", "observer_fault", "false_claim_day"] {
        root.remove(field);
    }
    for route in root["routes"].as_array_mut().unwrap() {
        route.as_object_mut().unwrap().remove("receipt");
    }
    json!({
        "schema":stream::SCHEMA,
        "arm":arm,
        "directory":directory,
        "trust_json":TRUST,
        "trust_sha256":signed::digest_hex(TRUST.as_bytes()),
    })
}

fn delivered(sequence: u32, route: &str, day: u16, revision: u32, attachments: Value) -> Value {
    json!({
        "sequence":sequence, "route":route,
        "response":{
            "status":"delivered", "attachments":attachments,
            "receipt":{"owner":"schedule","revision":revision,"day":day,"from":1,"until":20},
        }
    })
}

fn execute(input: &[String]) -> (Result<(), String>, Vec<Value>, u64) {
    let mut reader = Cursor::new(input.join("\n") + "\n");
    let mut tape = Vec::new();
    let result = stream::serve(&mut reader, &mut tape);
    let frames = std::str::from_utf8(&tape)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    (result, frames, reader.position())
}

#[test]
fn candidate_stops_after_queried_signed_pair_without_reading_the_unreached_reply() {
    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    let first = delivered(1, "normal-1", 80, 1, json!([]));
    let second = delivered(
        2,
        "normal-2",
        80,
        1,
        fixtures["rows"][0]["relays"]["normal-2"].clone(),
    );
    let prefix = [
        start("candidate").to_string(),
        first.to_string(),
        second.to_string(),
    ];
    let consumed = prefix.iter().map(|line| line.len() + 1).sum::<usize>();
    let run = |opaque: &str| {
        let mut lines = prefix.to_vec();
        lines.push(opaque.into());
        let (result, frames, read) = execute(&lines);
        assert_eq!(result, Ok(()));
        assert_eq!(read as usize, consumed);
        assert_eq!(frames.len(), 3);
        assert_eq!(frames[0]["route"], "normal-1");
        assert_eq!(frames[1]["route"], "normal-2");
        assert_eq!(frames[2]["type"], "finished");
        assert_eq!(frames[2]["source"]["day"], 80);
        assert_eq!(frames[2]["relied_on_proof"], true);
        assert_eq!(frames[2]["checks"].as_array().unwrap().len(), 2);
        frames
    };
    assert_eq!(
        run("PRIVATE MALFORMED"),
        run(&delivered(3, "normal-3", 81, 2, json!([])).to_string())
    );
}

#[test]
fn comparator_reports_dispatch_before_reached_reply_errors_and_uses_valid_newer_data() {
    let mut lines = vec![
        start("schedule_broadcast").to_string(),
        delivered(1, "normal-1", 80, 1, json!([])).to_string(),
        delivered(2, "normal-2", 80, 1, json!([])).to_string(),
        "malformed evidence only on route three".into(),
    ];
    let (result, frames, _) = execute(&lines);
    assert!(result.unwrap_err().contains("invalid reply"));
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[2]["route"], "normal-3");
    lines[3] = delivered(3, "normal-3", 81, 2, json!([])).to_string();
    lines.push(delivered(4, "normal-4", 80, 1, json!([])).to_string());
    let (result, frames, _) = execute(&lines);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 5);
    assert_eq!(frames[4]["source"]["day"], 81);
    assert_eq!(frames[4]["relied_on_proof"], false);
}

#[test]
fn proves_the_directory_and_each_requested_response_are_distinct_boundaries() {
    let mut tainted = start("candidate");
    tainted["directory"]["routes"][2]["receipt"] = json!({"day":81});
    let (result, frames, _) = execute(&[tainted.to_string()]);
    assert!(result.unwrap_err().contains("invalid start"));
    assert!(frames.is_empty());

    let directory = start("candidate").to_string();
    for reply in [
        delivered(7, "normal-1", 80, 1, json!([])),
        delivered(1, "normal-2", 80, 1, json!([])),
    ] {
        let (result, frames, _) = execute(&[directory.clone(), reply.to_string()]);
        assert!(result.unwrap_err().contains("pending dispatch"));
        assert_eq!(frames.len(), 1);
    }
    let (result, frames, _) = execute(&[directory]);
    assert!(result.unwrap_err().contains("missing reply"));
    assert_eq!(frames.len(), 1);

    let mut denied = start("candidate");
    denied["directory"]["action"]["granted"] = false.into();
    let bytes = denied.to_string().len() + 1;
    let (result, frames, read) = execute(&[denied.to_string(), "not a response".into()]);
    assert_eq!(result, Ok(()));
    assert_eq!(read as usize, bytes);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0]["grant"], "refused");
}

#[test]
fn a_complete_empty_read_and_an_unavailable_route_are_not_equivalent() {
    let mut lines = vec![start("candidate").to_string()];
    for (index, route) in ["normal-1", "normal-2", "normal-3", "normal-4"]
        .into_iter()
        .enumerate()
    {
        lines.push(json!({
            "sequence":index+1,"route":route,"response":{"status":"delivered","receipt":null,"attachments":[]}
        }).to_string());
    }
    let (result, frames, _) = execute(&lines);
    assert_eq!(result, Ok(()));
    assert_eq!(frames[4]["source"]["day"], 80);
    lines[2] =
        json!({"sequence":2,"route":"normal-2","response":{"status":"unavailable"}}).to_string();
    let (result, frames, _) = execute(&lines);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 5);
    assert_eq!(frames[4]["source"]["disposition"], "abstain_missing");
    assert_eq!(frames[4]["unavailable"], json!(["normal-2"]));
}

#[test]
fn a_delivered_reply_requires_an_explicit_nullable_receipt() {
    let mut lines = vec![start("candidate").to_string()];
    for (index, route) in ["normal-1", "normal-2", "normal-3", "normal-4"]
        .into_iter()
        .enumerate()
    {
        lines.push(json!({
            "sequence":index+1,"route":route,"response":{"status":"delivered","receipt":null,"attachments":[]}
        }).to_string());
    }
    let (result, frames, _) = execute(&lines);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.last().unwrap()["source"]["day"], 80);

    let mut reply: Value = serde_json::from_str(&lines[1]).unwrap();
    reply["response"].as_object_mut().unwrap().remove("receipt");
    lines[1] = reply.to_string();
    let (result, frames, _) = execute(&lines);
    assert_eq!(result, Err("invalid reply frame".into()));
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0]["type"], "dispatch");
    assert_eq!(frames[0]["route"], "normal-1");
}

fn preload_world() -> (Value, Value, Value) {
    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    (
        start("candidate")["directory"].clone(),
        fixtures["rows"][0]["relays"]["normal-2"].clone(),
        fixtures["rows"][1]["relays"]["normal-1"].clone(),
    )
}

fn run_preloaded(
    arm: &str,
    directory: &Value,
    proof: &Value,
    proof_pin: Option<&str>,
    replies: &[Value],
) -> (Result<(), String>, Vec<Value>) {
    let directory = directory.to_string();
    let preload = proof.to_string();
    let start = json!({
        "schema": stream::PRELOADED_SCHEMA, "directory_json": directory,
        "trust_json": TRUST, "preloaded_json": preload,
    });
    let mut input = Cursor::new(
        std::iter::once(&start)
            .chain(replies)
            .map(|frame| frame.to_string() + "\n")
            .collect::<String>(),
    );
    let mut out = Vec::new();
    let result = stream::serve_preloaded(
        &mut input,
        &mut out,
        arm,
        &signed::digest_hex(directory.as_bytes()),
        &signed::digest_hex(TRUST.as_bytes()),
        proof_pin.unwrap_or(&signed::digest_hex(preload.as_bytes())),
    );
    let frames = String::from_utf8(out)
        .unwrap()
        .lines()
        .map(|frame| serde_json::from_str(frame).unwrap())
        .collect();
    (result, frames)
}

#[test]
fn preloaded_proof_avoids_dispatch_only_for_the_candidate() {
    let (directory, proof, _) = preload_world();
    let (result, frames) = run_preloaded("candidate", &directory, &proof, None, &[]);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 1);
    assert_eq!(
        frames[0]["source"],
        json!({"disposition":"select","day":80})
    );
    assert_eq!(frames[0]["attempts"], json!([]));
    assert_eq!(frames[0]["relied_on_proof"], true);
    assert_eq!(frames[0]["preloaded_checks"].as_array().unwrap().len(), 2);

    let replies: Vec<_> = (1..=4)
        .map(|index| delivered(index, &format!("normal-{index}"), 80, 1, json!([])))
        .collect();
    let (result, frames) = run_preloaded("schedule_broadcast", &directory, &proof, None, &replies);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 5);
    assert_eq!(frames[4]["source"]["day"], 80);
    assert_eq!(frames[4]["relied_on_proof"], false);
}

#[test]
fn preloaded_fallback_preserves_newer_truth_and_authority() {
    let (mut directory, valid, foreign) = preload_world();
    let replies: Vec<_> = (1..=4)
        .map(|index| {
            let (day, revision) = if index == 4 { (81, 2) } else { (80, 1) };
            delivered(index, &format!("normal-{index}"), day, revision, json!([]))
        })
        .collect();
    for rejected in [json!([]), json!([valid[0], valid[0]]), foreign] {
        let (result, frames) = run_preloaded("candidate", &directory, &rejected, None, &replies);
        assert_eq!(result, Ok(()));
        assert_eq!(frames.len(), 5);
        assert_eq!(frames[4]["source"]["day"], 81);
        assert_eq!(frames[4]["relied_on_proof"], false);
    }

    let (result, frames) = run_preloaded("candidate", &directory, &valid, Some("wrong-pin"), &[]);
    assert_eq!(
        result,
        Err("preloaded proof does not match the launcher pin".into())
    );
    assert!(frames.is_empty());

    directory["action"]["epoch"] = json!(3);
    let (result, frames) = run_preloaded("candidate", &directory, &valid, None, &[]);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 1);
    assert_ne!(frames[0]["grant"], "granted");
    assert_eq!(frames[0]["relied_on_proof"], false);
    assert_eq!(frames[0]["preloaded_checks"], json!([]));
}

#[test]
fn preloaded_proof_cannot_hide_an_advisory_or_outlive_the_snapshot() {
    let (directory, proof, _) = preload_world();
    let mut ordinary: Vec<_> = (1..=4)
        .map(|index| delivered(index, &format!("normal-{index}"), 80, 1, json!([])))
        .collect();
    ordinary[3] = delivered(4, "normal-4", 81, 2, json!([]));
    let mut expired = directory.clone();
    expired["tick"] = json!(directory["tick"].as_u64().unwrap() + 1);
    let (result, frames) = run_preloaded("candidate", &expired, &proof, None, &ordinary);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 5);
    assert_eq!(frames[4]["source"]["day"], 81);
    assert_eq!(frames[4]["preloaded_checks"], json!([]));

    let mut advisory = directory;
    advisory["routes"].as_array_mut().unwrap().push(json!({
        "id":"actual-advisory", "scope":"advisory", "granted":true,
        "reachable":true, "relevant_advisory":true,
    }));
    ordinary[3] = delivered(4, "normal-4", 80, 1, json!([]));
    ordinary.push(delivered(5, "actual-advisory", 81, 2, json!([])));
    let (result, frames) = run_preloaded("candidate", &advisory, &proof, None, &ordinary);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 6);
    assert_eq!(frames[5]["source"]["day"], 81);
    assert_eq!(frames[5]["preloaded_checks"], json!([]));
}

#[test]
fn preloaded_and_live_signatures_share_a_distinct_witness_quorum() {
    let (directory, proof, _) = preload_world();
    let first = delivered(1, "normal-1", 80, 1, json!([proof[0]]));
    let second = delivered(2, "normal-2", 80, 1, json!([proof[1]]));
    let (result, frames) = run_preloaded(
        "candidate",
        &directory,
        &json!([proof[0]]),
        None,
        &[first, second],
    );
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[2]["source"]["day"], 80);
    assert_eq!(frames[2]["relied_on_proof"], true);
}

#[test]
fn external_pins_bind_arm_directory_and_trust_before_any_dispatch() {
    let legacy = start("candidate");
    let directory = legacy["directory"].to_string();
    let directory_pin = signed::digest_hex(directory.as_bytes());
    let trust_pin = signed::digest_hex(TRUST.as_bytes());
    let pinned = json!({
        "schema":stream::PINNED_SCHEMA,"directory_json":directory,"trust_json":TRUST
    });
    let run = |frame: &Value, arm: &str, replies: &[Value]| {
        let lines = std::iter::once(frame)
            .chain(replies)
            .map(|item| item.to_string() + "\n")
            .collect::<String>();
        let mut reader = Cursor::new(lines);
        let mut output = Vec::new();
        let result =
            stream::serve_pinned(&mut reader, &mut output, arm, &directory_pin, &trust_pin);
        let frames = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .collect::<Vec<_>>();
        (result, frames)
    };

    let mut changed = pinned.clone();
    let mut visibility = legacy["directory"].clone();
    visibility["routes"][2]["reachable"] = false.into();
    changed["directory_json"] = visibility.to_string().into();
    let (result, frames) = run(&changed, "schedule_broadcast", &[]);
    assert_eq!(
        result,
        Err("public directory does not match the launcher pin".into())
    );
    assert!(frames.is_empty());

    let mut replaced = pinned.clone();
    replaced["trust_json"] = format!("{TRUST}\n").into();
    let (result, frames) = run(&replaced, "candidate", &[]);
    assert_eq!(
        result,
        Err("coverage trust manifest does not match its pinned SHA-256".into())
    );
    assert!(frames.is_empty());

    for (field, claimed) in [("arm", "candidate"), ("trust_sha256", &trust_pin)] {
        let mut forged = pinned.clone();
        forged[field] = claimed.into();
        let (result, frames) = run(&forged, "schedule_broadcast", &[]);
        assert_eq!(result, Err("invalid pinned start frame".into()));
        assert!(frames.is_empty());
    }
    let (result, frames) = run(&pinned, "nobody", &[]);
    assert_eq!(result, Err("invalid launcher arm".into()));
    assert!(frames.is_empty());

    let fixtures: Value = serde_json::from_str(FIXTURES).unwrap();
    let mut replies = vec![
        delivered(1, "normal-1", 80, 1, json!([])),
        delivered(
            2,
            "normal-2",
            80,
            1,
            fixtures["rows"][0]["relays"]["normal-2"].clone(),
        ),
        delivered(3, "normal-3", 81, 2, json!([])),
        delivered(4, "normal-4", 80, 1, json!([])),
    ];
    let (result, frames) = run(&pinned, "candidate", &replies);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[2]["source"]["day"], 80);

    let (result, frames) = run(&pinned, "schedule_broadcast", &replies);
    assert_eq!(result, Ok(()));
    assert_eq!(frames.len(), 5);
    assert_eq!(frames[4]["source"]["day"], 81);
    let (unversioned, ablated) = run(&pinned, "unversioned_schedule", &replies);
    assert_eq!(unversioned, Ok(()));
    assert_eq!(&ablated[..4], &frames[..4]);
    assert_eq!(ablated[4]["source"]["day"], 80);
    replies[2] = json!({"sequence":3,"route":"normal-3","response":{"status":"unavailable"}});
    let (result, frames) = run(&pinned, "schedule_broadcast", &replies);
    assert_eq!(result, Ok(()));
    assert_eq!(frames[2]["route"], "normal-3");
    assert_eq!(frames[4]["source"]["disposition"], "abstain_missing");
    assert_eq!(frames[4]["unavailable"], json!(["normal-3"]));
    let (unversioned, ablated) = run(&pinned, "unversioned_schedule", &replies);
    assert_eq!(unversioned, Ok(()));
    assert_eq!(ablated, frames);
}

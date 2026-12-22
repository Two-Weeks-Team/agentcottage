#![cfg(unix)]
#[path = "support/team_client.rs"]
mod team_client;
use agent_collaboration_baseline::AppointmentFence;
use serde_json::json;
use std::{
    io::Write,
    process::{Command, Stdio},
};
use team_client::*;
#[test]
fn local_bridge() {
    let client = Client::new();
    let inspect = msg("inspect", "i");
    let prepare = msg("prepare", "p");
    let replies = client.run(
        &[client.frame(1, &inspect), client.frame(2, &prepare)],
        &[inspect.clone(), prepare.clone()],
    );
    assert_eq!(
        replies.len(),
        2,
        "the dedicated bridge must answer both lines"
    );
    assert_eq!(replies[0]["status"], "inspected");
    assert_eq!(replies[1]["status"], "awaiting_decision");
    for (key, value) in [
        ("device_id", json!("other")),
        ("actor_id", json!("worker")),
        ("revision", json!(1)),
        ("assignment_epoch", json!(2)),
        ("expires_at", json!("2026-12-22T00:00:00Z")),
    ] {
        let mut bad = msg("prepare", "bad");
        bad[key] = value;
        assert_eq!(client.single(&bad)["status"], "denied", "{key}");
    }
    let mut mismatch = client.frame(1, &prepare);
    mismatch["session_id"] = json!("other");
    assert_eq!(client.run(&[mismatch], &[prepare])[0]["status"], "denied");
    assert_eq!(client.count("team_requests"), 2);
    client.no_effect();
}

#[test]
fn require_distinct_parent_pipe_and_exact_frame() {
    let mut c = Client::new();
    let e = msg("prepare", "p");
    for script in [
        r#"exec 3<&-; exec "$1" bridge --stdio"#,
        r#"exec 3<&0; exec "$1" bridge --stdio"#,
    ] {
        let mut child = Command::new("/bin/sh")
            .current_dir(c.dir.path())
            .args([
                "-c",
                script,
                "test",
                env!("CARGO_BIN_EXE_agent-collaboration-baseline"),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = writeln!(
            child.stdin.take().unwrap(),
            "{}\n{}\n{}",
            c.session,
            c.frame(1, &e),
            e
        );
        let output = child.wait_with_output().unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
    assert!(c.run(&[], std::slice::from_ref(&e)).is_empty());
    let mut other = c.frame(1, &e);
    other["expected"]["operation_id"] = json!("other");
    for frame in [c.frame(2, &e), other] {
        let out = c.run(&[frame, c.frame(2, &e)], &[e.clone(), e.clone()]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["status"], "denied");
    }
    c.session["paired"] = json!(false);
    assert!(c.run(&[c.frame(1, &e)], &[e]).is_empty());
    assert_eq!(c.count("team_requests"), 0);
    c.no_effect();
}

#[test]
fn live_assignment_and_real_owner_required_even_on_replay() {
    let mut c = Client::new();
    let prepare = msg("prepare", "p");
    let trusted = c.session.clone();
    for (key, val) in [
        ("appointment_id", json!("assign-researcher")),
        ("physical_id", json!("other")),
        ("valid_until", json!(13)),
        ("machine", json!("other")),
    ] {
        c.session = trusted.clone();
        c.session[key] = val;
        assert_eq!(c.single(&prepare)["status"], "denied");
    }
    c.session = trusted.clone();
    c.session["actor_id"] = json!("worker");
    let mut fake = prepare.clone();
    fake["actor_id"] = json!("worker");
    assert_eq!(c.single(&fake)["status"], "denied");
    c.session = trusted.clone();
    assert_eq!(c.single(&prepare)["status"], "awaiting_decision");
    c.session["session_id"] = json!("other");
    assert_eq!(c.single(&prepare)["status"], "denied");
    c.session = trusted;
    c.db.fence_appointment(
        &caller("viewer"),
        "assign-executor",
        AppointmentFence::Suspend,
        13,
    )
    .unwrap();
    assert_eq!(c.single(&prepare)["status"], "denied");
    let mut read = msg("inspect", "reader");
    read["role_id"] = json!("researcher");
    read["operation_id"] = json!("read-only");
    c.session["role_id"] = json!("researcher");
    c.session["appointment_id"] = json!("assign-researcher");
    assert_eq!(c.single(&read)["status"], "inspected");
    c.db.fence_appointment(
        &caller("viewer"),
        "assign-researcher",
        AppointmentFence::Offboard,
        13,
    )
    .unwrap();
    assert_eq!(c.single(&read)["status"], "denied");
    assert_eq!(c.count("team_requests"), 2);
    c.no_effect();
}

#[test]
fn decision_is_not_a_start_and_cannot_migrate_or_revive() {
    let mut c = Client::new();
    let mac = c.session.clone();
    let prepare = msg("prepare", "p");
    assert_eq!(c.single(&prepare)["status"], "awaiting_decision");
    let mut decision = msg("decide", "d");
    decision["decision"] = json!("approve");
    decision["device_id"] = json!("phone");
    c.session["device_id"] = json!("phone");
    c.session["session_id"] = json!("phone-session");
    let phone = c.session.clone();
    assert_eq!(c.single(&decision)["status"], "pending_undo");
    c.session["session_id"] = json!("reconnected");
    assert_eq!(c.single(&decision)["status"], "denied");
    c.session["device_id"] = json!("other");
    let mut replacement = decision.clone();
    replacement["request_id"] = json!("new");
    replacement["device_id"] = json!("other");
    assert_eq!(c.single(&replacement)["status"], "denied");
    c.session = mac.clone();
    assert_eq!(c.single(&msg("status", "s"))["status"], "pending_undo");
    c.session = phone;
    let mut revoke = decision.clone();
    revoke["request_id"] = json!("revoke");
    revoke["decision"] = json!("revoke");
    assert_eq!(c.single(&revoke)["status"], "cancelled");
    let replay = c.single(&decision);
    assert_eq!(replay["status"], "cancelled");
    assert_eq!(replay["replay"], true);
    decision["request_id"] = json!("later");
    assert_eq!(c.single(&decision)["status"], "denied");
    c.session = mac;
    assert_eq!(c.single(&prepare)["status"], "cancelled");
    c.no_effect();
}

#[test]
fn missing_source_is_held_and_never_falls_back() {
    let c = Client::new();
    let e = msg("prepare", "p");
    let mut frame = c.frame(1, &e);
    frame["now"] = json!(210);
    assert_eq!(c.run(&[frame], &[e])[0]["status"], "held");
    assert_eq!(c.count("team_requests"), 0);
    c.no_effect();
}

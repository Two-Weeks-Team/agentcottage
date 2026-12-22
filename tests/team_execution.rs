#![cfg(unix)]
#[path = "support/team_client.rs"]
mod team_client;
use agent_collaboration_baseline::*;
use serde_json::{Value, json};
use std::{
    fs,
    sync::{Arc, Barrier},
    thread,
};
use team_client::*;

fn enrolled() -> Client {
    let mut c = Client::new();
    let window = Window {
        from: 10,
        until: 300,
    };
    c.db.grant_appointment_start(
        &caller("viewer"),
        "assign-executor",
        &CaseStartGrant {
            id: "grant".into(),
            principal: "worker".into(),
            case_id: "due-01".into(),
            window,
        },
        11,
    )
    .unwrap();
    c.db.register_route(
        &caller("worker"),
        &FixtureRoute {
            id: "fixture".into(),
            profile: "team".into(),
            target: NativeTarget {
                device: "mac-a".into(),
                provider: "team.v1".into(),
                session: "assign-executor".into(),
                physical_id: "workspace".into(),
            },
            access: RouteAccess::Execute,
            window,
        },
    )
    .unwrap();
    c
}
fn pending(c: &mut Client) -> Value {
    assert_eq!(
        c.single(&msg("prepare", "p"))["status"],
        "awaiting_decision"
    );
    c.session["session_id"] = json!("phone-session");
    c.session["device_id"] = json!("phone");
    let mut decision = msg("decide", "d");
    decision["decision"] = json!("approve");
    decision["device_id"] = json!("phone");
    assert_eq!(c.single(&decision)["status"], "pending_undo");
    c.no_effect();
    decision
}
fn confirm(c: &Client, e: &Value, now: i64) -> Value {
    let mut f = c.frame(1, e);
    f["now"] = json!(now);
    f["utc"] = json!(format!("2026-12-22T00:00:{:02}Z", now - 13));
    f["confirmation"] = json!({"decision_id":e["request_id"],"session_id":c.session["session_id"],"confirmed_at":now,"valid":true});
    f
}
fn send(c: &Client, e: &Value, f: &Value) -> Value {
    c.run(std::slice::from_ref(f), std::slice::from_ref(e))
        .pop()
        .unwrap_or(Value::Null)
}

#[test]
fn one_write() {
    let mut c = enrolled();
    let e = pending(&mut c);
    let f = confirm(&c, &e, 23);
    let gate = Arc::new(Barrier::new(2));
    let results = thread::scope(|s| {
        let call = || {
            let gate = gate.clone();
            let (dir, session, e, f) = (c.dir.path(), &c.session, &e, &f);
            s.spawn(move || {
                gate.wait();
                run_at(
                    dir,
                    session,
                    std::slice::from_ref(f),
                    std::slice::from_ref(e),
                )
                .pop()
                .unwrap_or(Value::Null)
            })
        };
        let pair = [call(), call()];
        pair.map(|t| t.join().unwrap())
    });
    let doc = c.dir.path().join("schedule.md");
    assert_eq!(
        fs::read(&doc).unwrap(),
        b"Deadline 2026-12-27",
        "two confirmations must produce exactly one update"
    );
    let receipt = json!({"execution_id":"team:op-1","started_at":23});
    for r in results {
        assert_eq!(r["start"], receipt);
    }
    assert_eq!(send(&c, &e, &f)["start"], receipt);
    let mut changed = e.clone();
    changed["draft_digest"] = json!("0".repeat(64));
    assert_eq!(
        send(&c, &changed, &confirm(&c, &changed, 23))["status"],
        "denied"
    );
    for name in [
        "case_approvals",
        "execution_outbox",
        "claims",
        "team_writes",
    ] {
        assert_eq!(c.count(name), 1, "{name}");
    }
    assert_eq!(c.count("cost_receipts"), 0);
    assert_eq!(c.count("effect_receipts"), 0);
}

#[test]
fn proof_window_and_severed_decision() {
    for (at, valid, status) in [
        (22, true, "held"),
        (23, false, "cancelled"),
        (29, true, "cancelled"),
        (28, true, "verifying"),
    ] {
        let mut c = enrolled();
        let d = pending(&mut c);
        let mut f = confirm(&c, &d, at);
        f["confirmation"]["valid"] = json!(valid);
        assert_eq!(send(&c, &d, &f)["status"], status);
        if status != "verifying" {
            c.no_effect();
        }
        if status == "cancelled" {
            assert_eq!(send(&c, &d, &confirm(&c, &d, at))["status"], "denied");
            c.no_effect();
        }
    }
    let mut c = enrolled();
    let d = pending(&mut c);
    let mut f = confirm(&c, &d, 23);
    f["confirmation"]["session_id"] = json!("new-session");
    assert_eq!(send(&c, &d, &f)["status"], "denied");
    f = confirm(&c, &d, 23);
    f["confirmation"]["confirmed_at"] = json!(22);
    assert_eq!(send(&c, &d, &f)["status"], "held");
    c.session["session_id"] = json!("new-session");
    assert_eq!(send(&c, &d, &confirm(&c, &d, 23))["status"], "denied");
    c.no_effect();
}

#[test]
fn changed_grant_or_appointment_cannot_inherit_preparation() {
    for which in ["grant", "executor", "observer"] {
        let mut c = enrolled();
        let mac = c.session.clone();
        let d = pending(&mut c);
        if which == "grant" {
            c.db.revoke_case_start(&caller("viewer"), "grant").unwrap();
            c.db.grant_appointment_start(
                &caller("viewer"),
                "assign-executor",
                &CaseStartGrant {
                    id: "grant2".into(),
                    principal: "worker".into(),
                    case_id: "due-01".into(),
                    window: Window {
                        from: 15,
                        until: 300,
                    },
                },
                15,
            )
            .unwrap();
        } else {
            c.db.fence_appointment(
                &caller("viewer"),
                &format!("assign-{which}"),
                AppointmentFence::Offboard,
                15,
            )
            .unwrap();
        }
        let response = send(&c, &d, &confirm(&c, &d, 23));
        assert_eq!(response["status"], "denied", "{which}");
        c.session = mac;
        let retry = msg("prepare", "p");
        let mut frame = c.frame(1, &retry);
        frame["now"] = json!(24);
        assert_eq!(send(&c, &retry, &frame)["status"], "denied", "{which}");
        c.no_effect();
    }
}

#[test]
fn reject_replaced_file_links_aliases_and_content_changes() {
    use std::os::unix::fs::symlink;
    for which in ["symlink", "hardlink", "case", "replacement", "edited"] {
        let mut c = enrolled();
        let d = pending(&mut c);
        let file = c.dir.path().join("schedule.md");
        let other = c.dir.path().join("original");
        match which {
            "symlink" => {
                fs::rename(&file, &other).unwrap();
                symlink(&other, &file).unwrap();
            }
            "hardlink" => fs::hard_link(&file, &other).unwrap(),
            "case" => fs::rename(&file, c.dir.path().join("SCHEDULE.md")).unwrap(),
            "replacement" => {
                fs::rename(&file, &other).unwrap();
                fs::copy(&other, &file).unwrap();
            }
            "edited" => fs::write(&file, b"Deadline 2026-12-26").unwrap(),
            _ => unreachable!(),
        }
        let out = send(&c, &d, &confirm(&c, &d, 23));
        assert_eq!(out["status"], "denied", "{which}");
        if other.exists() {
            assert_eq!(fs::read(&other).unwrap(), b"Deadline 2026-12-22");
        }
        assert_eq!(c.count("execution_outbox"), 0);
        assert_eq!(c.count("claims"), 0);
    }
}

#[test]
fn failed_start_rolls_back_and_lost_publish_never_reissues() {
    for stage in ["insert", "update"] {
        let mut c = enrolled();
        let d = pending(&mut c);
        let db = rusqlite::Connection::open(c.dir.path().join("team.sqlite3")).unwrap();
        db.execute_batch(&format!("CREATE TRIGGER synthetic BEFORE {stage} ON team_writes BEGIN SELECT RAISE(ABORT,'test fault'); END")).unwrap();
        let reply = send(&c, &d, &confirm(&c, &d, 23));
        db.execute_batch("DROP TRIGGER synthetic").unwrap();
        if stage == "insert" {
            assert_eq!(reply["status"], "held");
            c.no_effect();
        } else {
            assert_eq!(reply["status"], "unknown");
            assert_eq!(send(&c, &d, &confirm(&c, &d, 24))["start"], reply["start"]);
            assert_eq!(
                fs::read(c.dir.path().join("schedule.md")).unwrap(),
                b"Deadline 2026-12-22"
            );
            assert_eq!(c.count("execution_outbox"), 1);
            assert_eq!(c.count("claims"), 1);
            assert_eq!(c.count("effect_receipts"), 0);
        }
    }
}

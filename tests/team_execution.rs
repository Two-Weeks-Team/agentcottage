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

fn readback_frame(c: &Client, with_observer: bool) -> (Value, Value) {
    let mut e = msg("status", "status");
    e["device_id"] = c.session["device_id"].clone();
    let mut f = c.frame(1, &e);
    f["now"] = json!(24);
    f["utc"] = json!("2026-12-22T00:00:11Z");
    if with_observer {
        f["observer"] = json!({"actor_id":"audit","session_id":"reader","appointment_id":"assign-observer","assignment_epoch":1,"device_id":"mac-a","physical_id":"workspace","valid_until":300});
    }
    (e, f)
}

fn status(c: &Client, with_observer: bool) -> Value {
    let (e, f) = readback_frame(c, with_observer);
    send(c, &e, &f)
}

fn conflict(c: &mut Client) {
    conflict_at(c, 18)
}
fn conflict_at(c: &mut Client, when: i64) {
    let src = caller("source");
    let other = SourceObservation {
        document: "deadline".into(),
        revision: 2,
        observed_at: when,
        effective: Window {
            from: 1,
            until: 500,
        },
        body: "2026-12-28".into(),
    };
    c.db.record_source(&src, &other).unwrap();
    c.db.share_project_source(
        &src,
        &ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki: WikiScope {
                owner: "source".into(),
                document: "deadline".into(),
                case_id: "due-01".into(),
                purpose: "plan".into(),
            },
        },
        MemoryKind::Shared,
        &other,
        when,
    )
    .unwrap();
}

// The client closes its receiving end, so no response can reach it.
fn lose_reply(c: &Client, e: &Value, frame: &Value) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut child = Command::new("/bin/sh")
        .current_dir(c.dir.path())
        .args([
            "-c",
            r#"exec 3<&0; printf '%s\n' "$2" | "$1" bridge --stdio"#,
            "test",
            env!("CARGO_BIN_EXE_agent-collaboration-baseline"),
        ])
        .arg(e.to_string())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    writeln!(child.stdin.take().unwrap(), "{}\n{}", c.session, frame).unwrap();
    assert!(!child.wait().unwrap().success());
}

#[test]
fn independent_readback() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../fixtures/team-faults.json")).unwrap();
    assert_eq!(cases.len(), 12);
    let mut seen = std::collections::HashSet::new();
    for spec in &cases {
        let id = spec["case"].as_str().unwrap();
        assert!(seen.insert(id));
        let mut c = enrolled();
        let mac = c.session.clone();
        let target = c.dir.path().join("schedule.md");
        let reply = if id == "reject" {
            c.single(&msg("prepare", "p"));
            let mut e = msg("decide", "d");
            e["decision"] = json!("reject");
            c.single(&e)
        } else {
            let mut e = pending(&mut c);
            match id {
                "normal" | "duplicate" | "no_observer" | "response_lost" => {
                    let f = confirm(&c, &e, 23);
                    if id == "response_lost" {
                        lose_reply(&c, &e, &f);
                    } else {
                        assert_eq!(send(&c, &e, &f)["status"], "verifying");
                        if id == "duplicate" {
                            assert_eq!(send(&c, &e, &f)["status"], "unknown");
                        }
                    }
                    c.session = mac;
                    assert_eq!(status(&c, false)["status"], "unknown");
                    assert_eq!(c.count("effect_receipts"), 0);
                    if id == "no_observer" {
                        c.db.fence_appointment(
                            &caller("viewer"),
                            "assign-observer",
                            AppointmentFence::Offboard,
                            24,
                        )
                        .unwrap();
                        let mut retry = msg("prepare", "new-key");
                        retry["operation_id"] = json!("other-op");
                        let mut frame = c.frame(1, &retry);
                        frame["now"] = json!(24);
                        assert_ne!(send(&c, &retry, &frame)["status"], "awaiting_decision");
                        let held =
                            c.db.execution_status(&caller("viewer"), "team:op-1")
                                .unwrap();
                        assert_eq!(held.target, TargetSettlement::InFlight);
                        assert_eq!(c.count("claims"), 1);
                        status(&c, false)
                    } else {
                        let confirmed = status(&c, true);
                        assert_eq!(confirmed["status"], "verified", "{id} independent observer");
                        let again = status(&c, false);
                        assert_eq!(again["start"], confirmed["start"]);
                        assert_eq!(again["effect"], confirmed["effect"]);
                        assert_eq!(again["effect"]["observer"], "audit");
                        again
                    }
                }
                "revoke" => {
                    let mut revoke = e.clone();
                    revoke["request_id"] = json!("rev");
                    revoke["decision"] = json!("revoke");
                    let reply = c.single(&revoke);
                    assert_eq!(send(&c, &e, &confirm(&c, &e, 23))["status"], "denied");
                    reply
                }
                "old_revision" | "expired" | "changed_target" | "other_device"
                | "revoked_grant" | "source_conflict" => {
                    match id {
                        "old_revision" => e["revision"] = json!(1),
                        "expired" => c.session["valid_until"] = json!(23),
                        "changed_target" => fs::write(&target, b"Deadline 2026-12-23").unwrap(),
                        "other_device" => {
                            c.session["device_id"] = json!("phone2");
                            e["device_id"] = json!("phone2");
                        }
                        "revoked_grant" => {
                            c.db.revoke_case_start(&caller("viewer"), "grant").unwrap()
                        }
                        "source_conflict" => conflict(&mut c),
                        _ => unreachable!(),
                    }
                    send(&c, &e, &confirm(&c, &e, 23))
                }
                _ => panic!("unknown case {id}"),
            }
        };
        assert_eq!(reply["status"], spec["status"], "{id}");
        let effects = spec["effects"].as_i64().unwrap();
        assert_eq!(c.count("team_writes"), effects);
        assert_eq!(c.count("execution_outbox"), effects);
        assert_eq!(c.count("cost_receipts"), 0);
        assert_eq!(
            c.count("effect_receipts"),
            i64::from(spec["status"] == "verified")
        );
        let expected = match (effects, id) {
            (1, _) => b"Deadline 2026-12-27",
            (0, "changed_target") => b"Deadline 2026-12-23",
            _ => b"Deadline 2026-12-22",
        };
        assert_eq!(fs::read(&target).unwrap(), expected);
        println!("{id} {} effects={effects}", reply["status"]);
    }
}

fn published() -> Client {
    let mut c = enrolled();
    let mac = c.session.clone();
    let d = pending(&mut c);
    assert_eq!(send(&c, &d, &confirm(&c, &d, 23))["status"], "verifying");
    c.session = mac;
    c
}

#[test]
fn readback_needs_this_write_and_a_fresh_descriptor() {
    use rustix::fs::{XattrFlags, fsetxattr};
    for fault in ["marker", "copy", "rewrite", "missing", "alias", "modified"] {
        let mut c = published();
        let target = c.dir.path().join("schedule.md");
        let alt = c.dir.path().join("other");
        let bytes = b"Deadline 2026-12-27";
        match fault {
            "marker" => fsetxattr(
                fs::File::open(&target).unwrap(),
                "user.agentcottage.operation",
                b"op-2",
                XattrFlags::REPLACE,
            )
            .unwrap(),
            "copy" => {
                fs::rename(&target, &alt).unwrap();
                fs::copy(&alt, &target).unwrap();
                fsetxattr(
                    fs::File::open(&target).unwrap(),
                    "user.agentcottage.operation",
                    b"op-1",
                    XattrFlags::empty(),
                )
                .unwrap();
            }
            "rewrite" => fs::write(&target, bytes).unwrap(),
            "missing" => fs::remove_file(&target).unwrap(),
            "alias" => fs::hard_link(&target, &alt).unwrap(),
            "modified" => fs::write(&target, b"Deadline 2026-12-28").unwrap(),
            _ => unreachable!(),
        }
        assert_eq!(status(&c, true)["status"], "unknown", "{fault}");
        let obs = EffectObservation {
            execution_id: "team:op-1".into(),
            device: "mac-a".into(),
            physical_id: "workspace".into(),
            target: TargetSnapshot {
                id: "schedule.md".into(),
                digest: sha256(bytes),
            },
        };
        let audit = caller("audit");
        assert!(matches!(
            c.db.observe_execution_effect(&audit, &obs, 25),
            Err(Error::EffectMismatch)
        ));
        let absence = ExecutionEffectReport {
            id: "absent".into(),
            execution_id: obs.execution_id,
            device: obs.device,
            physical_id: obs.physical_id,
            target_id: obs.target.id,
            finding: EffectFinding::AuthoritativeAbsence("missing".into()),
        };
        assert!(matches!(
            c.db.record_execution_effect_report(&audit, &absence, 25),
            Err(Error::InvalidEffectReport)
        ));
        assert_eq!(status(&c, false)["status"], "unknown");
        assert_eq!(c.count("effect_receipts"), 0);
        assert_eq!(
            c.db.execution_status(&caller("viewer"), "team:op-1")
                .unwrap()
                .target,
            TargetSettlement::InFlight
        );
    }
}

#[test]
fn readback_requires_live_independent_session_and_specific_reassignment() {
    let mut c = published();
    let (e, mut f) = readback_frame(&c, true);
    for (field, value) in [
        ("actor_id", json!("worker")),
        ("actor_id", json!("viewer")),
        ("appointment_id", json!("assign-executor")),
        ("valid_until", json!(24)),
        ("session_id", json!("session-a")),
        ("session_id", json!("phone-session")),
        ("assignment_epoch", json!(2)),
        ("physical_id", json!("other")),
        ("device_id", json!("phone")),
    ] {
        let mut bad = f.clone();
        bad["observer"][field] = value;
        assert_eq!(send(&c, &e, &bad)["status"], "denied", "{field}");
        assert_eq!(c.count("effect_receipts"), 0);
    }
    let owner = caller("viewer");
    c.db.fence_appointment(&owner, "assign-observer", AppointmentFence::Offboard, 24)
        .unwrap();
    assert_eq!(send(&c, &e, &f)["status"], "denied");
    let connection = VerifiedConnection::from_trusted_adapter(
        caller("other"),
        caller("link"),
        "mac-a",
        500,
        &["readback"],
    );
    let next =
        c.db.appoint_team(
            &owner,
            &AppointmentSpec {
                id: "next".into(),
                role_id: "observer".into(),
                principal: "other".into(),
                connector: "link".into(),
                window: Window {
                    from: 25,
                    until: 300,
                },
            },
            &connection,
            0,
            25,
        )
        .unwrap();
    f["now"] = json!(26);
    f["observer"]["session_id"] = json!("new-reader");
    f["observer"]["appointment_id"] = json!("next");
    f["observer"]["actor_id"] = json!("other");
    f["observer"]["assignment_epoch"] = json!(next.assignment_epoch().unwrap());
    assert_eq!(send(&c, &e, &f)["status"], "denied");
    c.db.authorize_execution_readback(&owner, "team:op-1", &next, 26)
        .unwrap();
    let verified = send(&c, &e, &f);
    assert_eq!(verified["status"], "verified");
    assert_eq!(verified["effect"]["observer"], "other");
    assert_eq!(verified["effect"]["observed_at"], 26);
    assert_eq!(c.count("team_writes"), 1);
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(c.count("cost_receipts"), 0);
}

#[test]
fn outstanding_claim_blocks_new_key_even_with_original_bytes_restored() {
    let mut c = published();
    let file = c.dir.path().join("schedule.md");
    fs::write(&file, b"Deadline 2026-12-22").unwrap();
    assert_eq!(status(&c, true)["status"], "unknown");
    let mut p = msg("prepare", "again");
    p["operation_id"] = json!("op-2");
    let mut f = c.frame(1, &p);
    f["now"] = json!(25);
    assert_eq!(send(&c, &p, &f)["status"], "awaiting_decision");
    c.session["session_id"] = json!("new-phone");
    c.session["device_id"] = json!("phone");
    let mut d = msg("decide", "again-d");
    d["operation_id"] = json!("op-2");
    d["device_id"] = json!("phone");
    d["decision"] = json!("approve");
    let mut f = c.frame(1, &d);
    f["now"] = json!(26);
    assert_eq!(send(&c, &d, &f)["status"], "pending_undo");
    assert_eq!(send(&c, &d, &confirm(&c, &d, 36))["status"], "denied");
    assert_eq!(fs::read(&file).unwrap(), b"Deadline 2026-12-22");
    for table in [
        "team_writes",
        "case_approvals",
        "execution_outbox",
        "claims",
    ] {
        assert_eq!(c.count(table), 1, "{table}");
    }
    assert_eq!(c.count("effect_receipts"), 0);
    assert_eq!(c.count("cost_receipts"), 0);
}

#[test]
fn readback_receipt_and_release_are_atomic() {
    let c = published();
    let raw = rusqlite::Connection::open(c.dir.path().join("team.sqlite3")).unwrap();
    raw.execute_batch("CREATE TRIGGER block_release BEFORE UPDATE OF execution_closed ON claims BEGIN SELECT RAISE(ABORT,'test fault'); END").unwrap();
    assert_eq!(status(&c, true)["status"], "held");
    assert_eq!(c.count("effect_receipts"), 0);
    assert_eq!(status(&c, false)["status"], "unknown");
    assert_eq!(
        c.db.execution_status(&caller("viewer"), "team:op-1")
            .unwrap()
            .target,
        TargetSettlement::InFlight
    );
    raw.execute_batch("DROP TRIGGER block_release").unwrap();
    let receipt = status(&c, true);
    assert_eq!(receipt["status"], "verified");
    assert_eq!(status(&c, true)["effect"], receipt["effect"]);
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(c.count("team_writes"), 1);
    assert_eq!(c.count("cost_receipts"), 0);
}

fn late_status(c: &Client, request: &str, observer: bool, tick: i64) -> (Value, Value) {
    let (mut e, mut f) = readback_frame(c, observer);
    e["request_id"] = json!(request);
    e["expires_at"] = json!("2026-12-29T00:00:00Z");
    f["expected"] = e.clone();
    f["now"] = json!(tick);
    f["utc"] = json!("2026-12-22T00:03:17Z");
    (e, f)
}

#[test]
fn recovery_status_after_source_staleness_or_conflict() {
    for stale in [true, false] {
        let mut c = published();
        if !stale {
            conflict_at(&mut c, 24);
        }
        let tick = if stale { 210 } else { 25 };
        let (e, f) = late_status(&c, "lost", false, tick);
        let lost = send(&c, &e, &f);
        assert_eq!(lost["status"], "unknown", "stale={stale}");
        assert_eq!(lost["start"]["started_at"], 23);
        let (e, f) = late_status(&c, "verify", true, tick + 1);
        let r = send(&c, &e, &f);
        assert_eq!(r["status"], "verified");
        assert_eq!(r["start"], lost["start"]);
        let (e, f) = late_status(&c, "receipt", false, tick + 2);
        assert_eq!(send(&c, &e, &f)["effect"], r["effect"]);
        let p = msg("prepare", "p");
        let mut retry = c.frame(1, &p);
        retry["now"] = json!(tick + 3);
        retry["utc"] = f["utc"].clone();
        assert_eq!(send(&c, &p, &retry)["status"], "held");
        assert_eq!(c.count("team_writes"), 1);
        assert_eq!(c.count("effect_receipts"), 1);
        assert_eq!(c.count("cost_receipts"), 0);
    }
}

#[test]
fn recovery_status_after_approval_deadline_only_for_a_started_write() {
    for started in [true, false] {
        let mut c = enrolled();
        let mac = c.session.clone();
        let d = pending(&mut c);
        if started {
            assert_eq!(send(&c, &d, &confirm(&c, &d, 23))["status"], "verifying");
        } else {
            let mut expired = confirm(&c, &d, 23);
            expired["utc"] = d["expires_at"].clone();
            assert_eq!(send(&c, &d, &expired)["status"], "denied");
        }
        c.session = mac;
        let (e, mut f) = late_status(&c, "later", true, 25);
        f["utc"] = d["expires_at"].clone();
        if !started {
            f.as_object_mut().unwrap().remove("observer");
            assert_eq!(send(&c, &e, &f)["status"], "denied");
            c.no_effect();
            continue;
        }
        let mut expired = f.clone();
        expired["utc"] = e["expires_at"].clone();
        assert_eq!(send(&c, &e, &expired)["status"], "denied");
        let verified = send(&c, &e, &f);
        assert_eq!(verified["status"], "verified");
        assert_eq!(verified["effect"]["observed_at"], 25);
        let (e, mut f) = late_status(&c, "later-again", false, 26);
        f["utc"] = json!("2026-12-28T00:00:00Z");
        let receipt = send(&c, &e, &f);
        assert_eq!(receipt["start"], verified["start"]);
        assert_eq!(receipt["effect"], verified["effect"]);
        assert_eq!(send(&c, &e, &f)["replay"], true);
        assert_eq!(c.count("team_writes"), 1);
        assert_eq!(c.count("effect_receipts"), 1);
        assert_eq!(c.count("cost_receipts"), 0);
    }
}

#[test]
fn recovery_status_does_not_transfer_authority() {
    let mut c = published();
    let mac = c.session.clone();
    let (e, f) = late_status(&c, "recover", true, 210);
    for (field, value) in [
        ("session_id", json!("new-session")),
        ("session_id", json!("phone-session")),
        ("appointment_id", json!("assign-researcher")),
        ("valid_until", json!(210)),
        ("device_id", json!("other")),
        ("actor_id", json!("other")),
    ] {
        c.session = mac.clone();
        c.session[field] = value.clone();
        let mut bad = e.clone();
        if matches!(field, "device_id" | "actor_id") {
            bad[field] = value;
        }
        let mut frame = f.clone();
        frame["session_id"] = c.session["session_id"].clone();
        frame["expected"] = bad.clone();
        assert_eq!(send(&c, &bad, &frame)["status"], "denied", "{field}");
    }
    c.session = mac;
    for (field, value) in [
        ("assignment_epoch", json!(2)),
        ("source_digest", json!("0".repeat(64))),
        ("request_id", json!("p")),
        ("room_id", json!("other")),
        ("revision", json!(1)),
        ("draft_digest", json!("1".repeat(64))),
        ("target_digest", json!("2".repeat(64))),
        ("operation_id", json!("other")),
    ] {
        let mut bad = e.clone();
        bad[field] = value;
        let mut frame = f.clone();
        frame["expected"] = bad.clone();
        assert_eq!(send(&c, &bad, &frame)["status"], "denied", "{field}");
    }
    for (field, value) in [("now", json!(22)), ("utc", json!("2026-12-22T00:00:01Z"))] {
        let mut frame = f.clone();
        frame[field] = value;
        assert_eq!(send(&c, &e, &frame)["status"], "denied");
    }
    let mut bad = f.clone();
    bad["observer"]["actor_id"] = json!("worker");
    assert_eq!(send(&c, &e, &bad)["status"], "denied");
    c.db.revoke_wiki_access_at(&caller("source"), "g", 209)
        .unwrap();
    assert_eq!(send(&c, &e, &f)["status"], "denied");
    c.db.grant_wiki_access(
        &caller("source"),
        &WikiGrant {
            id: "regrant".into(),
            principal: "viewer".into(),
            scope: WikiScope {
                owner: "source".into(),
                document: "deadline".into(),
                case_id: "due-01".into(),
                purpose: "plan".into(),
            },
            operation: WikiOperation::Read,
            window: Window {
                from: 210,
                until: 500,
            },
        },
    )
    .unwrap();
    assert_eq!(send(&c, &e, &f)["status"], "denied");
    assert_eq!(c.count("team_requests"), 2);
    assert_eq!(c.count("effect_receipts"), 0);
    assert_eq!(c.count("team_writes"), 1);
}

#[test]
fn first_document_start_fences_an_open_v12_connection() {
    let mut c = enrolled();
    let d = pending(&mut c);
    let old = rusqlite::Connection::open(c.dir.path().join("team.sqlite3")).unwrap();
    for name in ["agentcottage_v11", "agentcottage_v12"] {
        old.create_scalar_function(
            name,
            0,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8,
            |_| Ok(1_i64),
        )
        .unwrap();
    }
    let version = || {
        old.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(version(), 12);
    assert_eq!(
        old.execute("UPDATE wiki_grants SET revoked=revoked WHERE id='g'", [])
            .unwrap(),
        1
    );
    let statements = [
        "INSERT INTO effect_receipts(execution_id,observer,device,physical_id,target_id,digest,observed_at)
         SELECT 'team:op-1','audit','mac-a','workspace','schedule.md',effect_digest,24
         FROM execution_plans WHERE approval_id='team:op-1'",
        "INSERT INTO execution_effect_reports(report_id,execution_id,observer,device,physical_id,target_id,finding,detail,observed_at)
         VALUES('old','team:op-1','audit','mac-a','workspace','schedule.md','absent','lost',24)",
        "UPDATE claims SET execution_closed=1 WHERE request_id='team:op-1'"
    ];
    for sql in statements {
        old.prepare_cached(sql).unwrap();
    }
    let start = send(&c, &d, &confirm(&c, &d, 23));
    assert_eq!(start["status"], "verifying");
    assert_eq!(version(), 13);
    let changes = old.total_changes();
    for (sql, table) in
        statements
            .into_iter()
            .zip(["effect_receipts", "execution_effect_reports", "claims"])
    {
        let err = old
            .prepare_cached(sql)
            .and_then(|mut stmt| stmt.execute([]))
            .unwrap_err();
        let reason = err.to_string();
        assert!(
            matches!(
                reason.as_str(),
                "no such function: agentcottage_v13" | "obsolete ledger client"
            ),
            "{sql}: {reason}"
        );
        println!("v12 {table} blocked: {reason}");
        assert_eq!(old.total_changes(), changes);
        assert_eq!(c.count("effect_receipts"), 0);
        assert_eq!(c.count("execution_effect_reports"), 0);
        assert_eq!(c.count("cost_receipts"), 0);
        assert_eq!(
            c.db.execution_status(&caller("viewer"), "team:op-1")
                .unwrap()
                .target,
            TargetSettlement::InFlight
        );
    }
    let verified = status(&c, true);
    assert_eq!(verified["start"], start["start"]);
    assert_eq!(verified["status"], "verified");
    assert_eq!(
        c.db.execution_status(&caller("viewer"), "team:op-1")
            .unwrap()
            .target,
        TargetSettlement::Confirmed
    );
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(c.count("team_writes"), 1);
}

fn transfer_document_role(
    c: &mut Client,
    role: &str,
    capabilities: &[&str],
    now: i64,
) -> (team_bridge::TeamExtensions, HandoffTerms, CutoffReceipt) {
    let owner = caller("viewer");
    let prior =
        c.db.appointment_status(&owner, &format!("assign-{role}"))
            .unwrap()
            .authority;
    let refs =
        c.db.project_memory(&owner, "team", "design", "plan", now)
            .unwrap();
    let draft =
        c.db.prepare_handoff(&owner, &prior, "due-01", &refs, now)
            .unwrap();
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let terms = HandoffTerms {
        id: "transfer".into(),
        case_id: "due-01".into(),
        packet_digest: c.db.export_handoff(&owner, &draft, now).unwrap().digest(),
        successor: AppointmentSpec {
            id: "new-assignment".into(),
            role_id: role.into(),
            principal: "successor".into(),
            connector: "link".into(),
            window: Window {
                from: now,
                until: 300,
            },
        },
        max_units: 0,
    };
    let cut =
        c.db.handoff_offer(&caps, &owner, &draft, &terms, now)
            .unwrap();
    if !capabilities.is_empty() {
        complete_transfer(c, &caps, &terms, &cut, capabilities, now);
    }
    (caps, terms, cut)
}
fn complete_transfer(
    c: &mut Client,
    caps: &team_bridge::TeamExtensions,
    terms: &HandoffTerms,
    cut: &CutoffReceipt,
    capabilities: &[&str],
    now: i64,
) {
    c.db.acknowledge_appointment_connector(&caller("link"), cut, now)
        .unwrap();
    let conn = VerifiedConnection::from_trusted_adapter(
        caller("successor"),
        caller("link"),
        "mac-a",
        500,
        capabilities,
    );
    c.db.handoff_accept(caps, &caller("successor"), terms, &conn, now)
        .unwrap();
}

#[test]
fn owner_receipts_survive_executor_handoff() {
    for verified in [false, true] {
        let mut c = published();
        let prior = status(&c, verified);
        let (caps, terms, cut) = transfer_document_role(&mut c, "executor", &[], 25);
        let (e, f) = late_status(&c, "after-offer", false, 26);
        let suspended = send(&c, &e, &f);
        eprintln!("verified {verified} before {prior} after offer {suspended}");
        assert_eq!(suspended["start"], prior["start"]);
        assert_eq!(suspended["effect"], prior["effect"]);
        complete_transfer(&mut c, &caps, &terms, &cut, &["save"], 27);
        let (e, f) = late_status(&c, "after-accept", false, 28);
        let received = send(&c, &e, &f);
        assert_eq!(received["start"], prior["start"]);
        assert_eq!(received["effect"], prior["effect"]);
        assert_eq!(send(&c, &e, &f)["replay"], true);
        let (probe, mut frame) = late_status(&c, "expired-observer", true, 29);
        frame["observer"]["valid_until"] = json!(29);
        assert_eq!(send(&c, &probe, &frame)["status"], "denied");
        let mut changed = e.clone();
        changed["assignment_epoch"] = json!(3);
        let mut bad = f.clone();
        bad["expected"] = changed.clone();
        assert_eq!(send(&c, &changed, &bad)["status"], "denied");
        let session = c.session.clone();
        c.session["appointment_id"] = json!("new-assignment");
        assert_eq!(send(&c, &changed, &bad)["status"], "denied");
        c.session = session.clone();
        c.session["session_id"] = json!("other");
        bad = f.clone();
        bad["session_id"] = json!("other");
        assert_eq!(send(&c, &e, &bad)["status"], "denied");
        c.session = session;
        let mut fresh = msg("prepare", "new");
        fresh["operation_id"] = json!("another");
        bad = f.clone();
        bad["expected"] = fresh.clone();
        assert_eq!(send(&c, &fresh, &bad)["status"], "denied");
        c.db.revoke_wiki_access_at(&caller("source"), "g", 30)
            .unwrap();
        let (e, f) = late_status(&c, "withdrawn", false, 30);
        assert_eq!(send(&c, &e, &f)["status"], "denied");
        assert_eq!(c.count("team_writes"), 1);
        assert_eq!(c.count("effect_receipts"), i64::from(verified));
        assert_eq!(c.count("cost_receipts"), 0);
    }
}

#[test]
fn accepted_scope_survives_later_document_start() {
    let mut c = enrolled();
    let path = c.dir.path().canonicalize().unwrap().join("team.sqlite3");
    let sql = rusqlite::Connection::open(&path).unwrap();
    let snapshot = || {
        sql.query_row(
            "SELECT user_version, predecessor, successor, accepted_at
             FROM pragma_user_version, team_offers WHERE id='transfer'",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .unwrap()
    };
    let (caps, terms, cut) = transfer_document_role(&mut c, "researcher", &[], 12);
    let pending_offer = snapshot();
    assert_eq!(pending_offer, (12, "assign-researcher".into(), None, None));
    c.db = Ledger::open_existing(&path).unwrap();
    assert_eq!(snapshot(), pending_offer);
    complete_transfer(&mut c, &caps, &terms, &cut, &["read", "propose"], 12);
    let accepted = snapshot();
    assert_eq!(
        accepted,
        (
            14,
            "assign-researcher".into(),
            Some("new-assignment".into()),
            Some(12)
        )
    );
    c.db = Ledger::open_existing(&path).unwrap();
    assert_eq!(snapshot(), accepted);
    let d = pending(&mut c);
    assert_eq!(send(&c, &d, &confirm(&c, &d, 23))["status"], "verifying");
    assert_eq!(snapshot(), accepted);
}

#[test]
fn owner_reads_recorded_outcome_after_pending_offer_cleanup() {
    let mut c = published();
    let prior = status(&c, true);
    assert_eq!(prior["status"], "verified");
    assert_eq!(prior["effect"]["observer"], "audit");
    let (_, _, cut) = transfer_document_role(&mut c, "executor", &[], 25);
    let link = caller("link");
    c.db.acknowledge_appointment_connector(&link, &cut, 26)
        .unwrap();
    let end =
        c.db.fence_appointment(
            &caller("viewer"),
            "assign-executor",
            AppointmentFence::Offboard,
            27,
        )
        .unwrap();
    c.db.acknowledge_appointment_connector(&link, &end, 28)
        .unwrap();
    let (request, frame) = late_status(&c, "outcome", false, 29);
    let result = send(&c, &request, &frame);
    assert_eq!(result["status"], "verified");
    assert_eq!(result["start"], prior["start"]);
    assert_eq!(result["effect"], prior["effect"]);
    assert_eq!(c.count("team_writes"), 1);
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(c.count("cost_receipts"), 0);
}

#[test]
fn transfer_guard_preserves_independent_readback() {
    for accept_first in [false, true] {
        let mut c = published();
        let (caps, terms, cut) = transfer_document_role(&mut c, "executor", &[], 25);
        if accept_first {
            complete_transfer(&mut c, &caps, &terms, &cut, &["save"], 26);
        }
        let (e, frame) = late_status(&c, "independent", true, 27);
        for (field, value) in [
            ("session_id", json!("session-a")),
            ("actor_id", json!("worker")),
            ("assignment_epoch", json!(2)),
            ("valid_until", json!(27)),
        ] {
            let mut bad = frame.clone();
            bad["observer"][field] = value;
            assert_eq!(send(&c, &e, &bad)["status"], "denied");
            assert_eq!(c.count("effect_receipts"), 0);
        }
        let observed = send(&c, &e, &frame);
        eprintln!("after acceptance {accept_first}: {observed}");
        assert_eq!(observed["status"], "verified");
        assert_eq!(observed["effect"]["observer"], "audit");
        assert_eq!(observed["effect"]["observed_at"], 27);
        let replay = send(&c, &e, &frame);
        assert_eq!(replay["replay"], true);
        assert_eq!(replay["effect"], observed["effect"]);
        if !accept_first {
            complete_transfer(&mut c, &caps, &terms, &cut, &["save"], 28);
        }
        let (query, plain) = late_status(&c, "result", false, 29);
        let result = send(&c, &query, &plain);
        assert_eq!(result["start"], observed["start"]);
        assert_eq!(result["effect"], observed["effect"]);
        assert_eq!(c.count("team_writes"), 1);
        assert_eq!(c.count("case_approvals"), 1);
        assert_eq!(c.count("effect_receipts"), 1);
        assert_eq!(c.count("cost_receipts"), 0);
    }
}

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
fn reads_only_confirmed_document_readback() {
    use sha2::{Digest, Sha256};

    let owner = caller("viewer");
    let id = "team:op-1";
    let now = 25;
    let scope = DocumentReadbackScope {
        registration_id: "registration-p",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let window = Window {
        from: 24,
        until: 30,
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(&owner, scope, window);
    let snapshot = |c: &Client| {
        assert!(!c.dir.path().join("team.sqlite3-wal").exists());
        fs::read(c.dir.path().join("team.sqlite3")).unwrap()
    };
    let digest = |bytes: &[u8]| -> String {
        Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    };

    let pending = published();
    assert_eq!(pending.count("effect_receipts"), 0);
    assert_eq!(
        pending.db.execution_status(&owner, id).unwrap().target,
        TargetSettlement::InFlight
    );
    let pending_before = snapshot(&pending);
    assert_eq!(
        pending
            .db
            .document_readback(&owner, scope, Some(&consent), id, now)
            .unwrap(),
        None
    );
    let pending_after = snapshot(&pending);
    assert_eq!(pending_after, pending_before);
    println!(
        "in-flight ledger SHA-256 before/after {} {}",
        digest(&pending_before),
        digest(&pending_after)
    );

    let confirmed = published();
    let reply = status(&confirmed, true);
    assert_eq!(reply["status"], "verified");
    assert_eq!(confirmed.count("effect_receipts"), 1);
    assert_eq!(
        confirmed.db.execution_status(&owner, id).unwrap().target,
        TargetSettlement::Confirmed
    );
    let read = |scope, consent, now| {
        confirmed
            .db
            .document_readback(&owner, scope, consent, id, now)
            .unwrap()
    };
    let before = snapshot(&confirmed);
    let first = read(scope, Some(&consent), now).expect("the stored readback is visible");
    let second = read(scope, Some(&consent), now).unwrap();
    assert_eq!(first, second);
    assert_eq!(first.case_id, "due-01");
    assert_eq!(first.source.revision, 2);
    assert_eq!(first.source.digest[..], Sha256::digest(b"2026-12-27")[..]);
    assert_eq!(first.executor, "worker");
    assert_eq!(first.receipt.observer, "audit");
    assert_eq!(first.receipt.observed_at, 24);
    assert_eq!(first.receipt.observation.execution_id, id);
    assert_eq!(first.receipt.observation.device, "mac-a");
    assert_eq!(first.receipt.observation.physical_id, "workspace");
    assert_eq!(first.receipt.observation.target.id, "schedule.md");
    assert_eq!(
        first.receipt.observation.target.digest[..],
        Sha256::digest(b"Deadline 2026-12-27")[..]
    );
    assert_eq!(read(scope, None, now), None);
    assert_eq!(read(scope, Some(&consent), 30), None);
    for other in [
        DocumentReadbackScope {
            registration_id: "registration-q",
            ..scope
        },
        DocumentReadbackScope {
            source_device: "mac-b",
            ..scope
        },
        DocumentReadbackScope {
            reader_device: "phone-b",
            ..scope
        },
    ] {
        assert_eq!(read(other, Some(&consent), now), None);
    }
    let other_reader = DocumentReadbackScope {
        reader_device: "phone-b",
        ..scope
    };
    let other_reader_consent =
        DocumentReadbackConsent::from_trusted_adapter(&owner, other_reader, window);
    assert_eq!(read(other_reader, Some(&other_reader_consent), now), None);
    let renewed = DocumentReadbackScope {
        registration_id: "registration-q",
        ..scope
    };
    let renewed_consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        renewed,
        Window {
            from: now,
            until: 30,
        },
    );
    assert_eq!(read(renewed, Some(&renewed_consent), now), None);
    let other_owner = caller("other");
    let other_consent = DocumentReadbackConsent::from_trusted_adapter(&other_owner, scope, window);
    assert_eq!(
        confirmed
            .db
            .document_readback(&other_owner, scope, Some(&other_consent), id, now)
            .unwrap(),
        None
    );
    let after = snapshot(&confirmed);
    assert_eq!(after, before);
    println!(
        "confirmed ledger SHA-256 before/after {} {}",
        digest(&before),
        digest(&after)
    );

    // Only the synthetic source owner withdraws the original fixture grant.
    confirmed
        .db
        .revoke_wiki_access_at(&caller("source"), "g", 26)
        .unwrap();
    let withdrawn = snapshot(&confirmed);
    assert_eq!(
        confirmed
            .db
            .document_readback(&owner, scope, Some(&consent), id, 26)
            .unwrap(),
        None
    );
    assert_eq!(confirmed.count("effect_receipts"), 1);
    assert_eq!(snapshot(&confirmed), withdrawn);
    println!("no receipt exposed without current consent, matching scope, and original evidence");
}

#[test]
fn confirmed_readbacks_supply_durable_device_events() {
    use DocumentReadbackSnapshot::{Delta, Full, Unavailable};

    let owner = caller("viewer");
    let scope = DocumentReadbackScope {
        registration_id: "registration-p",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        scope,
        Window {
            from: 24,
            until: 100,
        },
    );
    let read = |db: &Ledger, after: Option<&DocumentReadbackCursor>, now| {
        db.document_readback_source_snapshot(&owner, scope, Some(&consent), after, now)
            .unwrap()
    };
    let attest = |frame: &mut Value, measured_at| {
        frame["observer"]["measurement"] = json!({
            "device_id": "mac-a", "measured_at": measured_at, "retain_until": 90
        });
    };

    let legacy = published();
    assert_eq!(status(&legacy, true)["status"], "verified");
    let (e, mut f) = readback_frame(&legacy, true);
    attest(&mut f, "2030-01-01T00:00:01Z");
    assert_eq!(send(&legacy, &e, &f)["status"], "verified");
    assert_eq!(read(&legacy.db, None, 25), Unavailable);

    let mut c = published();
    assert_eq!(read(&c.db, None, 24), Unavailable);
    let (e, mut f) = readback_frame(&c, true);
    attest(&mut f, "2030-01-01T00:00:01Z");
    assert_eq!(send(&c, &e, &f)["status"], "verified");
    let Full(first) = read(&c.db, None, 25) else {
        panic!("expected the first stored measurement")
    };
    assert_eq!((first.cursor.seq, first.events.len()), (1, 1));
    assert_eq!(first.cursor.measured_at, "2030-01-01T00:00:01Z");
    assert_eq!(
        first.events[0].measured_at.as_deref(),
        Some("2030-01-01T00:00:01Z")
    );
    assert_eq!(first.events[0].readback.receipt.observed_at, 24);

    // The retry carries a different request clock and sample. The first
    // sample and sequence must survive without a new event.
    f["now"] = json!(25);
    f["utc"] = json!("2026-12-22T00:00:12Z");
    attest(&mut f, "2030-01-01T00:00:04Z");
    assert_eq!(send(&c, &e, &f)["status"], "verified");
    assert_eq!(read(&c.db, None, 25), Full(first.clone()));

    // Prepare a distinct operation on this fixture. Its ID sorts before the
    // first, and the local parent frames always start at sequence 1.
    fs::write(c.dir.path().join("schedule.md"), b"Deadline 2026-12-22").unwrap();
    let mut p = msg("prepare", "next-p");
    p["operation_id"] = json!("earlier-op");
    let mut frame = c.frame(1, &p);
    frame["now"] = json!(25);
    assert_eq!(send(&c, &p, &frame)["status"], "awaiting_decision");
    let mac = c.session.clone();
    c.session["session_id"] = json!("new-phone");
    c.session["device_id"] = json!("phone");
    let mut d = msg("decide", "next-d");
    d["operation_id"] = p["operation_id"].clone();
    d["decision"] = json!("approve");
    d["device_id"] = json!("phone");
    let mut frame = c.frame(1, &d);
    frame["now"] = json!(26);
    assert_eq!(send(&c, &d, &frame)["status"], "pending_undo");
    assert_eq!(send(&c, &d, &confirm(&c, &d, 36))["status"], "verifying");
    c.session = mac;
    let (mut e, mut f) = readback_frame(&c, true);
    e["request_id"] = json!("next-status");
    e["operation_id"] = p["operation_id"].clone();
    f["expected"] = e.clone();
    f["now"] = json!(37);
    f["utc"] = json!("2026-12-22T00:00:24Z");
    attest(&mut f, "2030-01-01T00:00:05Z");

    let mut bad = f.clone();
    bad["observer"]["measurement"]["device_id"] = json!("mac-b");
    assert_eq!(send(&c, &e, &bad)["status"], "denied");
    let mut bad = f.clone();
    attest(&mut bad, "2030-01-01T00:00:00Z");
    assert_eq!(send(&c, &e, &bad)["status"], "denied");

    let path = c.dir.path().canonicalize().unwrap().join("team.sqlite3");
    let raw = rusqlite::Connection::open(&path).unwrap();
    raw.execute_batch(
        "CREATE TRIGGER block_source BEFORE INSERT ON document_readback_events
         BEGIN SELECT RAISE(ABORT,'synthetic source failure'); END",
    )
    .unwrap();
    assert_eq!(send(&c, &e, &f)["status"], "held");
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(read(&c.db, None, 37), Full(first.clone()));
    raw.execute_batch("DROP TRIGGER block_source").unwrap();
    drop(raw);
    assert_eq!(send(&c, &e, &f)["status"], "verified");
    assert_eq!(c.count("effect_receipts"), 2);
    assert_eq!(c.count("document_readback_events"), 2);

    let before = fs::read(&path).unwrap();
    assert!(!c.dir.path().join("team.sqlite3-wal").exists());
    let Full(full) = read(&c.db, None, 38) else {
        panic!("expected both durable receipts")
    };
    let Delta(delta) = read(&c.db, Some(&first.cursor), 38) else {
        panic!("expected a delta")
    };
    assert_eq!(delta.cursor, full.cursor);
    assert_eq!(delta.events, full.events[1..]);
    assert_eq!(full.cursor.measured_at, "2030-01-01T00:00:05Z");
    assert_eq!(
        full.events
            .iter()
            .map(|event| event.measured_at.as_deref())
            .collect::<Vec<_>>(),
        [Some("2030-01-01T00:00:01Z"), Some("2030-01-01T00:00:05Z")]
    );
    let order: Vec<_> = full
        .events
        .iter()
        .map(|event| {
            (
                event.seq,
                event.readback.receipt.observation.execution_id.as_str(),
                event.readback.receipt.observed_at,
            )
        })
        .collect();
    assert_eq!(order, [(1, "team:op-1", 24), (2, "team:earlier-op", 37)]);
    assert_eq!(fs::read(&path).unwrap(), before);
    println!(
        "stored receipt order 1/op-1 at 24, 2/earlier-op at 37; independent measurement 2030-01-01T00:00:05Z"
    );

    drop(c.db);
    let restarted = Ledger::open_existing(&path).unwrap();
    let reopened = fs::read(&path).unwrap();
    assert_eq!(read(&restarted, None, 38), Full(full.clone()));
    assert_eq!(
        read(&restarted, Some(&first.cursor), 38),
        Delta(delta.clone())
    );
    assert_eq!(
        restarted
            .document_readback_source_snapshot(&owner, scope, None, Some(&full.cursor), 38)
            .unwrap(),
        Unavailable
    );
    let other = DocumentReadbackScope {
        source_device: "mac-b",
        ..scope
    };
    let other_consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        other,
        Window {
            from: 24,
            until: 80,
        },
    );
    assert_eq!(
        restarted
            .document_readback_source_snapshot(&owner, other, Some(&other_consent), None, 38)
            .unwrap(),
        Unavailable
    );
    let renewed = DocumentReadbackScope {
        registration_id: "registration-q",
        ..scope
    };
    let fresh_consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        renewed,
        Window {
            from: 26,
            until: 80,
        },
    );
    assert_eq!(
        restarted
            .document_readback_source_snapshot(
                &owner,
                renewed,
                Some(&fresh_consent),
                Some(&full.cursor),
                38
            )
            .unwrap(),
        Unavailable
    );
    let Full(renewed_page) = restarted
        .document_readback_source_snapshot(&owner, renewed, Some(&fresh_consent), None, 38)
        .unwrap()
    else {
        panic!("expected the post-registration receipt")
    };
    assert_eq!(renewed_page.events, delta.events);
    assert_eq!(renewed_page.retained_after, 1);
    assert_eq!(
        read(&restarted, Some(&first.cursor), 90),
        DocumentReadbackSnapshot::Gone
    );
    let Full(expired) = read(&restarted, None, 90) else {
        panic!("expected a fresh full page after retention expired");
    };
    assert_eq!(expired.retained_after, 2);
    assert_eq!(expired.cursor, full.cursor);
    assert!(expired.events.is_empty());
    assert_eq!(fs::read(&path).unwrap(), reopened);
    println!("restart restores stored head and measurements; new registration only sees seq=2");

    // Simulate an incomplete synthetic database while keeping the stored head.
    let damaged = path.with_file_name("incomplete.sqlite3");
    fs::copy(&path, &damaged).unwrap();
    rusqlite::Connection::open(&damaged)
        .unwrap()
        .execute_batch("DROP TABLE document_readback_events")
        .unwrap();
    let incomplete = Ledger::open_existing(&damaged).unwrap();
    assert_eq!(read(&incomplete, None, 38), Unavailable);
    assert_eq!(read(&incomplete, Some(&full.cursor), 38), Unavailable);

    restarted
        .revoke_wiki_access_at(&caller("source"), "g", 39)
        .unwrap();
    let withdrawn = fs::read(&path).unwrap();
    assert_eq!(read(&restarted, None, 39), Unavailable);
    assert_eq!(read(&restarted, Some(&full.cursor), 39), Unavailable);
    assert_eq!(read(&restarted, Some(&first.cursor), 90), Unavailable);
    assert_eq!(fs::read(&path).unwrap(), withdrawn);
    println!(
        "missing measurements, incomplete history, and withdrawal supply no page; reads keep ledger bytes"
    );
}

#[test]
fn local_readback_clock_matches_bridge_journal_after_reopen() {
    use std::time::{SystemTime, UNIX_EPOCH};

    let c = published();
    let (e, mut f) = readback_frame(&c, true);
    f["observer"]["local_measurement"] = json!({"device_id":"mac-a","retain_until":90});
    let mut mismatched = f.clone();
    mismatched["observer"]["local_measurement"]["device_id"] = json!("mac-b");
    assert_eq!(send(&c, &e, &mismatched)["status"], "denied");
    let mut supplied = f.clone();
    supplied["observer"]["local_measurement"]["measured_at"] = f["utc"].clone();
    assert_eq!(send(&c, &e, &supplied), Value::Null);
    assert_eq!(c.count("effect_receipts"), 0);
    let epoch = || {
        i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap()
    };
    let started = epoch();
    let reply = send(&c, &e, &f);
    let finished = epoch();
    assert_eq!(
        reply["status"], "verified",
        "expected the product bridge to honor the parent measurement request"
    );
    assert_eq!(reply["effect"]["observed_at"], f["now"]);
    let path = c.dir.path().canonicalize().unwrap().join("team.sqlite3");
    let raw =
        rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let (seq, measured_at, measured_epoch, retain_until): (i64, String, i64, i64) = raw.query_row(
        "SELECT seq,measured_at,unixepoch(measured_at),retain_until FROM document_readback_events
         WHERE device_id='mac-a' AND execution_id='team:op-1'",
        [],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    ).unwrap();
    assert_eq!((seq, retain_until), (1, 90));
    assert_eq!(
        retain_until,
        f["observer"]["local_measurement"]["retain_until"]
            .as_i64()
            .unwrap()
    );
    assert!(
        (started..=finished).contains(&measured_epoch),
        "{started} <= {measured_epoch} <= {finished}"
    );
    assert_ne!(f["utc"].as_str(), Some(measured_at.as_str()));
    println!(
        "FD3 request utc={} ledger observation={} stored local UTC={} epoch={} local bracket=[{},{}]",
        f["utc"], f["now"], measured_at, measured_epoch, started, finished
    );
    drop(raw);

    let owner = caller("viewer");
    let scope = DocumentReadbackScope {
        registration_id: "clock-fixture",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        scope,
        Window {
            from: 24,
            until: 80,
        },
    );
    let read = |db: &Ledger, after| {
        db.document_readback_source_snapshot(&owner, scope, Some(&consent), after, 25)
            .unwrap()
    };
    let before = fs::read(&path).unwrap();
    let DocumentReadbackSnapshot::Full(first) = read(&c.db, None) else {
        panic!("expected the observed result");
    };
    assert_eq!(first.cursor.measured_at, measured_at);
    assert_eq!(
        first.events[0].measured_at.as_deref(),
        Some(measured_at.as_str())
    );
    assert_eq!(first.events[0].readback.receipt.observed_at, 24);
    assert_eq!(fs::read(&path).unwrap(), before);
    drop(c.db);
    let restarted = Ledger::open_existing(&path).unwrap();
    let reopened = fs::read(&path).unwrap();
    assert_eq!(
        read(&restarted, None),
        DocumentReadbackSnapshot::Full(first.clone())
    );
    let DocumentReadbackSnapshot::Delta(delta) = read(&restarted, Some(&first.cursor)) else {
        panic!("expected resumption from the observed event");
    };
    assert_eq!(delta.cursor, first.cursor);
    assert!(delta.events.is_empty());
    assert_eq!(fs::read(&path).unwrap(), reopened);

    let unmeasured = published();
    assert_eq!(status(&unmeasured, true)["status"], "verified");
    let (e, mut f) = readback_frame(&unmeasured, true);
    f["observer"]["local_measurement"] = json!({"device_id":"mac-a","retain_until":90});
    assert_eq!(send(&unmeasured, &e, &f)["status"], "verified");
    assert_eq!(unmeasured.count("effect_receipts"), 1);
    assert_eq!(unmeasured.count("document_readback_events"), 0);
    assert_eq!(
        read(&unmeasured.db, None),
        DocumentReadbackSnapshot::Unavailable
    );
    println!("an old receipt with no observation sample remains unmeasured after replay");

    let missed = published();
    fs::write(
        missed.dir.path().join("schedule.md"),
        b"Deadline 2026-12-22",
    )
    .unwrap();
    let (e, mut f) = readback_frame(&missed, true);
    f["observer"]["local_measurement"] = json!({"device_id":"mac-a","retain_until":90});
    assert_eq!(send(&missed, &e, &f)["status"], "unknown");
    assert_eq!(missed.count("effect_receipts"), 0);
    assert_eq!(missed.count("document_readback_events"), 0);
}

fn confirm_next_measured_readback(c: &mut Client) {
    fs::write(c.dir.path().join("schedule.md"), b"Deadline 2026-12-22").unwrap();
    let mut prepare = msg("prepare", "projection-p");
    prepare["operation_id"] = json!("projection-next");
    let mut frame = c.frame(1, &prepare);
    frame["now"] = json!(25);
    assert_eq!(send(c, &prepare, &frame)["status"], "awaiting_decision");
    let mac = c.session.clone();
    c.session["session_id"] = json!("projection-phone");
    c.session["device_id"] = json!("phone");
    let mut decide = msg("decide", "projection-d");
    decide["operation_id"] = prepare["operation_id"].clone();
    decide["decision"] = json!("approve");
    decide["device_id"] = json!("phone");
    let mut frame = c.frame(1, &decide);
    frame["now"] = json!(26);
    assert_eq!(send(c, &decide, &frame)["status"], "pending_undo");
    assert_eq!(
        send(c, &decide, &confirm(c, &decide, 36))["status"],
        "verifying"
    );
    c.session = mac;
    let (mut e, mut f) = readback_frame(c, true);
    e["request_id"] = json!("projection-status");
    e["operation_id"] = prepare["operation_id"].clone();
    f["expected"] = e.clone();
    f["now"] = json!(37);
    f["utc"] = json!("2026-12-22T00:00:24Z");
    f["observer"]["measurement"] = json!({
        "device_id":"mac-a","measured_at":"2030-01-01T00:00:05Z","retain_until":90
    });
    assert_eq!(send(c, &e, &f)["status"], "verified");
    assert_eq!(c.count("effect_receipts"), 2);
}

#[test]
fn host_readback_response_is_scoped_redacted_and_resumable() {
    use std::num::NonZeroU64;

    let owner = caller("viewer");
    let scope = DocumentReadbackScope {
        registration_id: "host-registration-p",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let window = Window {
        from: 24,
        until: 100,
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(&owner, scope, window);
    let actors = [
        ("worker", NonZeroU64::new(31).unwrap()),
        ("audit", NonZeroU64::new(32).unwrap()),
    ];
    let cases = [("due-01", NonZeroU64::new(17).unwrap())];
    let binding_for = |scope| {
        DocumentReadbackHostRosterBinding::from_trusted_registration(
            &owner,
            scope,
            NonZeroU64::new(1).unwrap(),
            &actors,
            &cases,
        )
        .unwrap()
    };
    let binding = binding_for(scope);
    let roster =
        DocumentReadbackHostRoster::from_trusted_adapter(&owner, scope, binding, &actors, &cases)
            .unwrap();
    let read = |db: &Ledger, after: Option<&DocumentReadbackHostCursor>, now| {
        db.document_readback_host_response(&owner, scope, Some(&consent), Some(&roster), after, now)
    };
    let unavailable = json!({"status":"unavailable"});
    let gone = json!({"status":"gone"});
    let wire = |response: &DocumentReadbackHostResponse| serde_json::to_value(response).unwrap();

    let mut c = published();
    assert_eq!(wire(&read(&c.db, None, 24)), unavailable);
    let (e, mut f) = readback_frame(&c, true);
    f["observer"]["measurement"] = json!({
        "device_id":"mac-a","measured_at":"2030-01-01T00:00:01Z","retain_until":55
    });
    assert_eq!(send(&c, &e, &f)["status"], "verified");
    let first = read(&c.db, None, 25);
    let first_cursor = first.resume_cursor().unwrap();
    let first_event = json!({
        "kind":"readback","seq":1,"measured_at":"2030-01-01T00:00:01Z","observed_at":24,
        "executor_id":"actor-31","observer_id":"actor-32","case_id":"case-17","source_revision":2,
        "ref":{"device_id":"mac-a","seq":1}
    });
    assert_eq!(
        wire(&first),
        json!({
            "status":"full","device_id":"mac-a","seq":1,"measured_at":"2030-01-01T00:00:01Z",
            "retained_after":0,"events":[first_event.clone()]
        })
    );

    confirm_next_measured_readback(&mut c);

    let path = c.dir.path().canonicalize().unwrap().join("team.sqlite3");
    let bytes = || {
        assert!(!c.dir.path().join("team.sqlite3-wal").exists());
        fs::read(&path).unwrap()
    };
    let before = bytes();
    let full = read(&c.db, None, 38);
    let latest = full.resume_cursor().unwrap();
    let mut second_event = first_event.clone();
    second_event["seq"] = json!(2);
    second_event["ref"]["seq"] = json!(2);
    second_event["observed_at"] = json!(37);
    second_event["measured_at"] = json!("2030-01-01T00:00:05Z");
    let full_json = json!({
        "status":"full","device_id":"mac-a","seq":2,"measured_at":"2030-01-01T00:00:05Z",
        "retained_after":0,"events":[first_event, second_event.clone()]
    });
    let delta_json = json!({
        "status":"delta","device_id":"mac-a","seq":2,"measured_at":"2030-01-01T00:00:05Z",
        "retained_after":0,"events":[second_event.clone()]
    });
    assert_eq!(wire(&full), full_json);
    assert_eq!(wire(&read(&c.db, Some(first_cursor), 38)), delta_json);
    assert_eq!(wire(&read(&c.db, None, 38)), full_json);
    assert_eq!(bytes(), before);
    println!("host full example {}", full_json);
    println!("host delta example {}", delta_json);

    let nonindependent = [actors[0], ("audit", actors[0].1)];
    for aliases in [&actors[..1], &nonindependent[..]] {
        let incomplete = DocumentReadbackHostRoster::from_trusted_adapter(
            &owner, scope, binding, aliases, &cases,
        );
        let response = c.db.document_readback_host_response(
            &owner,
            scope,
            Some(&consent),
            incomplete.as_ref(),
            Some(latest),
            38,
        );
        assert_eq!(wire(&response), unavailable);
        assert!(response.resume_cursor().is_none());
    }
    assert_eq!(
        wire(
            &c.db
                .document_readback_host_response(&owner, scope, Some(&consent), None, None, 38,)
        ),
        unavailable
    );
    assert_eq!(
        wire(&c.db.document_readback_host_response(
            &owner,
            scope,
            None,
            Some(&roster),
            Some(latest),
            38,
        )),
        unavailable
    );
    assert_eq!(bytes(), before);

    drop(c.db);
    let db = Ledger::open_existing(&path).unwrap();
    let reopened = bytes();
    assert_eq!(wire(&read(&db, None, 38)), full_json);
    assert_eq!(wire(&read(&db, Some(first_cursor), 38)), delta_json);
    assert!(
        wire(&read(&db, Some(latest), 38))["events"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let other_device = DocumentReadbackScope {
        source_device: "mac-b",
        ..scope
    };
    assert_eq!(wire(&read(&db, Some(latest), 25)), unavailable);
    let other_consent = DocumentReadbackConsent::from_trusted_adapter(&owner, other_device, window);
    let other_roster = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        other_device,
        binding_for(other_device),
        &actors,
        &cases,
    )
    .unwrap();
    assert_eq!(
        wire(&db.document_readback_host_response(
            &owner,
            other_device,
            Some(&other_consent),
            Some(&other_roster),
            Some(latest),
            38,
        )),
        unavailable
    );
    let renewed = DocumentReadbackScope {
        registration_id: "host-registration-q",
        ..scope
    };
    let renewed_consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        renewed,
        Window {
            from: 26,
            until: 100,
        },
    );
    let renewed_roster = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        renewed,
        binding_for(renewed),
        &actors,
        &cases,
    )
    .unwrap();
    let renewed_read = |cursor| {
        wire(&db.document_readback_host_response(
            &owner,
            renewed,
            Some(&renewed_consent),
            Some(&renewed_roster),
            cursor,
            38,
        ))
    };
    assert_eq!(renewed_read(Some(latest)), unavailable);
    assert_eq!(renewed_read(None)["events"], json!([second_event.clone()]));
    assert_eq!(renewed_read(None)["retained_after"], 1);
    let compacted = wire(&read(&db, None, 55));
    assert_eq!(compacted["retained_after"], 1);
    assert_eq!(compacted["events"], json!([second_event]));
    let compacted_delta = wire(&read(&db, Some(latest), 55));
    assert_eq!(compacted_delta["status"], "delta");
    assert_eq!(compacted_delta["retained_after"], 1);
    assert_eq!(compacted_delta["events"], json!([]));
    let expired = read(&db, Some(first_cursor), 90);
    assert_eq!(wire(&expired), gone);
    assert!(expired.resume_cursor().is_none());
    let refreshed = wire(&read(&db, None, 90));
    assert_eq!(refreshed["status"], "full");
    assert_eq!(refreshed["retained_after"], 2);
    assert_eq!(refreshed["events"], json!([]));
    assert_eq!(wire(&read(&db, Some(latest), 100)), unavailable);
    assert_eq!(bytes(), reopened);
    println!("retention response {}", wire(&expired));

    db.revoke_wiki_access_at(&caller("source"), "g", 39)
        .unwrap();
    let withdrawn = bytes();
    assert_eq!(wire(&read(&db, None, 39)), unavailable);
    let withheld = read(&db, Some(latest), 39);
    assert_eq!(wire(&withheld), unavailable);
    assert!(withheld.resume_cursor().is_none());
    assert_eq!(bytes(), withdrawn);
    println!("withdrawal response {}", wire(&withheld));
}

#[test]
fn host_readback_roster_keeps_registered_identities_after_reopen() {
    use std::num::NonZeroU64;

    let c = published();
    let (e, mut f) = readback_frame(&c, true);
    f["observer"]["measurement"] = json!({
        "device_id":"mac-a","measured_at":"2030-01-01T00:00:01Z","retain_until":90
    });
    assert_eq!(send(&c, &e, &f)["status"], "verified");

    let owner = caller("viewer");
    let scope = DocumentReadbackScope {
        registration_id: "roster-registration-p",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let window = Window {
        from: 23,
        until: 80,
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(&owner, scope, window);
    let public = |id| NonZeroU64::new(id).unwrap();
    // Model names belong to the synthetic adapter's descriptive facts, not
    // the ledger principals sent as identity keys.
    let adapter_catalog = |model: &'static str| {
        [
            ("worker", model, public(31)),
            ("audit", "fixture-observer-model", public(32)),
        ]
    };
    let actors = adapter_catalog("fixture-model-a").map(|(principal, _, id)| (principal, id));
    let cases = [("due-01", public(17))];
    let generation = public(7);
    let binding = DocumentReadbackHostRosterBinding::from_trusted_registration(
        &owner, scope, generation, &actors, &cases,
    )
    .unwrap();
    let roster =
        DocumentReadbackHostRoster::from_trusted_adapter(&owner, scope, binding, &actors, &cases)
            .unwrap();
    let read = |db: &Ledger,
                roster: Option<&DocumentReadbackHostRoster<'_>>,
                after: Option<&DocumentReadbackHostCursor>| {
        db.document_readback_host_response(&owner, scope, Some(&consent), roster, after, 25)
    };
    let wire = |response: &DocumentReadbackHostResponse| serde_json::to_value(response).unwrap();
    let unavailable = json!({"status":"unavailable"});

    let path = c.dir.path().canonicalize().unwrap().join("team.sqlite3");
    let registration_file = c.dir.path().join("fixture-registration.json");
    fs::write(
        &registration_file,
        serde_json::to_vec(&(generation, actors, cases)).unwrap(),
    )
    .unwrap();
    assert!(!c.dir.path().join("team.sqlite3-wal").exists());
    let before = fs::read(&path).unwrap();
    let first = read(&c.db, Some(&roster), None);
    let cursor = first.resume_cursor().unwrap();
    let original = wire(&first);
    assert_eq!(original["status"], "full");
    assert_eq!(original["events"][0]["executor_id"], "actor-31");
    assert_eq!(original["events"][0]["observer_id"], "actor-32");
    assert_eq!(original["events"][0]["case_id"], "case-17");
    let empty = wire(&read(&c.db, Some(&roster), Some(cursor)));
    assert_eq!(empty["status"], "delta");
    assert_eq!(empty["events"], json!([]));
    assert_eq!(fs::read(&path).unwrap(), before);
    println!("first full IDs actor-31/actor-32/case-17, same-roster delta empty");

    drop(c.db);
    let db = Ledger::open_existing(&path).unwrap();
    let restarted = fs::read(&path).unwrap();
    type SavedIds = Vec<(String, NonZeroU64)>;
    let (saved_generation, saved_actors, saved_cases): (NonZeroU64, SavedIds, SavedIds) =
        serde_json::from_slice(&fs::read(registration_file).unwrap()).unwrap();
    let saved_actors: Vec<_> = saved_actors
        .iter()
        .rev()
        .map(|(name, id)| (name.as_str(), *id))
        .collect();
    let saved_cases: Vec<_> = saved_cases
        .iter()
        .map(|(name, id)| (name.as_str(), *id))
        .collect();
    let restored_binding = DocumentReadbackHostRosterBinding::from_trusted_registration(
        &owner,
        scope,
        saved_generation,
        &saved_actors,
        &saved_cases,
    )
    .unwrap();
    let mut changed_model =
        adapter_catalog("fixture-model-b").map(|(principal, _, id)| (principal, id));
    changed_model.reverse();
    let restored = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        scope,
        restored_binding,
        &changed_model,
        &cases,
    )
    .unwrap();
    assert_eq!(wire(&read(&db, Some(&restored), None)), original);
    assert_eq!(wire(&read(&db, Some(&restored), Some(cursor))), empty);
    println!(
        "reloaded registered binding and reversed live input with a different fixture model; full and delta unchanged"
    );

    let swapped = [("worker", public(32)), ("audit", public(31))];
    let relabeled = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        scope,
        restored_binding,
        &swapped,
        &cases,
    );
    assert!(relabeled.is_none());
    let old_delta = wire(&read(&db, relabeled.as_ref(), Some(cursor)));
    let new_full = wire(&read(&db, relabeled.as_ref(), None));
    assert_eq!(
        old_delta, unavailable,
        "the old cursor must not continue under a different roster"
    );
    assert_eq!(
        new_full, unavailable,
        "a fresh request must not relabel an unchanged registration"
    );
    let relabeled_case = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        scope,
        restored_binding,
        &actors,
        &[("due-01", public(18))],
    );
    assert!(relabeled_case.is_none());
    assert_eq!(wire(&read(&db, relabeled_case.as_ref(), None)), unavailable);
    assert_eq!(
        wire(&read(&db, relabeled_case.as_ref(), Some(cursor))),
        unavailable
    );
    let model_as_principal = [("fixture-model-b", public(31)), ("audit", public(32))];
    assert!(
        DocumentReadbackHostRoster::from_trusted_adapter(
            &owner,
            scope,
            restored_binding,
            &model_as_principal,
            &cases,
        )
        .is_none()
    );

    let different_binding = DocumentReadbackHostRosterBinding::from_trusted_registration(
        &owner, scope, generation, &swapped, &cases,
    )
    .unwrap();
    let changed = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        scope,
        different_binding,
        &swapped,
        &cases,
    )
    .unwrap();
    assert_eq!(wire(&read(&db, Some(&changed), Some(cursor))), unavailable);

    let rotated_binding = DocumentReadbackHostRosterBinding::from_trusted_registration(
        &owner,
        scope,
        public(8),
        &actors,
        &cases,
    )
    .unwrap();
    let rotated = DocumentReadbackHostRoster::from_trusted_adapter(
        &owner,
        scope,
        rotated_binding,
        &actors,
        &cases,
    )
    .unwrap();
    assert_eq!(wire(&read(&db, Some(&rotated), Some(cursor))), unavailable);
    let reset = read(&db, Some(&rotated), None);
    assert_eq!(wire(&reset), original);
    assert_eq!(
        wire(&read(&db, Some(&rotated), reset.resume_cursor())),
        empty
    );
    let regranted = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        scope,
        Window {
            from: 24,
            until: 80,
        },
    );
    let read_regranted = |after| {
        wire(&db.document_readback_host_response(
            &owner,
            scope,
            Some(&regranted),
            Some(&rotated),
            after,
            25,
        ))
    };
    assert_eq!(read_regranted(reset.resume_cursor()), unavailable);
    assert_eq!(read_regranted(None), original);
    assert_eq!(
        wire(&db.document_readback_host_response(
            &owner,
            scope,
            None,
            Some(&rotated),
            reset.resume_cursor(),
            25
        )),
        unavailable,
    );
    let renewed = DocumentReadbackScope {
        registration_id: "roster-registration-q",
        ..scope
    };
    assert!(
        DocumentReadbackHostRoster::from_trusted_adapter(
            &owner,
            renewed,
            rotated_binding,
            &actors,
            &cases,
        )
        .is_none()
    );
    assert_eq!(fs::read(&path).unwrap(), restarted);
    println!(
        "swapped actor IDs and remapped case hidden; changed binding and generation reject old cursor"
    );

    db.revoke_wiki_access_at(&caller("source"), "g", 26)
        .unwrap();
    let withdrawn = fs::read(&path).unwrap();
    let read_withdrawn = |after| {
        wire(&db.document_readback_host_response(
            &owner,
            scope,
            Some(&consent),
            Some(&rotated),
            after,
            26,
        ))
    };
    assert_eq!(read_withdrawn(None), unavailable);
    assert_eq!(read_withdrawn(reset.resume_cursor()), unavailable);
    assert_eq!(fs::read(&path).unwrap(), withdrawn);
    println!(
        "consent and source withdrawal remain unavailable; readback left the ledger bytes unchanged"
    );
}

#[test]
fn document_readback_snapshot_resumes_only_the_authorized_device_history() {
    use DocumentReadbackSnapshot::{Delta, Full, Gone, Unavailable};

    let owner = caller("viewer");
    let scope = DocumentReadbackScope {
        registration_id: "registration-p",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        scope,
        Window {
            from: 24,
            until: 40,
        },
    );
    let entry = DocumentReadbackEntry {
        seq: 41,
        execution_id: "team:op-1",
        retain_until: 28,
    };
    let empty = DocumentReadbackWindow {
        scope,
        retained_after: 40,
        through_seq: 40,
        measured_at: "2030-01-01T00:00:00Z",
        entries: &[],
    };
    let pending = published();
    let entries = [entry, entry];
    let feed = DocumentReadbackWindow {
        through_seq: 41,
        measured_at: "2030-01-01T00:00:01Z",
        entries: &entries,
        ..empty
    };
    let read = |db: &Ledger,
                w: &DocumentReadbackWindow<'_>,
                after: Option<&DocumentReadbackCursor>,
                now| {
        db.document_readback_snapshot(&owner, scope, Some(&consent), Some(w), after, now)
            .unwrap()
    };
    assert_eq!(read(&pending.db, &feed, None, 25), Unavailable);

    let confirmed = published();
    assert_eq!(status(&confirmed, true)["status"], "verified");
    let path = confirmed
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("team.sqlite3");
    let ledger_bytes = || fs::read(&path).unwrap();
    assert!(!confirmed.dir.path().join("team.sqlite3-wal").exists());
    let before = ledger_bytes();
    let Full(base) = read(&confirmed.db, &empty, None, 25) else {
        panic!("expected an authorized empty baseline");
    };
    assert!(base.events.is_empty());
    let Full(full) = read(&confirmed.db, &feed, None, 25) else {
        panic!("expected a confirmed full readback");
    };
    let Delta(delta) = read(&confirmed.db, &feed, Some(&base.cursor), 25) else {
        panic!("expected an increment from the baseline");
    };
    assert_eq!(full, delta);
    assert_eq!(full.cursor.seq, 41);
    assert_eq!(full.cursor.device_id, "mac-a");
    assert_eq!(full.cursor.measured_at, "2030-01-01T00:00:01Z");
    assert_eq!(full.retained_after, 40);
    let [event] = full.events.as_slice() else {
        panic!("expected exactly one receipt")
    };
    assert_eq!(event.seq, 41);
    assert_eq!(
        event.readback.receipt.observation.execution_id,
        entry.execution_id
    );
    assert_eq!(event.readback.receipt.observed_at, 24);
    assert_eq!(
        event.readback,
        confirmed
            .db
            .document_readback(&owner, scope, Some(&consent), entry.execution_id, 25)
            .unwrap()
            .unwrap(),
    );
    println!("full equals after_seq=40, replay collapses at seq=41, original observation=24");

    let gap_entries = [DocumentReadbackEntry { seq: 42, ..entry }];
    let gap = DocumentReadbackWindow {
        through_seq: 42,
        entries: &gap_entries,
        ..feed
    };
    assert_eq!(
        read(&confirmed.db, &gap, Some(&base.cursor), 25),
        Unavailable
    );
    let unverified = [
        entry,
        DocumentReadbackEntry {
            seq: 42,
            execution_id: "team:missing",
            ..entry
        },
    ];
    assert_eq!(
        read(
            &confirmed.db,
            &DocumentReadbackWindow {
                entries: &unverified,
                ..gap
            },
            Some(&base.cursor),
            25,
        ),
        Unavailable,
        "a valid earlier entry must not leak from an unverifiable window",
    );
    let conflicted = [
        entry,
        DocumentReadbackEntry {
            execution_id: "different",
            ..entry
        },
    ];
    assert_eq!(
        read(
            &confirmed.db,
            &DocumentReadbackWindow {
                entries: &conflicted,
                ..feed
            },
            None,
            25
        ),
        Unavailable
    );
    let stale = DocumentReadbackWindow {
        measured_at: empty.measured_at,
        ..feed
    };
    assert_eq!(
        read(&confirmed.db, &stale, Some(&full.cursor), 25),
        Unavailable
    );
    assert_eq!(
        read(&confirmed.db, &empty, Some(&full.cursor), 25),
        Unavailable
    );
    assert_eq!(
        confirmed
            .db
            .document_readback_snapshot(&owner, scope, Some(&consent), None, None, 25)
            .unwrap(),
        Unavailable
    );
    assert_eq!(ledger_bytes(), before);

    // Reconstruct the external input from a fixture file after reopening the
    // synthetic ledger. The client retains the cursor from the earlier call.
    let journal = confirmed.dir.path().join("mock-readback-window.json");
    fs::write(
        &journal,
        serde_json::to_vec(&(
            feed.retained_after,
            feed.through_seq,
            feed.measured_at,
            entry.seq,
            entry.execution_id,
            entry.retain_until,
        ))
        .unwrap(),
    )
    .unwrap();
    drop(confirmed.db);
    let db = Ledger::open_existing(&path).unwrap();
    let reopened = ledger_bytes();
    let (retained_after, through_seq, measured_at, seq, execution_id, retain_until): (
        u64,
        u64,
        String,
        u64,
        String,
        i64,
    ) = serde_json::from_slice(&fs::read(journal).unwrap()).unwrap();
    let restored = DocumentReadbackWindow {
        scope,
        retained_after,
        through_seq,
        measured_at: &measured_at,
        entries: &[DocumentReadbackEntry {
            seq,
            execution_id: &execution_id,
            retain_until,
        }],
    };
    assert_eq!(read(&db, &restored, None, 25), Full(full.clone()));
    let Delta(resumed) = read(&db, &restored, Some(&full.cursor), 25) else {
        panic!("expected a valid resume position");
    };
    assert_eq!(resumed.cursor, full.cursor);
    assert!(resumed.events.is_empty());

    // Retention and withdrawal are separate observations of the fake clock.
    let later = DocumentReadbackWindow {
        measured_at: "2030-01-01T00:00:02Z",
        ..restored
    };
    assert_eq!(read(&db, &later, Some(&base.cursor), 28), Gone);
    let Full(relisted) = read(&db, &later, None, 28) else {
        panic!("gone must allow a full refresh");
    };
    assert!(relisted.events.is_empty());
    assert_eq!((relisted.retained_after, relisted.cursor.seq), (41, 41));
    let Delta(pruned) = read(&db, &later, Some(&full.cursor), 28) else {
        panic!("the latest cursor can still resume");
    };
    assert_eq!(pruned, relisted);
    let compacted = DocumentReadbackWindow {
        retained_after: 41,
        entries: &[],
        ..later
    };
    assert_eq!(read(&db, &compacted, Some(&base.cursor), 28), Gone);
    assert_eq!(read(&db, &compacted, None, 28), Full(relisted));
    println!(
        "restart resumes seq=41; a gap is unavailable; retention gives gone and a full refresh"
    );

    let other_mac = DocumentReadbackScope {
        source_device: "mac-b",
        ..scope
    };
    let other_consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        other_mac,
        Window {
            from: 24,
            until: 40,
        },
    );
    let read_other = |window, after| {
        db.document_readback_snapshot(
            &owner,
            other_mac,
            Some(&other_consent),
            Some(window),
            after,
            25,
        )
        .unwrap()
    };
    let other_empty = DocumentReadbackWindow {
        scope: other_mac,
        ..empty
    };
    assert!(matches!(read_other(&other_empty, None), Full(page) if page.events.is_empty()));
    assert_eq!(read_other(&other_empty, Some(&full.cursor)), Unavailable);
    let wrong_device_receipt = DocumentReadbackWindow {
        scope: other_mac,
        ..restored
    };
    assert_eq!(read_other(&wrong_device_receipt, None), Unavailable);
    assert_eq!(
        db.document_readback_snapshot(&owner, scope, None, Some(&restored), Some(&full.cursor), 26)
            .unwrap(),
        Unavailable
    );
    let renewed = DocumentReadbackScope {
        registration_id: "registration-q",
        ..scope
    };
    let new_consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        renewed,
        Window {
            from: 26,
            until: 40,
        },
    );
    let query_renewed = |window, after| {
        db.document_readback_snapshot(&owner, renewed, Some(&new_consent), Some(window), after, 26)
            .unwrap()
    };
    assert_eq!(query_renewed(&restored, None), Unavailable);
    let renewed_history = DocumentReadbackWindow {
        scope: renewed,
        ..restored
    };
    assert_eq!(
        query_renewed(&renewed_history, Some(&full.cursor)),
        Unavailable
    );
    assert_eq!(query_renewed(&renewed_history, None), Unavailable);
    let renewed_empty = DocumentReadbackWindow {
        scope: renewed,
        ..empty
    };
    let Full(renewed_baseline) = query_renewed(&renewed_empty, None) else {
        panic!("a new registration can open an empty history");
    };
    assert!(renewed_baseline.events.is_empty());
    assert_eq!(ledger_bytes(), reopened);

    db.revoke_wiki_access_at(&caller("source"), "g", 26)
        .unwrap();
    let withdrawn = ledger_bytes();
    assert_eq!(read(&db, &restored, None, 26), Unavailable);
    assert_eq!(read(&db, &restored, Some(&full.cursor), 26), Unavailable);
    assert_eq!(ledger_bytes(), withdrawn);
    assert_eq!(
        db.execution_status(&owner, entry.execution_id)
            .unwrap()
            .target,
        TargetSettlement::Confirmed
    );
    println!("withdrawal and re-registration hide old receipts, including an empty delta");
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

#[test]
fn local_host_readback_reloads_authority_and_retries_unacknowledged_pages() {
    use std::{
        io::{BufRead, BufReader, Write, pipe},
        path::Path,
        process::{Child, ChildStdout, Command, Stdio},
    };

    struct Bridge {
        child: Child,
        request: std::io::PipeWriter,
        control: std::process::ChildStdin,
        reply: BufReader<ChildStdout>,
        last_wire: String,
        sequence: u64,
        session: Value,
    }

    impl Bridge {
        fn start(dir: &Path, session: Value) -> Self {
            let (input, request) = pipe().unwrap();
            let mut child = Command::new("/bin/sh")
                .current_dir(dir)
                .args([
                    "-c",
                    r#"exec 3<&0 0<&2 2>/dev/null; exec "$1" bridge --stdio"#,
                    "host-readback-test",
                    env!("CARGO_BIN_EXE_agent-collaboration-baseline"),
                ])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(input)
                .spawn()
                .unwrap();
            let mut control = child.stdin.take().unwrap();
            writeln!(control, "{session}").unwrap();
            let reply = BufReader::new(child.stdout.take().unwrap());
            Self {
                child,
                request,
                control,
                reply,
                last_wire: String::new(),
                sequence: 0,
                session,
            }
        }

        fn read(&mut self, now: i64, context: &Value, accepted_reply: Option<u64>) -> Value {
            self.sequence += 1;
            let expected = json!({"protocol":"cottage.document-readback.v1"});
            let frame = json!({
                "sequence":self.sequence, "session_id":self.session["session_id"], "now":now,
                "expected":expected, "context":context, "accepted_reply":accepted_reply
            });
            writeln!(self.control, "{frame}").unwrap();
            writeln!(self.request, "{expected}").unwrap();
            self.last_wire.clear();
            assert_ne!(
                self.reply.read_line(&mut self.last_wire).unwrap(),
                0,
                "no host response"
            );
            serde_json::from_str(&self.last_wire).unwrap()
        }

        fn record_wire(&self, name: &str) {
            if let Some(dir) = std::env::var_os("C9_HOST_WIRE_DIR") {
                fs::write(
                    Path::new(&dir).join(format!("{name}.json")),
                    &self.last_wire,
                )
                .unwrap();
            }
        }

        fn finish(self) {
            let Self {
                mut child,
                request,
                control,
                ..
            } = self;
            drop(request);
            drop(control);
            assert!(child.wait().unwrap().success());
        }
    }

    let mut c = published();
    let original = fs::read(c.dir.path().join("schedule.md")).unwrap();
    let (e, mut frame) = readback_frame(&c, true);
    frame["observer"]["measurement"] = json!({
        "device_id":"mac-a","measured_at":"2030-01-01T00:00:01Z","retain_until":55
    });
    assert_eq!(send(&c, &e, &frame)["status"], "verified");
    assert_eq!(c.count("document_readback_events"), 1);

    let mut phone = c.session.clone();
    phone["device_id"] = json!("phone");
    phone["session_id"] = json!("fixture-readback");
    let registration_path = c.dir.path().join("synthetic-registration.json");
    let basis = json!({
        "id":"fixture-registration", "owner":"viewer", "reader_device":"phone",
        "source_device":"mac-a", "physical_id":"workspace", "window":{"from":23,"until":150},
        "generation":7,
        "roster":{"actors":[["worker",31],["audit",32]],"cases":[["due-01",17]]}
    });
    fs::write(&registration_path, basis.to_string()).unwrap();
    let resolve_context = || {
        json!({
            "registration":serde_json::from_slice::<Value>(&fs::read(&registration_path).unwrap()).unwrap(),
            "current":{"actors":[["audit",32],["worker",31]],"cases":[["due-01",17]]},
            "consent":{"registration_id":"fixture-registration","window":{"from":24,"until":100}}
        })
    };
    let context = resolve_context();
    let unavailable = json!({"status":"unavailable"});
    let gone = json!({"status":"gone"});
    let event = json!({
        "kind":"readback","seq":1,"measured_at":"2030-01-01T00:00:01Z","observed_at":24,
        "executor_id":"actor-31","observer_id":"actor-32","case_id":"case-17","source_revision":2,
        "ref":{"device_id":"mac-a","seq":1}
    });
    let single = json!({
        "status":"full","device_id":"mac-a","seq":1,"retained_after":0,
        "measured_at":"2030-01-01T00:00:01Z","events":[event]
    });
    let ledger_path = c.dir.path().join("team.sqlite3");
    let mut host = Bridge::start(c.dir.path(), phone.clone());
    let before = fs::read(&ledger_path).unwrap();
    assert_eq!(host.read(25, &Value::Null, None), unavailable);
    let first = host.read(25, &context, None);
    assert_eq!(first, single);
    host.record_wire("first");
    // The first reply was lost. No acknowledgment means a fresh full.
    let retried_full = host.read(25, &context, None);
    assert_eq!(retried_full, single);
    host.record_wire("retry-full");
    let full_reply = host.sequence;
    assert_eq!(fs::read(&ledger_path).unwrap(), before);
    assert_eq!(c.count("document_readback_events"), 1);

    let mut retention = Bridge::start(c.dir.path(), phone.clone());
    assert_eq!(retention.read(25, &context, None), single);
    let retained_reply = retention.sequence;
    confirm_next_measured_readback(&mut c);
    let before = fs::read(&ledger_path).unwrap();
    let delta = host.read(38, &context, Some(full_reply));
    let mut second = event.clone();
    second["seq"] = json!(2);
    second["ref"]["seq"] = json!(2);
    second["observed_at"] = json!(37);
    second["measured_at"] = json!("2030-01-01T00:00:05Z");
    assert_eq!(
        delta,
        json!({
            "status":"delta","device_id":"mac-a","seq":2,"retained_after":0,
            "measured_at":"2030-01-01T00:00:05Z","events":[second]
        })
    );
    host.record_wire("delta");
    // Losing a nonempty reply doesn't move past the acknowledged position.
    assert_eq!(host.read(38, &context, Some(full_reply)), delta);
    host.record_wire("retry-delta");
    let accepted = host.sequence;
    let empty = host.read(38, &context, Some(accepted));
    assert_eq!(
        empty,
        json!({
            "status":"delta","device_id":"mac-a","seq":2,"retained_after":0,
            "measured_at":"2030-01-01T00:00:05Z","events":[]
        })
    );
    host.record_wire("empty");
    let delta_reply = host.sequence;
    let mut wrong_reader = context.clone();
    wrong_reader["registration"]["reader_device"] = json!("phone-2");
    assert_eq!(host.read(38, &wrong_reader, Some(delta_reply)), unavailable);
    assert_eq!(host.read(38, &context, Some(delta_reply)), unavailable);
    let mut wrong_physical = context.clone();
    wrong_physical["registration"]["physical_id"] = json!("other-physical");
    let mut switched = phone.clone();
    switched["physical_id"] = json!("other-physical");
    let mut changed_host = Bridge::start(c.dir.path(), switched);
    assert_eq!(changed_host.read(38, &wrong_physical, None), unavailable);
    changed_host.finish();

    let full = host.read(38, &context, None);
    assert_eq!(full["events"], json!([event, second]));
    host.record_wire("full");
    let latest = host.sequence;
    assert_eq!(host.read(38, &Value::Null, Some(latest)), unavailable);
    host.record_wire("unavailable");
    assert_eq!(host.read(38, &context, Some(latest)), unavailable);
    let mut drift = context.clone();
    drift["current"]["actors"] = json!([["audit", 31], ["worker", 32]]);
    assert_eq!(host.read(38, &drift, None), unavailable);
    let mut wrong_consent = context.clone();
    wrong_consent["consent"]["registration_id"] = json!("previous-registration");
    assert_eq!(host.read(38, &wrong_consent, None), unavailable);
    assert_eq!(fs::read(&ledger_path).unwrap(), before);
    host.finish();

    // The trusted parent reloads its approved baseline on restart. An old
    // pipe's reply number cannot resume on the new pipe.
    let mut restarted = Bridge::start(c.dir.path(), phone.clone());
    assert_eq!(
        restarted.read(38, &resolve_context(), Some(latest)),
        unavailable
    );
    assert_eq!(restarted.read(38, &resolve_context(), None), full);
    let mut incumbent = context.clone();
    incumbent["registration"]["generation"] = json!(8);
    incumbent["consent"]["window"]["from"] = json!(37);
    let prior = restarted.sequence;
    assert_eq!(restarted.read(38, &incumbent, Some(prior)), unavailable);
    let only_current = restarted.read(38, &incumbent, None);
    assert_eq!(only_current["retained_after"], 1);
    assert_eq!(only_current["events"], json!([second]));
    assert_eq!(only_current["status"], "full");
    restarted.record_wire("current");
    assert_eq!(fs::read(&ledger_path).unwrap(), before);
    restarted.finish();

    assert_eq!(retention.read(90, &context, Some(retained_reply)), gone);
    retention.record_wire("gone");
    let end_of_history = retention.read(90, &context, None);
    assert_eq!(end_of_history["status"], "full");
    assert_eq!(end_of_history["retained_after"], 2);
    assert_eq!(end_of_history["events"], json!([]));
    retention.record_wire("retained-full");
    assert_eq!(retention.read(89, &context, None), unavailable);
    assert_eq!(retention.read(100, &context, None), unavailable);
    retention.finish();

    let request = json!({"protocol":"cottage.document-readback.v1"});
    let control = json!({"sequence":1, "session_id":phone["session_id"], "expected":request,
                        "now":38, "context":context});
    let forged_stdin = json!({"protocol":"cottage.document-readback.v1", "accepted_reply":1});
    assert_eq!(
        run_at(
            c.dir.path(),
            &phone,
            std::slice::from_ref(&control),
            &[forged_stdin]
        ),
        std::slice::from_ref(&unavailable)
    );
    let no_ledger = tempfile::tempdir().unwrap();
    assert_eq!(
        run_at(no_ledger.path(), &phone, &[control], &[request]),
        std::slice::from_ref(&unavailable)
    );
    assert!(!no_ledger.path().join("team.sqlite3").exists());

    let mut held = Bridge::start(c.dir.path(), phone);
    assert_eq!(held.read(38, &context, None), full);
    let end = held.sequence;
    c.db.revoke_wiki_access_at(&caller("source"), "g", 39)
        .unwrap();
    let withdrawn = fs::read(&ledger_path).unwrap();
    assert_eq!(held.read(39, &context, Some(end)), unavailable);
    assert_eq!(held.read(39, &context, None), unavailable);
    assert_eq!(fs::read(&ledger_path).unwrap(), withdrawn);
    assert_eq!(c.count("document_readback_events"), 2);
    assert_eq!(c.count("effect_receipts"), 2);
    assert_eq!(
        fs::read(c.dir.path().join("schedule.md")).unwrap(),
        original
    );
    held.finish();

    println!(
        "FD3 host read: one current fact, exact retry, no duplicate events, old scope hidden, retention recovered, no ledger write"
    );
}

#[path = "support/readback_catalog.rs"]
mod catalog_regression;

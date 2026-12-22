use agent_collaboration_baseline::{team_wire::*, *};
use serde_json::Value;

fn vectors() -> Value {
    serde_json::from_str(include_str!("../fixtures/team-v1.json")).unwrap()
}

#[test]
fn wire_v1() {
    let cases = vectors();
    for (kind, n, allow) in [("valid", 3, true), ("invalid", 5, false)] {
        let group = cases[kind].as_array().unwrap();
        assert_eq!(group.len(), n);
        for (i, case) in group.iter().enumerate() {
            let encoded = serde_json::to_vec(case).unwrap();
            assert_eq!(decode(&encoded).is_ok(), allow, "{kind}[{i}]");
        }
    }
}

fn envelope(i: usize) -> TeamEnvelopeV1 {
    decode(&serde_json::to_vec(&vectors()["valid"][i]).unwrap()).unwrap()
}

#[test]
fn closed_shape_and_calendar() {
    let schema: Value = serde_json::from_str(include_str!("../contracts/team-v1.json")).unwrap();
    let valid = &vectors()["valid"][0];
    assert_eq!(
        valid.as_object().unwrap().len(),
        schema["required"].as_array().unwrap().len()
    );
    for key in schema["required"].as_array().unwrap() {
        let mut omitted = valid.clone();
        assert!(
            omitted
                .as_object_mut()
                .unwrap()
                .remove(key.as_str().unwrap())
                .is_some()
        );
        assert!(decode(&serde_json::to_vec(&omitted).unwrap()).is_err());
    }
    for (field, v) in [
        ("device_id", "$(cmd)"),
        ("project_id", "a/b"),
        ("case_id", ".."),
        ("room_id", "x\n"),
        ("actor_id", ""),
        ("role_id", "admin"),
        ("source_digest", &"F".repeat(64)),
        ("draft_digest", "a"),
        ("expires_at", "2026-02-29T00:00:00Z"),
        ("expires_at", "2026-06-31T00:00:00Z"),
        ("expires_at", "2026-01-01T00:00:00+00:00"),
        ("expires_at", "2026-01-01T24:00:00Z"),
        ("extra", "x"),
        ("decision", "approve"),
        ("action", "handoff_offer"),
    ] {
        let mut changed = valid.clone();
        changed[field] = v.into();
        assert!(
            decode(&serde_json::to_vec(&changed).unwrap()).is_err(),
            "{field}"
        );
    }
    for field in ["revision", "assignment_epoch"] {
        for number in [
            serde_json::json!(0),
            serde_json::json!(-1),
            serde_json::json!(1.2),
        ] {
            let mut changed = valid.clone();
            changed[field] = number;
            assert!(decode(&serde_json::to_vec(&changed).unwrap()).is_err());
        }
    }
    let mut null = valid.clone();
    null["decision"] = Value::Null;
    assert!(decode(&serde_json::to_vec(&null).unwrap()).is_err());
    let duplicate = valid
        .to_string()
        .replacen('{', "{\"action\":\"prepare\",", 1);
    assert!(decode(duplicate.as_bytes()).is_err());
    let mut e = envelope(1);
    e.expires_at = "2028-02-29T23:59:59Z".into();
    validate(&e).unwrap();
    for role in ["researcher", "reviewer", "executor", "observer"] {
        e.role_id = role.into();
        assert!(validate(&e).is_err());
    }
    e.role_id = "owner".into();
    e.decision = None;
    assert!(validate(&e).is_err());
}

fn session(owner: &FixtureCaller) -> Session<'_> {
    Session {
        actor: owner,
        device: "mac-a",
        role: "owner",
        assignment_epoch: 1,
        utc: "2026-12-22T00:00:00Z",
        now: 10,
    }
}

fn setup(
    path: &std::path::Path,
    until: i64,
) -> (Ledger, ProjectScope, SourceObservation, WikiGrant) {
    let mut db = Ledger::open(path).unwrap();
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let author = FixtureCaller::from_trusted_adapter("source");
    let session = session(&owner);
    let window = Window {
        from: 1,
        until: 100,
    };
    let location = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: WikiScope {
            owner: "source".into(),
            document: "deadline".into(),
            case_id: "due-01".into(),
            purpose: "plan".into(),
        },
    };
    let grant = |id: &str| WikiGrant {
        id: id.into(),
        scope: location.wiki.clone(),
        principal: "viewer".into(),
        operation: WikiOperation::Read,
        window,
    };
    db.create_case(
        &owner,
        &CaseSpec {
            scope: location.wiki.clone(),
            target: "schedule.md".into(),
            window,
            max_source_age: 50,
        },
    )
    .unwrap();
    let mut original = grant("read");
    original.window.until = until;
    db.grant_wiki_access(&author, &original).unwrap();
    let event = SourceObservation {
        document: "deadline".into(),
        revision: 2,
        observed_at: 5,
        effective: window,
        body: "2026-12-27".into(),
    };
    db.record_source(&author, &event).unwrap();
    let prepare = envelope(0);
    assert!(db.admit_team_request(&session, &prepare).is_err());
    db.bind_project_case(&owner, &location, 6).unwrap();
    db.share_project_source(&author, &location, MemoryKind::Shared, &event, 7)
        .unwrap();
    let replacement = grant("replacement");
    (db, location, event, replacement)
}

#[test]
fn operation_identity_and_revoked_replay() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, location, event, replacement) = setup(&path, 100);
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let author = FixtureCaller::from_trusted_adapter("source");
    let session = session(&owner);
    let prepare = envelope(0);
    assert!(db.admit_team_request(&session, &envelope(1)).is_err());
    for s in [
        Session {
            assignment_epoch: 2,
            ..session
        },
        Session {
            actor: &author,
            ..session
        },
        Session {
            role: "executor",
            ..session
        },
        Session {
            device: "mac-b",
            ..session
        },
        Session {
            utc: &prepare.expires_at,
            ..session
        },
    ] {
        assert!(db.admit_team_request(&s, &prepare).is_err());
    }
    for i in 0..3 {
        assert_eq!(
            db.admit_team_request(&session, &envelope(i)).unwrap(),
            Admission::New
        );
    }
    let mut changed = prepare.clone();
    changed.expires_at = "2026-12-28T00:00:00Z".into();
    assert!(matches!(
        db.admit_team_request(&session, &changed),
        Err(WireError::Conflict)
    ));
    changed.request_id = "new".into();
    changed.draft_digest = "a".repeat(64);
    assert!(matches!(
        db.admit_team_request(&session, &changed),
        Err(WireError::Conflict)
    ));
    changed.draft_digest = prepare.draft_digest.clone();
    changed.target_digest = "b".repeat(64);
    assert!(matches!(
        db.admit_team_request(&session, &changed),
        Err(WireError::Conflict)
    ));
    changed.target_digest = prepare.target_digest.clone();
    changed.target_id = "elsewhere".into();
    assert!(db.admit_team_request(&session, &changed).is_err());
    let mut moved = envelope(2);
    moved.device_id = "mac-b".into();
    moved.request_id = "moved".into();
    assert!(matches!(
        db.admit_team_request(
            &Session {
                device: "mac-b",
                ..session
            },
            &moved
        ),
        Err(WireError::Conflict)
    ));
    for (action, id) in [(Action::Inspect, "inspect"), (Action::Cancel, "cancel")] {
        let mut next = envelope(2);
        next.action = action;
        next.request_id = id.into();
        assert_eq!(
            db.admit_team_request(&session, &next).unwrap(),
            Admission::New
        );
    }
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    for i in 0..3 {
        assert_eq!(
            db.admit_team_request(&session, &envelope(i)).unwrap(),
            Admission::Replay
        );
    }
    db.revoke_wiki_access_at(&author, "read", 11).unwrap();
    let session = Session { now: 14, ..session };
    for i in 0..3 {
        assert!(db.admit_team_request(&session, &envelope(i)).is_err());
    }
    db.grant_wiki_access(&author, &replacement).unwrap();
    assert!(db.admit_team_request(&session, &prepare).is_err());
    db.share_project_source(&author, &location, MemoryKind::Shared, &event, 13)
        .unwrap();
    assert!(db.admit_team_request(&session, &prepare).is_err());
    let mut status = envelope(2);
    status.request_id = "other-status".into();
    assert!(db.admit_team_request(&session, &status).is_err());
    let sql = rusqlite::Connection::open(path).unwrap();
    for table in [
        "case_approvals",
        "execution_outbox",
        "claims",
        "cost_receipts",
        "effect_receipts",
    ] {
        let n: i64 = sql
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 0, "{table}");
    }
}

#[test]
fn continuous_reshare_keeps_operation_identity() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, loc, mut event, _) = setup(&path, 100);
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let author = FixtureCaller::from_trusted_adapter("source");
    let s = session(&owner);
    let prepare = envelope(0);
    assert_eq!(db.admit_team_request(&s, &prepare).unwrap(), Admission::New);
    db.share_project_source(&author, &loc, MemoryKind::Shared, &event, 12)
        .unwrap();
    // Refresh before expiry. The operation is still available beyond
    // the first observation's horizon if coverage never lapsed.
    event.observed_at = 50;
    db.record_source(&author, &event).unwrap();
    db.share_project_source(&author, &loc, MemoryKind::Shared, &event, 50)
        .unwrap();
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    let s = Session { now: 57, ..s };
    assert_eq!(
        db.admit_team_request(&s, &prepare).unwrap(),
        Admission::Replay
    );
    for (action, id) in [(Action::Status, "status"), (Action::Cancel, "cancel")] {
        let mut e = envelope(2);
        e.action = action;
        e.request_id = id.into();
        assert_eq!(db.admit_team_request(&s, &e).unwrap(), Admission::New);
        assert_eq!(db.admit_team_request(&s, &e).unwrap(), Admission::Replay);
    }
}

#[test]
fn a_gap_cannot_be_repaired_by_resubmitting_identical_bytes() {
    for cause in ["grant", "source", "revoke", "correct", "conflict"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("db");
        let (mut db, loc, mut event, replacement) =
            setup(&path, if cause == "grant" { 15 } else { 100 });
        let owner = FixtureCaller::from_trusted_adapter("viewer");
        let author = FixtureCaller::from_trusted_adapter("source");
        let s = session(&owner);
        assert_eq!(
            db.admit_team_request(&s, &envelope(0)).unwrap(),
            Admission::New
        );
        db.grant_wiki_access(&author, &replacement).unwrap();
        db.share_project_source(&author, &loc, MemoryKind::Shared, &event, 12)
            .unwrap();
        match cause {
            "grant" => {}
            "revoke" => {
                db.revoke_wiki_access_at(&author, "read", 15).unwrap();
            }
            "correct" => {
                event.revision = 3;
            }
            "conflict" => {
                event.body = "2026-12-28".into();
            }
            _ => {}
        }
        event.observed_at = if cause == "source" { 56 } else { 16 };
        db.record_source(&author, &event).unwrap();
        if cause == "correct" {
            db.correct_project_source(&author, &loc, 2, &event, 16)
                .unwrap();
        } else {
            db.share_project_source(&author, &loc, MemoryKind::Shared, &event, event.observed_at)
                .unwrap();
        }
        drop(db);
        let mut db = Ledger::open_existing(&path).unwrap();
        let s = Session {
            now: event.observed_at + 1,
            ..s
        };
        assert!(db.admit_team_request(&s, &envelope(0)).is_err(), "{cause}");
        for action in [Action::Status, Action::Cancel] {
            let mut e = envelope(2);
            e.action = action;
            assert!(db.admit_team_request(&s, &e).is_err(), "{cause}");
        }
    }
}

#[test]
fn missing_source_breaks_the_operation_even_when_the_reference_survives() {
    for backfill in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("db");
        let (mut db, loc, mut event, _) = setup(&path, 100);
        let owner = FixtureCaller::from_trusted_adapter("viewer");
        let author = FixtureCaller::from_trusted_adapter("source");
        let s = session(&owner);
        let prepare = envelope(0);
        assert_eq!(db.admit_team_request(&s, &prepare).unwrap(), Admission::New);
        event.observed_at = 12;
        db.share_project_source(&author, &loc, MemoryKind::Shared, &event, 12)
            .unwrap();
        assert_eq!(
            db.project_memory(&owner, "team", "design", "plan", 16)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            db.resolve_case(&owner, "due-01", 16).unwrap(),
            Decision::Hold(HoldReason::MissingSource)
        );
        assert!(
            db.admit_team_request(&Session { now: 16, ..s }, &prepare)
                .is_err()
        );
        if !backfill {
            event.observed_at = 17;
        }
        db.record_source(&author, &event).unwrap();
        if !backfill {
            db.share_project_source(&author, &loc, MemoryKind::Shared, &event, 17)
                .unwrap();
        }
        drop(db);
        let mut db = Ledger::open_existing(&path).unwrap();
        let s = Session { now: 18, ..s };
        assert!(matches!(
            db.resolve_case(&owner, "due-01", 18),
            Ok(Decision::Ready(_))
        ));
        assert!(
            db.admit_team_request(&s, &prepare).is_err(),
            "backfill={backfill}"
        );
        for action in [
            Action::Prepare,
            Action::Decide,
            Action::Status,
            Action::Cancel,
        ] {
            let mut other = prepare.clone();
            other.action = action;
            other.request_id = format!("later-{action:?}");
            other.decision = (action == Action::Decide).then_some(Choice::Approve);
            assert!(db.admit_team_request(&s, &other).is_err(), "{action:?}");
        }
        let mut fresh = prepare;
        fresh.request_id = "fresh-request".into();
        fresh.operation_id = "fresh-operation".into();
        assert_eq!(db.admit_team_request(&s, &fresh).unwrap(), Admission::New);
    }
}

fn decision_from(device: &str, id: &str, choice: Choice) -> TeamEnvelopeV1 {
    let mut msg = envelope(1);
    msg.device_id = device.into();
    msg.request_id = id.into();
    msg.decision = Some(choice);
    msg
}

#[test]
fn separate_preparation_and_decision_devices() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, _, _, _) = setup(&path, 100);
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let mac = session(&owner);
    let phone = Session {
        device: "phone-a",
        ..mac
    };
    let other = Session {
        device: "phone-b",
        ..mac
    };
    let approve = decision_from(phone.device, "phone-choice", Choice::Approve);
    assert_eq!(
        db.admit_team_request(&mac, &envelope(0)).unwrap(),
        Admission::New
    );
    assert!(db.admit_team_request(&mac, &approve).is_err());
    // A rejected decision must not reserve the device slot.
    let mut bad = decision_from(other.device, "wrong-choice", Choice::Approve);
    bad.draft_digest = "a".repeat(64);
    assert!(db.admit_team_request(&other, &bad).is_err());
    let reused = decision_from(other.device, "request-1", Choice::Reject);
    assert!(db.admit_team_request(&other, &reused).is_err());
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    assert_eq!(
        db.admit_team_request(&phone, &approve).unwrap(),
        Admission::New
    );
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    assert_eq!(
        db.admit_team_request(&phone, &approve).unwrap(),
        Admission::Replay
    );
    assert_eq!(
        db.admit_team_request(&mac, &envelope(0)).unwrap(),
        Admission::Replay
    );
    for s in [&mac, &other] {
        for id in ["phone-choice", "replacement"] {
            assert!(
                db.admit_team_request(s, &decision_from(s.device, id, Choice::Approve))
                    .is_err()
            );
        }
        assert!(
            db.admit_team_request(s, &decision_from(s.device, "revoke", Choice::Revoke))
                .is_err()
        );
    }
    let mut takeover = envelope(0);
    takeover.request_id = "other-prepare".into();
    takeover.device_id = phone.device.into();
    assert!(db.admit_team_request(&phone, &takeover).is_err());
    let revoke = decision_from(phone.device, "revoke", Choice::Revoke);
    assert_eq!(
        db.admit_team_request(&phone, &revoke).unwrap(),
        Admission::New
    );
    for (id, action) in [("status", Action::Status), ("cancel", Action::Cancel)] {
        let mut m = envelope(2);
        m.request_id = id.into();
        m.action = action;
        assert_eq!(db.admit_team_request(&mac, &m).unwrap(), Admission::New);
        m.device_id = other.device.into();
        m.request_id = format!("other-{id}");
        assert!(db.admit_team_request(&other, &m).is_err());
    }
    let sql = rusqlite::Connection::open(path).unwrap();
    for table in [
        "case_approvals",
        "claims",
        "execution_outbox",
        "effect_receipts",
        "cost_receipts",
    ] {
        assert_eq!(
            sql.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
}

#[test]
fn concurrent_first_decisions_bind_exactly_one_authenticated_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, _, _, _) = setup(&path, 100);
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let mac = session(&owner);
    db.admit_team_request(&mac, &envelope(0)).unwrap();
    drop(db);
    let gate = std::sync::Barrier::new(2);
    let devices = ["phone-a", "phone-b"];
    let results = std::thread::scope(|scope| {
        let workers = devices.map(|device| {
            let mut worker = Ledger::open_existing(&path).unwrap();
            let gate = &gate;
            let s = Session { device, ..mac };
            scope.spawn(move || {
                let e = decision_from(device, device, Choice::Approve);
                gate.wait();
                worker.admit_team_request(&s, &e)
            })
        });
        workers.map(|w| w.join().unwrap())
    });
    assert_eq!(
        results
            .iter()
            .filter(|r| matches!(r, Ok(Admission::New)))
            .count(),
        1
    );
    let mut db = Ledger::open_existing(&path).unwrap();
    for (device, result) in devices.into_iter().zip(results) {
        let s = Session { device, ..mac };
        let retry = db.admit_team_request(&s, &decision_from(device, device, Choice::Approve));
        match result {
            Ok(Admission::New) => assert_eq!(retry.unwrap(), Admission::Replay),
            Err(WireError::Conflict) => assert!(matches!(retry, Err(WireError::Conflict))),
            other => panic!("unexpected admission: {other:?}"),
        }
    }
}

#[test]
fn failed_decision_insert_does_not_pin_the_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, _, _, _) = setup(&path, 100);
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let mac = session(&owner);
    db.admit_team_request(&mac, &envelope(0)).unwrap();
    let sql = rusqlite::Connection::open(&path).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER fail_request BEFORE INSERT ON team_requests
        BEGIN SELECT RAISE(ABORT,'simulated receipt failure'); END;",
    )
    .unwrap();
    let first = Session {
        device: "first",
        ..mac
    };
    let second = Session {
        device: "second",
        ..mac
    };
    let failed = decision_from(first.device, "first-choice", Choice::Approve);
    assert!(matches!(
        db.admit_team_request(&first, &failed),
        Err(WireError::Database(_))
    ));
    sql.execute_batch("DROP TRIGGER fail_request").unwrap();
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    let reject = decision_from(second.device, "second-choice", Choice::Reject);
    assert_eq!(
        db.admit_team_request(&second, &reject).unwrap(),
        Admission::New
    );
    assert!(db.admit_team_request(&first, &failed).is_err());
}

#[test]
fn old_receipts_remain_bound_to_their_original_device() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, _, _, _) = setup(&path, 100);
    let owner = FixtureCaller::from_trusted_adapter("viewer");
    let mac = session(&owner);
    let e = envelope(0);
    db.admit_team_request(&mac, &e).unwrap();
    drop(db);
    // Recreate the original v12 receipt tuple and absence of a device table.
    let legacy = serde_json::to_vec(&(
        &e.project_id,
        &e.room_id,
        &e.case_id,
        e.revision,
        e.assignment_epoch,
        &e.actor_id,
        &e.device_id,
        &e.role_id,
        &e.target_id,
        &e.source_digest,
        &e.target_digest,
        &e.draft_digest,
    ))
    .unwrap();
    let sql = rusqlite::Connection::open(&path).unwrap();
    for marker in ["agentcottage_v11", "agentcottage_v12"] {
        sql.create_scalar_function(
            marker,
            0,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8,
            |_| Ok(1),
        )
        .unwrap();
    }
    sql.execute_batch("DROP TABLE team_operation_devices")
        .unwrap();
    sql.execute(
        "UPDATE team_requests SET effect_digest=?1",
        [sha256(&legacy)],
    )
    .unwrap();
    drop(sql);
    let mut db = Ledger::open_existing(&path).unwrap();
    let phone = Session {
        device: "phone-a",
        ..mac
    };
    let different = decision_from(phone.device, "phone-choice", Choice::Approve);
    assert!(db.admit_team_request(&phone, &different).is_err());
    assert_eq!(db.admit_team_request(&mac, &e).unwrap(), Admission::Replay);
    assert_eq!(
        db.admit_team_request(&mac, &envelope(1)).unwrap(),
        Admission::New
    );
}

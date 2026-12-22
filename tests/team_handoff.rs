use agent_collaboration_baseline::*;
use std::path::Path;

fn actor(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

const TERM: Window = Window {
    from: 1,
    until: 100,
};

fn candidate(id: &str) -> AppointmentSpec {
    AppointmentSpec {
        id: id.into(),
        role_id: "executor".into(),
        principal: id.into(),
        connector: "link".into(),
        window: TERM,
    }
}
fn connection(id: &str) -> VerifiedConnection {
    VerifiedConnection::from_trusted_adapter(actor(id), actor("link"), "mac", 100, &["save"])
}

fn share(db: &mut Ledger, id: &str, time: i64) {
    let wiki = WikiScope {
        owner: "source".into(),
        document: id.into(),
        case_id: id.into(),
        purpose: "deadline".into(),
    };
    let location = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: wiki.clone(),
    };
    let event = SourceObservation {
        document: id.into(),
        revision: 1,
        observed_at: 5,
        effective: TERM,
        body: "private body".into(),
    };
    if time == 5 {
        db.create_case(
            &actor("owner"),
            &CaseSpec {
                scope: wiki.clone(),
                target: "schedule.md".into(),
                window: TERM,
                max_source_age: 70,
            },
        )
        .unwrap();
        db.bind_project_case(&actor("owner"), &location, 4).unwrap();
        db.record_source(&actor("source"), &event).unwrap();
    }
    db.grant_wiki_access(
        &actor("source"),
        &WikiGrant {
            id: format!("read-{id}-{time}"),
            principal: "owner".into(),
            scope: wiki,
            operation: WikiOperation::Read,
            window: Window { from: time, ..TERM },
        },
    )
    .unwrap();
    db.share_project_source(
        &actor("source"),
        &location,
        MemoryKind::Shared,
        &event,
        time,
    )
    .unwrap();
}
fn setup(path: &Path) -> (Ledger, AppointmentAuthority, Vec<EvidenceRef>) {
    let mut db = Ledger::open(path).unwrap();
    let owner = actor("owner");
    db.create_execution_budget(
        &owner,
        &ExecutionBudget {
            id: "period".into(),
            accountant: "accountant".into(),
            limit: 1,
        },
    )
    .unwrap();
    db.create_role(
        &owner,
        &RoleSpec {
            id: "executor".into(),
            purpose: "deadline".into(),
            target_id: "schedule.md".into(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            budget_id: "period".into(),
        },
    )
    .unwrap();
    let prior = db
        .appoint_team(&owner, &candidate("old"), &connection("old"), 1, 2)
        .unwrap();
    share(&mut db, "a", 5);
    share(&mut db, "b", 5);
    let refs = db
        .project_memory(&owner, "team", "design", "deadline", 6)
        .unwrap();
    assert_eq!(refs.len(), 2);
    (db, prior, refs)
}

#[test]
fn handoff_scope() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("ledger");
    let (mut db, prior, refs) = setup(&path);
    let owner = actor("owner");
    let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 7).unwrap();
    assert!(db.export_handoff(&actor("old"), &draft, 8).is_err());
    assert!(db.export_handoff(&owner, &draft, 6).is_err());
    let exported = serde_json::to_value(db.export_handoff(&owner, &draft, 8).unwrap()).unwrap();
    assert_eq!(exported["refs"].as_array().unwrap().len(), 2);
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../contracts/handoff-v1.json")).unwrap();
    let exact = |obj: &serde_json::Value, rule: &serde_json::Value| {
        assert_eq!(rule["additionalProperties"], false);
        let required = rule["required"].as_array().unwrap();
        assert_eq!(obj.as_object().unwrap().len(), required.len());
        for key in required {
            assert!(obj.get(key.as_str().unwrap()).is_some());
        }
    };
    exact(&exported, &schema);
    for item in exported["refs"].as_array().unwrap() {
        exact(item, &schema["properties"]["refs"]["items"]);
    }
    assert_eq!(exported["epoch"], 1);
    assert!(exported["execution_id"].is_null());
    assert!(!exported.to_string().contains("private body"));
    assert!(!exported.to_string().contains("read-b-5"));
    assert!(
        db.prepare_handoff(&owner, &prior, "a", &refs[1..], 8)
            .is_err()
    );
    for invalid in [
        "room",
        "purpose",
        "owner",
        "revision",
        "digest",
        "expiry",
        "duplicate",
    ] {
        let mut forged = refs.clone();
        match invalid {
            "room" => forged[1].room_id = "other".into(),
            "purpose" => forged[1].purpose = "other".into(),
            "owner" => forged[1].source_owner = "other".into(),
            "revision" => forged[1].revision += 1,
            "digest" => forged[1].digest[0] ^= 1,
            "expiry" => forged[1].expires_at += 1,
            _ => forged.push(refs[0].clone()),
        }
        assert!(
            db.prepare_handoff(&owner, &prior, "a", &forged, 8).is_err(),
            "{invalid}"
        );
    }
    db.revoke_wiki_access_at(&actor("source"), "read-b-5", 10)
        .unwrap();
    assert_eq!(
        db.project_memory(&owner, "team", "design", "deadline", 11)
            .unwrap(),
        refs[..1]
    );
    assert!(
        db.export_handoff(&owner, &draft, 11).is_err(),
        "one revoked reference must stop the entire handoff"
    );
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    share(&mut db, "b", 12);
    assert_eq!(
        db.project_memory(&owner, "team", "design", "deadline", 13)
            .unwrap(),
        refs
    );
    assert!(db.export_handoff(&owner, &draft, 13).is_err());
    let fresh = db.prepare_handoff(&owner, &prior, "a", &refs, 13).unwrap();
    db.export_handoff(&owner, &fresh, 14).unwrap();
    assert!(db.export_handoff(&owner, &fresh, 76).is_err());
    db.fence_appointment(&owner, "old", AppointmentFence::Suspend, 15)
        .unwrap();
    assert!(db.export_handoff(&owner, &fresh, 16).is_err());
}

#[cfg(unix)]
fn prepare_work(db: &mut Ledger) -> (ExecutionRequest, TargetSnapshot) {
    prepare_units(db, 1)
}
#[cfg(unix)]
fn prepare_units(db: &mut Ledger, units: i64) -> (ExecutionRequest, TargetSnapshot) {
    let owner = actor("owner");
    db.create_role(
        &owner,
        &RoleSpec {
            id: "observer".into(),
            purpose: "deadline".into(),
            target_id: "schedule.md".into(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            budget_id: "period".into(),
        },
    )
    .unwrap();
    db.appoint_team(
        &owner,
        &AppointmentSpec {
            role_id: "observer".into(),
            ..candidate("witness")
        },
        &VerifiedConnection::from_trusted_adapter(
            actor("witness"),
            actor("link"),
            "mac",
            100,
            &["readback"],
        ),
        0,
        6,
    )
    .unwrap();
    db.grant_appointment_start(
        &owner,
        "old",
        &CaseStartGrant {
            id: "grant".into(),
            case_id: "a".into(),
            principal: "old".into(),
            window: TERM,
        },
        7,
    )
    .unwrap();
    let target = TargetSnapshot {
        id: "schedule.md".into(),
        digest: sha256(b"22"),
    };
    let req = ExecutionRequest {
        id: "once".into(),
        case_id: "a".into(),
        approval_id: "approved".into(),
        native_target: NativeTarget {
            device: "mac".into(),
            provider: "test".into(),
            session: "run".into(),
            physical_id: "workspace".into(),
        },
    };
    db.approve_execution(
        &owner,
        &CaseApproval {
            id: req.approval_id.clone(),
            case_id: "a".into(),
            grant_id: "grant".into(),
            source: SourceVersion {
                revision: 1,
                digest: sha256(b"private body"),
            },
            target: target.clone(),
        },
        &ExecutionPlan {
            native_target: req.native_target.clone(),
            budget_id: "period".into(),
            max_units: units,
            observer: "witness".into(),
            effect_digest: sha256(b"27"),
        },
        8,
    )
    .unwrap();
    db.register_route(
        &actor("old"),
        &FixtureRoute {
            id: "route".into(),
            profile: "old".into(),
            target: req.native_target.clone(),
            access: RouteAccess::Execute,
            window: TERM,
        },
    )
    .unwrap();
    db.prepare_execution(&actor("old"), &req, &target, &["route"], 9)
        .unwrap();
    (req, target)
}

fn ask(db: &mut Ledger, case_id: &str, now: i64) {
    db.create_attention_question(
        &actor("owner"),
        &AttentionQuestion {
            id: "question".into(),
            case_id: case_id.into(),
            fact: "deadline".into(),
            routes: vec![AttentionRoute {
                id: "route".into(),
                endpoint: "desk".into(),
                source_owner: "source".into(),
                document: case_id.into(),
            }],
            witnesses: vec![],
        },
        now,
    )
    .unwrap();
}

#[test]
fn packet_waits_for_every_question() {
    for id in ["a", "b"] {
        let dir = tempfile::tempdir().unwrap();
        let (mut db, prior, refs) = setup(&dir.path().join("ledger"));
        let owner = actor("owner");
        let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 7).unwrap();
        ask(&mut db, id, 8);
        assert_eq!(
            db.resolve_case(&owner, id, 9).unwrap(),
            Decision::Hold(HoldReason::AttentionPending)
        );
        assert!(matches!(
            db.export_handoff(&owner, &draft, 9),
            Err(Error::DecisionHeld(HoldReason::AttentionPending))
        ));
        assert!(matches!(
            db.prepare_handoff(&owner, &prior, "a", &refs, 9),
            Err(Error::DecisionHeld(HoldReason::AttentionPending))
        ));
    }
}

#[cfg(unix)]
fn confirm_work(db: &mut Ledger, now: i64) {
    db.observe_execution_effect(
        &actor("witness"),
        &EffectObservation {
            execution_id: "once".into(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            target: TargetSnapshot {
                id: "schedule.md".into(),
                digest: sha256(b"27"),
            },
        },
        now,
    )
    .unwrap();
}

#[cfg(unix)]
#[test]
fn packet_distinguishes_readback_and_cost() {
    for (units, observed, paid, disputed) in [
        (1, true, false, false),
        (1, false, false, false),
        (1, false, true, false),
        (1, true, true, false),
        (0, true, false, false),
        (0, false, false, false),
        (1, true, true, true),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let (mut db, prior, refs) = setup(&dir.path().join("ledger"));
        let owner = actor("owner");
        let (req, target) = prepare_units(&mut db, units);
        db.consume_execution_start(&actor("old"), &req, &target, 10)
            .unwrap();
        if observed {
            confirm_work(&mut db, 11);
        }
        let mut report = CostReport {
            id: "cost".into(),
            execution_id: req.id.clone(),
            units,
        };
        if paid {
            db.settle_execution_cost(&actor("accountant"), &report, 12)
                .unwrap();
        }
        if disputed {
            report.id = "conflict".into();
            assert_eq!(
                db.settle_execution_cost(&actor("accountant"), &report, 13)
                    .unwrap(),
                CostAttempt::Disputed
            );
        }
        let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 14).unwrap();
        let packet = serde_json::to_value(db.export_handoff(&owner, &draft, 15).unwrap()).unwrap();
        eprintln!("packet {packet}");
        let mut items = vec!["review_required"];
        if !observed {
            items.push("await_independent_readback");
        }
        if (units > 0 && !paid) || disputed {
            items.push("await_cost_settlement");
        }
        assert_eq!(
            packet["execution_id"].as_str(),
            (items.len() > 1).then_some("once")
        );
        assert_eq!(packet["open_items"], serde_json::json!(items));
    }
}

#[cfg(unix)]
#[test]
fn packet_holds_multiple_unfinished_executions() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, prior, refs) = setup(&dir.path().join("ledger"));
    let owner = actor("owner");
    let (req, target) = prepare_work(&mut db);
    db.consume_execution_start(&actor("old"), &req, &target, 10)
        .unwrap();
    confirm_work(&mut db, 11);
    let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 12).unwrap();
    let second = ExecutionRequest {
        id: "twice".into(),
        approval_id: "second".into(),
        ..req
    };
    db.approve_execution(
        &owner,
        &CaseApproval {
            id: second.approval_id.clone(),
            case_id: "a".into(),
            grant_id: "grant".into(),
            source: SourceVersion {
                revision: 1,
                digest: sha256(b"private body"),
            },
            target: target.clone(),
        },
        &ExecutionPlan {
            native_target: second.native_target.clone(),
            budget_id: "period".into(),
            max_units: 0,
            observer: "witness".into(),
            effect_digest: sha256(b"27"),
        },
        13,
    )
    .unwrap();
    db.prepare_execution(&actor("old"), &second, &target, &["route"], 14)
        .unwrap();
    db.consume_execution_start(&actor("old"), &second, &target, 15)
        .unwrap();
    assert!(matches!(
        db.export_handoff(&owner, &draft, 16),
        Err(Error::CaseBusy)
    ));
    db.settle_execution_cost(
        &actor("accountant"),
        &CostReport {
            id: "cost".into(),
            execution_id: "once".into(),
            units: 1,
        },
        17,
    )
    .unwrap();
    let packet = serde_json::to_value(db.export_handoff(&owner, &draft, 18).unwrap()).unwrap();
    assert_eq!(packet["execution_id"], "twice");
    assert_eq!(
        packet["open_items"],
        serde_json::json!(["review_required", "await_independent_readback"])
    );
}

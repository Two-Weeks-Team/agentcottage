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

#[cfg(unix)]
#[test]
fn successor_accepts() {
    use team_bridge::TeamExtensions;
    let names = ["handoff_offer", "handoff_accept"];
    let caps = TeamExtensions::from_trusted_adapter(&names, &names);
    let missing = TeamExtensions::from_trusted_adapter(&names, &names[..1]);
    let owner = actor("owner");
    let old = actor("old");
    let next = actor("next");
    let cases = [
        "before_plan",
        "prepared",
        "start_after_cutoff",
        "started",
        "lost_start_reply",
        "cost_settled",
        "reopen_running",
        "unknown",
        "mismatch",
        "observed_pending_cost",
        "stop_after_offer",
        "stop_after_ack",
        "revoke_evidence",
        "revoke_role",
        "late_ack",
        "concurrent_accept",
    ];
    for scenario in cases {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("db");
        let (mut db, prior, refs) = setup(&path);
        let started = matches!(
            scenario,
            "started"
                | "lost_start_reply"
                | "cost_settled"
                | "reopen_running"
                | "unknown"
                | "mismatch"
                | "observed_pending_cost"
        );
        let work = (scenario != "before_plan").then(|| prepare_work(&mut db));
        let effect = EffectObservation {
            execution_id: "once".into(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            target: TargetSnapshot {
                id: "schedule.md".into(),
                digest: sha256(b"27"),
            },
        };
        let cost = CostReport {
            id: "cost".into(),
            execution_id: "once".into(),
            units: 1,
        };
        if started {
            let (req, target) = work.as_ref().unwrap();
            assert!(matches!(
                db.consume_execution_start(&old, req, target, 10),
                Ok(StartAttempt::Started(_))
            ));
            match scenario {
                "unknown" | "mismatch" => {
                    let finding = if scenario == "unknown" {
                        EffectFinding::Unknown("awaiting".into())
                    } else {
                        EffectFinding::Mismatch(sha256(b"26"))
                    };
                    db.record_execution_effect_report(
                        &actor("witness"),
                        &ExecutionEffectReport {
                            id: "report".into(),
                            execution_id: "once".into(),
                            device: "mac".into(),
                            physical_id: "workspace".into(),
                            target_id: "schedule.md".into(),
                            finding,
                        },
                        11,
                    )
                    .unwrap();
                }
                "observed_pending_cost" => {
                    db.observe_execution_effect(&actor("witness"), &effect, 11)
                        .unwrap();
                }
                "cost_settled" => {
                    db.settle_execution_cost(&actor("accountant"), &cost, 11)
                        .unwrap();
                }
                "reopen_running" => {
                    drop(db);
                    db = Ledger::open_existing(&path).unwrap();
                }
                _ => {}
            }
        }
        let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 12).unwrap();
        let packet = db.export_handoff(&owner, &draft, 13).unwrap();
        let pending = started && scenario != "observed_pending_cost";
        let value = serde_json::to_value(&packet).unwrap();
        let unsettled = started && scenario != "cost_settled";
        assert_eq!(
            value["execution_id"].as_str(),
            (pending || unsettled).then_some("once")
        );
        let mut items = vec!["review_required"];
        if pending {
            items.push("await_independent_readback");
        }
        if unsettled {
            items.push("await_cost_settlement");
        }
        assert_eq!(value["open_items"], serde_json::json!(items));
        let terms = HandoffTerms {
            id: "offer".into(),
            case_id: "a".into(),
            packet_digest: packet.digest(),
            successor: candidate("next"),
            max_units: if started { 0 } else { 1 },
        };
        assert!(
            db.handoff_offer(&missing, &owner, &draft, &terms, 14)
                .is_err()
        );
        let cutoff = db.handoff_offer(&caps, &owner, &draft, &terms, 14).unwrap();
        assert!(db.check_team_action(&old, &prior, "save", 15).is_err());
        assert!(
            db.appoint_team(
                &owner,
                &candidate("next"),
                &connection("next"),
                terms.max_units,
                15
            )
            .is_err()
        );
        if scenario == "stop_after_offer" {
            drop(db);
            db = Ledger::open_existing(&path).unwrap();
        }
        let accept =
            |db: &mut Ledger, t| db.handoff_accept(&caps, &next, &terms, &connection("next"), t);
        assert!(accept(&mut db, 15).is_err());
        if scenario == "start_after_cutoff" || scenario == "lost_start_reply" {
            let (req, target) = work.as_ref().unwrap();
            let delayed = db.consume_execution_start(&old, req, target, 15);
            if started {
                assert!(matches!(delayed, Ok(StartAttempt::Replay(_))))
            } else {
                assert!(delayed.is_err())
            }
        }
        db.acknowledge_appointment_connector(&actor("link"), &cutoff, 16)
            .unwrap();
        match scenario {
            "stop_after_ack" => {
                drop(db);
                db = Ledger::open_existing(&path).unwrap();
            }
            "revoke_evidence" => {
                db.revoke_wiki_access_at(&actor("source"), "read-b-5", 17)
                    .unwrap();
                share(&mut db, "b", 18);
            }
            "revoke_role" => {
                db.fence_appointment(&owner, "old", AppointmentFence::Offboard, 17)
                    .unwrap();
            }
            "late_ack" => {
                assert!(accept(&mut db, 15).is_err());
            }
            _ => {}
        }
        assert!(
            db.handoff_accept(&caps, &old, &terms, &connection("next"), 19)
                .is_err()
        );
        assert!(
            db.handoff_accept(&caps, &next, &terms, &connection("wrong"), 19)
                .is_err()
        );
        let mut changed = terms.clone();
        changed.max_units += 1;
        assert!(
            db.handoff_accept(&caps, &next, &changed, &connection("next"), 19)
                .is_err()
        );
        if scenario.starts_with("revoke") {
            assert!(accept(&mut db, 20).is_err());
            assert!(db.appointment_status(&owner, "next").is_err());
            eprintln!("{scenario}: held");
            continue;
        }
        let new = if scenario == "concurrent_accept" {
            let mut other = Ledger::open_existing(&path).unwrap();
            let barrier = std::sync::Barrier::new(2);
            std::thread::scope(|scope| {
                let one = scope.spawn(|| {
                    barrier.wait();
                    accept(&mut other, 20).unwrap()
                });
                barrier.wait();
                let two = accept(&mut db, 20).unwrap();
                assert_eq!(one.join().unwrap(), two);
                two
            })
        } else {
            accept(&mut db, 20).unwrap()
        };
        assert!(new.epoch > prior.epoch);
        drop(db);
        let mut db = Ledger::open_existing(&path).unwrap();
        assert_eq!(accept(&mut db, 21).unwrap(), new);
        assert!(db.check_team_action(&old, &prior, "save", 21).is_err());
        db.check_team_action(&next, &new, "save", 21).unwrap();
        let other_case = CaseStartGrant {
            id: "outside".into(),
            case_id: "b".into(),
            principal: "next".into(),
            window: TERM,
        };
        assert!(
            db.grant_appointment_start(&owner, "next", &other_case, 21)
                .is_err(),
            "supporting evidence must not expand the accepted case"
        );
        if let Some((req, target)) = work {
            assert!(
                db.consume_execution_start(&next, &req, &target, 21)
                    .is_err()
            );
            assert!(
                db.prepare_execution(
                    &next,
                    &ExecutionRequest {
                        id: "copy".into(),
                        ..req.clone()
                    },
                    &target,
                    &["route"],
                    21
                )
                .is_err()
            );
            let status = db.execution_status(&owner, "once").unwrap();
            if pending {
                // Even a fresh, independently approved zero-cost plan cannot
                // bypass a consumed start by choosing another request ID.
                db.grant_appointment_start(
                    &owner,
                    "next",
                    &CaseStartGrant {
                        id: "fresh".into(),
                        case_id: "a".into(),
                        principal: "next".into(),
                        window: TERM,
                    },
                    21,
                )
                .unwrap();
                db.register_route(
                    &next,
                    &FixtureRoute {
                        id: "next-route".into(),
                        profile: "next".into(),
                        target: req.native_target.clone(),
                        access: RouteAccess::Execute,
                        window: TERM,
                    },
                )
                .unwrap();
                db.approve_execution(
                    &owner,
                    &CaseApproval {
                        id: "fresh-approval".into(),
                        case_id: "a".into(),
                        grant_id: "fresh".into(),
                        source: SourceVersion {
                            revision: 1,
                            digest: sha256(b"private body"),
                        },
                        target: target.clone(),
                    },
                    &ExecutionPlan {
                        native_target: req.native_target.clone(),
                        budget_id: "period".into(),
                        max_units: 0,
                        observer: "witness".into(),
                        effect_digest: sha256(b"27"),
                    },
                    21,
                )
                .unwrap();
                let copy = ExecutionRequest {
                    id: "copy".into(),
                    approval_id: "fresh-approval".into(),
                    ..req.clone()
                };
                assert!(matches!(
                    db.prepare_execution(&next, &copy, &target, &["next-route"], 21),
                    Err(Error::CaseBusy)
                ));
            }
            if started {
                assert!(status.start.is_some());
                if pending {
                    assert!(matches!(
                        status.target,
                        TargetSettlement::InFlight | TargetSettlement::Held(_)
                    ))
                }
                let receipt = db
                    .observe_execution_effect(&actor("witness"), &effect, 22)
                    .unwrap();
                assert_eq!(matches!(receipt, EffectAttempt::Confirmed(_)), pending);
                assert!(matches!(
                    db.observe_execution_effect(&actor("witness"), &effect, 23),
                    Ok(EffectAttempt::Replay(_))
                ));
                db.settle_execution_cost(&actor("accountant"), &cost, 24)
                    .unwrap();
                assert!(matches!(
                    db.settle_execution_cost(&actor("accountant"), &cost, 25),
                    Ok(CostAttempt::Replay(_))
                ));
            } else {
                assert_eq!(status.target, TargetSettlement::Cancelled);
                assert_eq!(status.cost, CostSettlement::Released);
            }
        }
        let raw = rusqlite::Connection::open(&path).unwrap();
        for (table, expected) in [
            ("effect_receipts", i64::from(started)),
            ("cost_receipts", i64::from(started)),
            (
                "appointments WHERE role_id='executor' AND state='active'",
                1,
            ),
            ("claims WHERE request_id='copy'", 0),
        ] {
            assert_eq!(
                raw.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                    .get::<_, i64>(0))
                    .unwrap(),
                expected,
                "{scenario}"
            );
        }
        eprintln!("{scenario}: accepted");
    }
}

#[cfg(unix)]
#[test]
fn failed_admission_keeps_the_cutoff_and_creates_no_successor() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, prior, refs) = setup(&dir.path().join("ledger"));
    let owner = actor("owner");
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 7).unwrap();
    let terms = HandoffTerms {
        id: "over-limit".into(),
        case_id: "a".into(),
        packet_digest: db.export_handoff(&owner, &draft, 8).unwrap().digest(),
        successor: candidate("next"),
        max_units: 2,
    };
    let cutoff = db.handoff_offer(&caps, &owner, &draft, &terms, 9).unwrap();
    db.acknowledge_appointment_connector(&actor("link"), &cutoff, 10)
        .unwrap();
    assert!(matches!(
        db.handoff_accept(&caps, &actor("next"), &terms, &connection("next"), 11),
        Err(AssignmentError::Ledger(Error::BudgetExceeded))
    ));
    assert_eq!(
        db.appointment_status(&owner, "old").unwrap().state,
        AppointmentState::Suspended
    );
    assert!(db.appointment_status(&owner, "next").is_err());
}

#[cfg(unix)]
fn expiry_offer(path: &Path) -> (Ledger, team_bridge::TeamExtensions, HandoffTerms) {
    let (mut db, prior, _) = setup(path);
    let owner = actor("owner");
    let source = actor("source");
    let wiki = WikiScope {
        owner: "source".into(),
        document: "b".into(),
        case_id: "b".into(),
        purpose: "deadline".into(),
    };
    db.grant_wiki_access(
        &source,
        &WikiGrant {
            id: "short".into(),
            principal: "owner".into(),
            scope: wiki.clone(),
            operation: WikiOperation::Read,
            window: Window { from: 6, until: 40 },
        },
    )
    .unwrap();
    db.share_project_source(
        &source,
        &ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki,
        },
        MemoryKind::Shared,
        &SourceObservation {
            document: "b".into(),
            revision: 1,
            observed_at: 5,
            effective: TERM,
            body: "private body".into(),
        },
        7,
    )
    .unwrap();
    let refs = db
        .project_memory(&owner, "team", "design", "deadline", 8)
        .unwrap();
    assert_eq!(refs[1].case_id, "b");
    assert_eq!(refs[1].expires_at, 76);
    let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 8).unwrap();
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let terms = HandoffTerms {
        id: "expiry".into(),
        case_id: "a".into(),
        packet_digest: db.export_handoff(&owner, &draft, 9).unwrap().digest(),
        successor: candidate("next"),
        max_units: 1,
    };
    let cutoff = db.handoff_offer(&caps, &owner, &draft, &terms, 10).unwrap();
    db.acknowledge_appointment_connector(&actor("link"), &cutoff, 11)
        .unwrap();
    (db, caps, terms)
}

#[cfg(unix)]
#[test]
fn accepted_refs_keep_the_offered_expiry() {
    let owner = actor("owner");
    for (revoke, until) in [("read-b-5", 40), ("short", 76)] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("db");
        let (db, caps, terms) = expiry_offer(&path);
        db.revoke_wiki_access_at(&actor("source"), revoke, 12)
            .unwrap();
        drop(db);
        let mut db = Ledger::open_existing(&path).unwrap();
        assert!(matches!(
            db.resolve_case(&owner, "b", 13),
            Ok(Decision::Ready(_))
        ));
        let live = db
            .project_memory(&owner, "team", "design", "deadline", 13)
            .unwrap();
        assert_eq!(live[1].expires_at, until);
        let accept = |db: &mut Ledger, at| {
            db.handoff_accept(&caps, &actor("next"), &terms, &connection("next"), at)
        };
        let result = accept(&mut db, 13);
        eprintln!("b Ready, offered 76, current {until}, accept {result:?}");
        if until == 40 {
            assert!(
                matches!(result, Err(AssignmentError::Ledger(Error::SourceChanged))),
                "changing one supporting expiry must block the whole offer"
            );
            assert!(accept(&mut db, 14).is_err());
            assert!(db.appointment_status(&owner, "next").is_err());
            assert_eq!(
                db.appointment_status(&owner, "old").unwrap().state,
                AppointmentState::Suspended
            );
        } else {
            let authority = result.unwrap();
            drop(db);
            let mut db = Ledger::open_existing(&path).unwrap();
            assert_eq!(accept(&mut db, 14).unwrap(), authority);
        }
    }
}

#[cfg(unix)]
#[test]
fn a_later_read_grant_cannot_replace_the_publication_grants() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, caps, terms) = expiry_offer(&path);
    let source = actor("source");
    let owner = actor("owner");
    db.grant_wiki_access(
        &source,
        &WikiGrant {
            id: "later".into(),
            principal: "owner".into(),
            scope: WikiScope {
                owner: "source".into(),
                case_id: "b".into(),
                document: "b".into(),
                purpose: "deadline".into(),
            },
            operation: WikiOperation::Read,
            window: Window {
                from: 12,
                until: 100,
            },
        },
    )
    .unwrap();
    for id in ["short", "read-b-5"] {
        db.revoke_wiki_access_at(&source, id, 13).unwrap();
    }
    let decision = db.resolve_case(&owner, "b", 14).unwrap();
    assert!(matches!(
        decision,
        Decision::Hold(HoldReason::MissingSource)
    ));
    let result = db.handoff_accept(&caps, &actor("next"), &terms, &connection("next"), 14);
    eprintln!("only later grant remains, {decision:?}, accept {result:?}");
    assert!(result.is_err());
    assert_eq!(
        db.appointment_status(&owner, "old").unwrap().state,
        AppointmentState::Suspended
    );
    assert!(db.appointment_status(&owner, "next").is_err());
}

#[cfg(unix)]
#[test]
fn lost_acceptance_reply_after_source_refresh() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, caps, terms) = expiry_offer(&path);
    let next = actor("next");
    let owner = actor("owner");
    let first = db
        .handoff_accept(&caps, &next, &terms, &connection("next"), 12)
        .unwrap();
    share(&mut db, "b", 13);
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    let retry = db.handoff_accept(&caps, &next, &terms, &connection("next"), 14);
    eprintln!("first {first:?}, same terms after republish and reopen {retry:?}");
    assert_eq!(retry.unwrap(), first);
    assert!(
        db.handoff_accept(&caps, &actor("other"), &terms, &connection("next"), 15)
            .is_err()
    );
    assert!(
        db.handoff_accept(&caps, &next, &terms, &connection("other"), 15)
            .is_err()
    );
    let weak = VerifiedConnection::from_trusted_adapter(
        actor("next"),
        actor("link"),
        "mac",
        100,
        &["read"],
    );
    assert!(matches!(
        db.handoff_accept(&caps, &next, &terms, &weak, 15),
        Err(AssignmentError::MissingCapability)
    ));
    let expired = VerifiedConnection::from_trusted_adapter(
        actor("next"),
        actor("link"),
        "mac",
        15,
        &["save"],
    );
    assert!(matches!(
        db.handoff_accept(&caps, &next, &terms, &expired, 15),
        Err(AssignmentError::ConnectionExpired)
    ));
    let mut changed = terms.clone();
    changed.packet_digest[0] ^= 1;
    assert!(
        db.handoff_accept(&caps, &next, &changed, &connection("next"), 15)
            .is_err()
    );
    changed = terms.clone();
    changed.successor.id = "replacement".into();
    assert!(
        db.handoff_accept(&caps, &next, &changed, &connection("next"), 15)
            .is_err()
    );
    assert!(
        db.handoff_accept(&caps, &next, &terms, &connection("next"), 11)
            .is_err()
    );
    db.revoke_wiki_access_at(&actor("source"), "read-b-13", 16)
        .unwrap();
    db.revoke_wiki_access_at(&actor("source"), "read-b-5", 16)
        .unwrap();
    db.revoke_wiki_access_at(&actor("source"), "short", 16)
        .unwrap();
    assert_eq!(
        db.handoff_accept(&caps, &next, &terms, &connection("next"), 17)
            .unwrap(),
        first
    );
    assert!(
        db.project_memory(&owner, "team", "design", "deadline", 17)
            .unwrap()
            .iter()
            .all(|r| r.case_id != "b")
    );
    let sql = rusqlite::Connection::open(&path).unwrap();
    let state: (i64, i64, i64) = sql
        .query_row(
            "SELECT accepted_at,(SELECT count(*) FROM appointments WHERE role_id='executor'),
                (SELECT count(*) FROM appointment_grants WHERE appointment_id='next')
         FROM team_offers WHERE id='expiry'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(state, (12, 2, 0));
    db.fence_appointment(&owner, "next", AppointmentFence::Offboard, 18)
        .unwrap();
    assert!(
        db.handoff_accept(&caps, &next, &terms, &connection("next"), 19)
            .is_err()
    );
}

#[cfg(unix)]
fn observer_transfer(
    path: &Path,
    accepted: &str,
) -> (
    Ledger,
    AppointmentAuthority,
    ExecutionRequest,
    TargetSnapshot,
) {
    let (mut db, _, refs) = setup(path);
    let (req, target) = prepare_work(&mut db);
    let owner = actor("owner");
    db.consume_execution_start(&actor("old"), &req, &target, 10)
        .unwrap();
    // For the cross-case check the original observer was already
    // offboarded. The interim observer was never assigned this execution.
    let witness = if accepted == "b" {
        replace_witness(&mut db)
    } else {
        db.appointment_status(&owner, "witness").unwrap().authority
    };
    let selection = refs
        .into_iter()
        .filter(|r| r.case_id == accepted)
        .collect::<Vec<_>>();
    let draft = db
        .prepare_handoff(&owner, &witness, accepted, &selection, 11)
        .unwrap();
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let terms = HandoffTerms {
        id: "observer-offer".into(),
        case_id: accepted.into(),
        packet_digest: db.export_handoff(&owner, &draft, 12).unwrap().digest(),
        successor: AppointmentSpec {
            role_id: "observer".into(),
            ..candidate("reader")
        },
        max_units: 0,
    };
    let cut = db.handoff_offer(&caps, &owner, &draft, &terms, 13).unwrap();
    db.acknowledge_appointment_connector(&actor("link"), &cut, 14)
        .unwrap();
    let connection = VerifiedConnection::from_trusted_adapter(
        actor("reader"),
        actor("link"),
        "mac",
        100,
        &["readback"],
    );
    let next = db
        .handoff_accept(&caps, &actor("reader"), &terms, &connection, 15)
        .unwrap();
    (db, next, req, target)
}

#[cfg(unix)]
#[test]
fn scoped_observer_readback() {
    for accepted in ["b", "a"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger");
        let (mut db, next, req, _) = observer_transfer(&path, accepted);
        let result = db.authorize_execution_readback(&actor("owner"), &req.id, &next, 16);
        eprintln!("accepted {accepted}, readback a {result:?}");
        assert_eq!(result.is_ok(), accepted == "a");
        let sql = rusqlite::Connection::open(&path).unwrap();
        let count: i64 = sql
            .query_row("SELECT count(*) FROM team_readbacks", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, i64::from(accepted == "a"));
        let result = db.observe_execution_effect(
            &actor("reader"),
            &EffectObservation {
                execution_id: req.id,
                device: "mac".into(),
                physical_id: "workspace".into(),
                target: TargetSnapshot {
                    id: "schedule.md".into(),
                    digest: sha256(b"27"),
                },
            },
            17,
        );
        assert_eq!(result.is_ok(), accepted == "a");
    }
}

#[cfg(unix)]
#[test]
fn scoped_observer_plan() {
    for accepted in ["b", "a"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ledger");
        let (mut db, _, req, target) = observer_transfer(&path, accepted);
        let approval = CaseApproval {
            id: "fresh".into(),
            case_id: "a".into(),
            grant_id: "grant".into(),
            source: SourceVersion {
                revision: 1,
                digest: sha256(b"private body"),
            },
            target,
        };
        let plan = ExecutionPlan {
            native_target: req.native_target,
            budget_id: "period".into(),
            max_units: 0,
            observer: "reader".into(),
            effect_digest: sha256(b"27"),
        };
        let result = db.approve_execution(&actor("owner"), &approval, &plan, 16);
        eprintln!("accepted {accepted}, observer plan a {result:?}");
        assert_eq!(result.is_ok(), accepted == "a");
        let sql = rusqlite::Connection::open(&path).unwrap();
        for table in ["team_plan_observers", "case_approvals"] {
            let count: i64 = sql
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 1 + i64::from(accepted == "a"));
        }
    }
}

#[cfg(unix)]
#[test]
fn pending_offer_cleanup_preserves_work() {
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let owner = actor("owner");
    let connector = actor("link");
    for started in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("ledger");
        let (mut db, prior, refs) = setup(&path);
        let (req, target) = prepare_work(&mut db);
        if started {
            assert!(matches!(
                db.consume_execution_start(&actor("old"), &req, &target, 10),
                Ok(StartAttempt::Started(_))
            ));
        }
        let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 12).unwrap();
        let mut terms = HandoffTerms {
            id: "pending".into(),
            case_id: "a".into(),
            packet_digest: db.export_handoff(&owner, &draft, 13).unwrap().digest(),
            successor: candidate("next"),
            max_units: 0,
        };
        if !started {
            terms.successor.window.until = 16;
        }
        let suspension = db.handoff_offer(&caps, &owner, &draft, &terms, 14).unwrap();
        db.acknowledge_appointment_connector(&connector, &suspension, 15)
            .unwrap();
        if started {
            db.revoke_wiki_access_at(&actor("source"), "read-b-5", 16)
                .unwrap();
        }
        let before = db.execution_status(&owner, &req.id).unwrap();
        if started {
            assert_eq!(before.target, TargetSettlement::InFlight);
        } else {
            assert_eq!(before.target, TargetSettlement::Cancelled);
            assert_eq!(before.cost, CostSettlement::Released);
        }
        let cutoff = db
            .fence_appointment(&owner, "old", AppointmentFence::Offboard, 17)
            .unwrap();
        db.acknowledge_appointment_connector(&connector, &cutoff, 18)
            .unwrap();
        drop(db);
        let db = Ledger::open_existing(&path).unwrap();
        let prior = db.appointment_status(&owner, "old").unwrap();
        assert_eq!(prior.state, AppointmentState::Offboarded);
        assert_eq!(prior.connector, ConnectorStatus::Revoked { at: 18 });
        assert_eq!(before, db.execution_status(&owner, &req.id).unwrap());
        let sql = rusqlite::Connection::open(&path).unwrap();
        let pending: bool = sql.query_row(
            "SELECT successor IS NULL AND accepted_at IS NULL FROM team_offers WHERE id='pending'",
            [], |r| r.get(0),
        ).unwrap();
        assert!(pending);
        let closed: bool = sql
            .query_row(
                "SELECT execution_closed FROM claims WHERE request_id=?1",
                [&req.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(closed, !started);
    }
}

#[cfg(unix)]
#[test]
fn explicit_reoffer_after_expired_offer_preserves_unfinished_work() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("ledger");
    let (mut db, first, refs) = setup(&path);
    let owner = actor("owner");
    let link = actor("link");
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let (req, target) = prepare_work(&mut db);
    assert!(matches!(
        db.consume_execution_start(&actor("old"), &req, &target, 10),
        Ok(StartAttempt::Started(_))
    ));
    let original = db.execution_status(&owner, &req.id).unwrap();
    assert_eq!(original.target, TargetSettlement::InFlight);
    assert_eq!(original.cost, CostSettlement::Unreported);
    assert_eq!(
        original.start.as_ref().unwrap().authority.as_ref(),
        Some(&first)
    );

    let draft = db.prepare_handoff(&owner, &first, "a", &refs, 11).unwrap();
    let mut expired = HandoffTerms {
        id: "initial".into(),
        case_id: "a".into(),
        packet_digest: db.export_handoff(&owner, &draft, 12).unwrap().digest(),
        successor: candidate("unfilled"),
        max_units: 0,
    };
    expired.successor.window.until = 16;
    let stop = db
        .handoff_offer(&caps, &owner, &draft, &expired, 13)
        .unwrap();
    db.acknowledge_appointment_connector(&link, &stop, 14)
        .unwrap();
    let sql =
        rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let first_record = || {
        sql.query_row(
            "SELECT binding,offered_at,successor,accepted_at FROM team_offers
         WHERE id='initial' AND predecessor='old' AND case_id='a'",
            [],
            |r| {
                Ok((
                    r.get::<_, Vec<u8>>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, Option<i64>>(3)?,
                ))
            },
        )
        .unwrap()
    };
    let count = |query: &str| sql.query_row(query, [], |r| r.get::<_, i64>(0)).unwrap();
    let earlier = first_record();
    assert_eq!((earlier.1, &earlier.2, earlier.3), (13, &None, None));
    let end = db
        .fence_appointment(&owner, "old", AppointmentFence::Offboard, 17)
        .unwrap();
    db.acknowledge_appointment_connector(&link, &end, 18)
        .unwrap();
    let old = db.appointment_status(&owner, "old").unwrap();
    assert_eq!(old.state, AppointmentState::Offboarded);
    assert_eq!(old.connector, ConnectorStatus::Revoked { at: 18 });

    let interim = db
        .appoint_team(&owner, &candidate("interim"), &connection("interim"), 0, 19)
        .unwrap();
    assert_eq!(
        db.appointment_status(&owner, "interim").unwrap().state,
        AppointmentState::Active
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM team_offers WHERE accepted_at IS NOT NULL"),
        0
    );
    assert_eq!(db.execution_status(&owner, &req.id).unwrap(), original);
    eprintln!(
        "정식 재임명 후 명시 수락 0건, 기존 실행 상태 {:?}",
        original.target
    );

    let selected: Vec<_> = db
        .project_memory(&owner, "team", "design", "deadline", 20)
        .unwrap()
        .into_iter()
        .filter(|item| item.case_id == "a")
        .collect();
    assert_eq!(selected.len(), 1);
    let fresh = db
        .prepare_handoff(&owner, &interim, "a", &selected, 21)
        .unwrap();
    let packet = db.export_handoff(&owner, &fresh, 22).unwrap();
    let view = serde_json::to_value(&packet).unwrap();
    assert_eq!(view["epoch"], interim.assignment_epoch().unwrap());
    assert_eq!(view["execution_id"], req.id);
    assert_eq!(
        view["open_items"],
        serde_json::json!([
            "review_required",
            "await_independent_readback",
            "await_cost_settlement"
        ])
    );
    let next = HandoffTerms {
        id: "renewed".into(),
        case_id: "a".into(),
        packet_digest: packet.digest(),
        successor: candidate("final"),
        max_units: 0,
    };
    let cut = db.handoff_offer(&caps, &owner, &fresh, &next, 23).unwrap();
    db.acknowledge_appointment_connector(&link, &cut, 24)
        .unwrap();
    assert_eq!(
        count("SELECT COUNT(*) FROM team_offers WHERE accepted_at IS NOT NULL"),
        0
    );
    let accepted = db
        .handoff_accept(&caps, &actor("final"), &next, &connection("final"), 25)
        .unwrap();
    let previous = db.appointment_status(&owner, "interim").unwrap();
    assert_eq!(previous.state, AppointmentState::Offboarded);
    db.acknowledge_appointment_connector(&link, &previous.cutoff.unwrap(), 26)
        .unwrap();
    drop(db);
    let db = Ledger::open_existing(&path).unwrap();
    // role_epoch follows the role. The historical authority and cutoff stay fixed.
    assert_eq!(old.role_epoch, interim.epoch);
    assert_eq!(
        db.appointment_status(&owner, "old").unwrap(),
        AppointmentStatus {
            role_epoch: accepted.epoch,
            ..old
        }
    );
    assert!(db.pending_connector_revocations(&link).unwrap().is_empty());
    let current = db.appointment_status(&owner, "final").unwrap();
    assert_eq!(current.state, AppointmentState::Active);
    assert_eq!(current.authority, accepted);
    assert_eq!(current.role_epoch, accepted.epoch);
    assert!(accepted.epoch > interim.epoch && interim.epoch > first.epoch);
    assert_eq!(first_record(), earlier);
    assert_eq!(count("SELECT COUNT(*) FROM team_offers"), 2);
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM team_offers WHERE id='renewed' AND predecessor='interim' AND successor='final' AND case_id='a' AND accepted_at=25"
        ),
        1
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM team_offer_refs WHERE offer='initial'"),
        2
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM team_offer_refs WHERE offer='renewed'"),
        1
    );
    assert_eq!(
        count("SELECT COUNT(*) FROM appointments WHERE role_id='executor' AND state='active'"),
        1
    );
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM appointment_grants WHERE appointment_id IN ('interim','final')"
        ),
        0
    );
    assert_eq!(db.execution_status(&owner, &req.id).unwrap(), original);
    assert_eq!(count("SELECT COUNT(*) FROM execution_outbox"), 1);
    assert_eq!(
        count("SELECT COUNT(*) FROM claims WHERE request_id='once' AND execution_closed=0"),
        1
    );
    assert_eq!(count("SELECT COUNT(*) FROM effect_receipts"), 0);
    assert_eq!(count("SELECT COUNT(*) FROM cost_receipts"), 0);
    eprintln!(
        "재개 후 명시 수락 1건, 활성 후임 1명, assignment_epoch {}, 이전 제안 미수락, 기존 실행 {:?}, 미확인 점유 1건, 효과·비용 영수증 0건",
        accepted.assignment_epoch().unwrap(),
        original.target
    );
}

#[cfg(unix)]
fn replace_witness(db: &mut Ledger) -> AppointmentAuthority {
    let owner = actor("owner");
    let cut = db
        .fence_appointment(&owner, "witness", AppointmentFence::Offboard, 11)
        .unwrap();
    db.acknowledge_appointment_connector(&actor("link"), &cut, 11)
        .unwrap();
    db.appoint_team(
        &owner,
        &AppointmentSpec {
            role_id: "observer".into(),
            ..candidate("interim-reader")
        },
        &VerifiedConnection::from_trusted_adapter(
            actor("interim-reader"),
            actor("link"),
            "mac",
            100,
            &["readback"],
        ),
        0,
        11,
    )
    .unwrap()
}

#[cfg(unix)]
#[test]
fn transfer_guard_keeps_other_case_readable() {
    for replacement in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (mut db, _, refs) = setup(&dir.path().join("db"));
        let owner = actor("owner");
        let (req, target) = prepare_work(&mut db);
        db.consume_execution_start(&actor("old"), &req, &target, 10)
            .unwrap();
        let prior = if replacement {
            let prior = replace_witness(&mut db);
            db.authorize_execution_readback(&owner, &req.id, &prior, 11)
                .unwrap();
            prior
        } else {
            db.appointment_status(&owner, "witness").unwrap().authority
        };
        let draft = db
            .prepare_handoff(&owner, &prior, "b", &refs[1..], 12)
            .unwrap();
        let names = ["handoff_offer", "handoff_accept"];
        let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
        let terms = HandoffTerms {
            id: "transfer".into(),
            case_id: "b".into(),
            packet_digest: db.export_handoff(&owner, &draft, 12).unwrap().digest(),
            successor: AppointmentSpec {
                role_id: "observer".into(),
                ..candidate("next-reader")
            },
            max_units: 0,
        };
        let before = db
            .appointment_status(&owner, &prior.appointment_id)
            .unwrap();
        let outcome = db.handoff_offer(&caps, &owner, &draft, &terms, 13);
        eprintln!("other case, replacement {replacement}: {outcome:?}");
        assert!(matches!(outcome, Err(Error::CaseBusy)));
        assert_eq!(
            db.appointment_status(&owner, &prior.appointment_id)
                .unwrap(),
            before
        );
        assert_eq!(
            db.execution_status(&owner, "once").unwrap().target,
            TargetSettlement::InFlight
        );
        db.observe_execution_effect(
            &actor(&prior.appointment_id),
            &EffectObservation {
                execution_id: req.id,
                device: "mac".into(),
                physical_id: "workspace".into(),
                target: TargetSnapshot {
                    id: "schedule.md".into(),
                    digest: sha256(b"27"),
                },
            },
            14,
        )
        .unwrap();
        db.handoff_offer(&caps, &owner, &draft, &terms, 15).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn transfer_guard_rechecks_questions_on_accept() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, caps, terms) = expiry_offer(&dir.path().join("db"));
    ask(&mut db, "b", 12);
    assert!(matches!(
        db.handoff_accept(&caps, &actor("next"), &terms, &connection("next"), 13),
        Err(AssignmentError::Ledger(Error::DecisionHeld(
            HoldReason::AttentionPending
        )))
    ));
    assert!(db.appointment_status(&actor("owner"), "next").is_err());
    assert_eq!(
        db.appointment_status(&actor("owner"), "old").unwrap().state,
        AppointmentState::Suspended
    );
}

#[cfg(unix)]
#[test]
fn transfer_guard_receipt_outlives_case_only_while_assignment_is_current() {
    for accepted in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("db");
        let (mut db, prior, refs) = setup(&path);
        let owner = actor("owner");
        let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 7).unwrap();
        let names = ["handoff_offer", "handoff_accept"];
        let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
        let mut terms = HandoffTerms {
            id: "term".into(),
            case_id: "a".into(),
            packet_digest: db.export_handoff(&owner, &draft, 8).unwrap().digest(),
            successor: candidate("next"),
            max_units: 1,
        };
        terms.successor.window.until = 120;
        let conn = VerifiedConnection::from_trusted_adapter(
            actor("next"),
            actor("link"),
            "mac",
            130,
            &["save"],
        );
        let stop = db.handoff_offer(&caps, &owner, &draft, &terms, 9).unwrap();
        db.acknowledge_appointment_connector(&actor("link"), &stop, 10)
            .unwrap();
        let claim =
            |db: &mut Ledger, now| db.handoff_accept(&caps, &actor("next"), &terms, &conn, now);
        let first = accepted.then(|| claim(&mut db, 11).unwrap());
        drop(db);
        let mut db = Ledger::open_existing(&path).unwrap();
        assert!(db.resolve_case(&owner, "a", 100).is_err());
        if let Some(first) = first {
            assert_eq!(claim(&mut db, 100).unwrap(), first);
            assert!(
                db.handoff_accept(&caps, &actor("next"), &terms, &connection("other"), 101)
                    .is_err()
            );
            assert!(claim(&mut db, 120).is_err());
        } else {
            assert!(claim(&mut db, 100).is_err());
            assert!(db.appointment_status(&owner, "next").is_err());
        }
    }
}

#[cfg(unix)]
#[test]
fn transfer_snapshot_preserves_later_closure() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, prior, refs) = setup(&dir.path().join("db"));
    let owner = actor("owner");
    let (req, target) = prepare_units(&mut db, 0);
    db.consume_execution_start(&actor("old"), &req, &target, 10)
        .unwrap();
    let draft = db.prepare_handoff(&owner, &prior, "a", &refs, 11).unwrap();
    let names = ["handoff_offer", "handoff_accept"];
    let caps = team_bridge::TeamExtensions::from_trusted_adapter(&names, &names);
    let packet = db.export_handoff(&owner, &draft, 11).unwrap();
    let terms = HandoffTerms {
        id: "snapshot".into(),
        case_id: "a".into(),
        packet_digest: packet.digest(),
        successor: candidate("next"),
        max_units: 0,
    };
    let stop = db.handoff_offer(&caps, &owner, &draft, &terms, 12).unwrap();
    db.acknowledge_appointment_connector(&actor("link"), &stop, 13)
        .unwrap();
    db.record_execution_effect_report(
        &actor("witness"),
        &ExecutionEffectReport {
            id: "absence".into(),
            execution_id: req.id.clone(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            target_id: "schedule.md".into(),
            finding: EffectFinding::AuthoritativeAbsence("verified".into()),
        },
        14,
    )
    .unwrap();
    let next = db
        .handoff_accept(&caps, &actor("next"), &terms, &connection("next"), 15)
        .unwrap();
    assert_eq!(
        serde_json::to_value(&packet).unwrap()["execution_id"],
        req.id
    );
    assert_eq!(
        db.execution_status(&owner, &req.id).unwrap().target,
        TargetSettlement::Absent
    );
    let fresh = db.prepare_handoff(&owner, &next, "a", &refs, 16).unwrap();
    let view = serde_json::to_value(db.export_handoff(&owner, &fresh, 16).unwrap()).unwrap();
    assert_eq!(view["open_items"], serde_json::json!(["review_required"]));
    assert!(view["execution_id"].is_null());
}

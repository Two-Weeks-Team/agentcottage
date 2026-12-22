use agent_collaboration_baseline::*;
use std::fs;

fn role(id: &str) -> RoleSpec {
    RoleSpec {
        id: id.into(),
        purpose: "deadline".into(),
        target_id: "schedule.md".into(),
        device: "mac-a".into(),
        physical_id: "workspace".into(),
        budget_id: "period".into(),
    }
}

#[test]
fn role_policy() {
    let matrix = [
        ("researcher", [true, true, false, false, false]),
        ("reviewer", [true, true, false, false, false]),
        ("executor", [false, false, true, false, false]),
        ("observer", [false, false, false, true, false]),
    ];
    let actions = ["read", "propose", "save", "readback", "approve"];
    for (id, expected) in matrix {
        let policy = RolePolicy::new(role(id)).expect("registered team role");
        assert_eq!(policy.spec(), &role(id));
        for (action, allowed) in actions.into_iter().zip(expected) {
            assert_eq!(policy.permits(action), allowed, "{id}/{action}");
        }
        for action in ["shell", "", "Save", "approve ", "save/other"] {
            assert!(!policy.permits(action));
        }
    }
    assert!(RolePolicy::new(role("administrator")).is_none());

    let fixture: serde_json::Value =
        serde_json::from_slice(&fs::read("fixtures/roles-v1.json").unwrap()).unwrap();
    assert_eq!(fixture["actions"], serde_json::json!(actions));
    assert_eq!(fixture["roles"].as_object().unwrap().len(), matrix.len());
    for (id, expected) in matrix {
        assert_eq!(fixture["roles"][id], serde_json::json!(expected));
    }
}

fn actor(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn setup(path: &std::path::Path, limit: i64) -> Ledger {
    let ledger = Ledger::open(path).unwrap();
    let owner = actor("owner");
    ledger
        .create_execution_budget(
            &owner,
            &ExecutionBudget {
                id: "period".into(),
                accountant: "accounts".into(),
                limit,
            },
        )
        .unwrap();
    for id in ["researcher", "reviewer", "executor", "observer"] {
        ledger.create_role(&owner, &role(id)).unwrap();
    }
    ledger
}

fn request(id: &str, role: &str, principal: &str) -> AppointmentSpec {
    AppointmentSpec {
        id: id.into(),
        role_id: role.into(),
        principal: principal.into(),
        connector: "link".into(),
        window: Window {
            from: 10,
            until: 50,
        },
    }
}

fn connection(principal: &str) -> VerifiedConnection {
    VerifiedConnection::from_trusted_adapter(
        actor(principal),
        actor("link"),
        "mac-a",
        50,
        &["read", "propose", "save", "readback"],
    )
}

fn counts(path: &std::path::Path) -> [i64; 4] {
    use rusqlite::{Connection, OpenFlags};
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.query_row(
        "SELECT (SELECT COUNT(*) FROM appointments),
        (SELECT COUNT(*) FROM claims), (SELECT COUNT(*) FROM execution_outbox),
        (SELECT COUNT(*) FROM cost_receipts)",
        [],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
    )
    .unwrap()
}

#[test]
fn assignment_eligibility() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eligibility.sqlite3");
    let mut ledger = setup(&path, 4);
    let owner = actor("owner");
    let req = request("a", "executor", "worker");
    let assign = |ledger: &mut Ledger, device, until, capabilities: &[&str], units| {
        let verified = VerifiedConnection::from_trusted_adapter(
            actor("worker"),
            actor("link"),
            device,
            until,
            capabilities,
        );
        ledger.appoint_team(&owner, &req, &verified, units, 10)
    };
    assert!(matches!(
        assign(&mut ledger, "mac-a", 10, &["save"], 1),
        Err(AssignmentError::ConnectionExpired)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-b", 50, &["save"], 1),
        Err(AssignmentError::WrongDevice)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 50, &["save"], 5),
        Err(AssignmentError::Ledger(Error::BudgetExceeded))
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 49, &["save"], 1),
        Err(AssignmentError::ConnectionExpired)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 50, &["read"], 1),
        Err(AssignmentError::MissingCapability)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 50, &["save"], -1),
        Err(AssignmentError::InvalidCost)
    ));
    assert!(matches!(
        ledger.appoint_team(&owner, &req, &connection("other"), 1, 10),
        Err(AssignmentError::IdentityMismatch)
    ));
    let wrong_connector = VerifiedConnection::from_trusted_adapter(
        actor("worker"),
        actor("other"),
        "mac-a",
        50,
        &["save"],
    );
    assert!(matches!(
        ledger.appoint_team(&owner, &req, &wrong_connector, 1, 10),
        Err(AssignmentError::IdentityMismatch)
    ));
    assert!(ledger.appoint(&owner, &req, 10).is_err());
    assert_eq!(counts(&path), [0; 4]);
    let accepted = assign(&mut ledger, "mac-a", 50, &["save"], 4).unwrap();
    assert_eq!(
        ledger.appointment_status(&owner, "a").unwrap().authority,
        accepted
    );
    assert_eq!(counts(&path), [1, 0, 0, 0]);
}

fn assign_role(
    ledger: &mut Ledger,
    id: &str,
    role_id: &str,
    name: &str,
    now: i64,
) -> Result<AppointmentAuthority, AssignmentError> {
    ledger.appoint_team(
        &actor("owner"),
        &request(id, role_id, name),
        &connection(name),
        1,
        now,
    )
}

#[test]
fn role_cutoff() {
    let owner = actor("owner");
    for (first, second) in [("executor", "observer"), ("observer", "executor")] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("exclusive.sqlite3");
        let mut ledger = setup(&path, 4);
        assign_role(&mut ledger, "a", first, "same", 10).unwrap();
        assert!(
            matches!(
                assign_role(&mut ledger, "b", second, "same", 10),
                Err(AssignmentError::Ledger(Error::ObserverDenied))
            ),
            "accepted {first} then {second}"
        );
        assert_eq!(counts(&path), [1, 0, 0, 0]);
    }

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("cutoff.sqlite3");
    let mut ledger = setup(&path, 4);
    let old = assign_role(&mut ledger, "old", "executor", "worker", 10).unwrap();
    let watcher = assign_role(&mut ledger, "watch", "observer", "witness", 10).unwrap();
    let worker = actor("worker");
    let witness = actor("witness");
    ledger.check_team_action(&worker, &old, "save", 11).unwrap();
    ledger
        .check_team_action(&witness, &watcher, "readback", 11)
        .unwrap();
    assert!(
        ledger
            .check_team_action(&witness, &old, "save", 11)
            .is_err()
    );
    assert!(
        ledger
            .check_team_action(&worker, &old, "approve", 11)
            .is_err()
    );
    assert!(
        ledger
            .check_team_action(&witness, &watcher, "save", 11)
            .is_err()
    );

    let window = Window {
        from: 10,
        until: 50,
    };
    ledger
        .create_case(
            &owner,
            &CaseSpec {
                scope: WikiScope {
                    owner: "scheduler".into(),
                    document: "due".into(),
                    case_id: "due-01".into(),
                    purpose: "deadline".into(),
                },
                target: "schedule.md".into(),
                window,
                max_source_age: 10,
            },
        )
        .unwrap();
    let grant = |id: &str, name: &str| CaseStartGrant {
        id: id.into(),
        case_id: "due-01".into(),
        principal: name.into(),
        window,
    };
    assert!(matches!(
        ledger.grant_appointment_start(&owner, "watch", &grant("forbidden", "witness"), 11),
        Err(Error::AppointmentScopeMismatch)
    ));
    ledger
        .grant_appointment_start(&owner, "old", &grant("valid", "worker"), 11)
        .unwrap();

    let cancelled = ledger
        .fence_appointment(&owner, "old", AppointmentFence::Suspend, 12)
        .unwrap();
    assert!(ledger.check_team_action(&worker, &old, "save", 12).is_err());
    assert!(assign_role(&mut ledger, "early", "executor", "next", 12).is_err());
    let cutoff = ledger
        .fence_appointment(&owner, "old", AppointmentFence::Offboard, 13)
        .unwrap();
    assert_eq!(
        (cutoff.recorded_at, cutoff.epoch),
        (13, cancelled.epoch + 1)
    );
    drop(ledger);
    let mut ledger = Ledger::open_existing(&path).unwrap();
    let status = ledger.appointment_status(&owner, "old").unwrap();
    assert_eq!(status.cutoff.as_ref(), Some(&cutoff));
    assert_eq!(status.connector, ConnectorStatus::Pending);
    assert!(
        ledger
            .acknowledge_appointment_connector(&actor("link"), &cancelled, 14)
            .is_err()
    );
    ledger
        .acknowledge_appointment_connector(&actor("link"), &cutoff, 14)
        .unwrap();
    let latest = assign_role(&mut ledger, "new", "executor", "next", 15).unwrap();
    assert_eq!(latest.epoch, cutoff.epoch);
    assert_eq!(
        latest.assignment_epoch().unwrap(),
        old.assignment_epoch().unwrap() + 2
    );
    drop(ledger);
    let mut ledger = Ledger::open_existing(&path).unwrap();
    assert_eq!(
        ledger.appointment_status(&owner, "old").unwrap().connector,
        ConnectorStatus::Revoked { at: 14 }
    );
    assert!(matches!(
        ledger.grant_appointment_start(&owner, "old", &grant("late", "worker"), 16),
        Err(Error::AppointmentInactive)
    ));
    assert!(ledger.check_team_action(&worker, &old, "save", 16).is_err());
    let stale = AppointmentAuthority {
        epoch: old.epoch,
        ..latest.clone()
    };
    assert!(
        ledger
            .check_team_action(&actor("next"), &stale, "save", 16)
            .is_err()
    );
    assert!(assign_role(&mut ledger, "duplicate", "executor", "other", 16).is_err());
    ledger
        .check_team_action(&actor("next"), &latest, "save", 16)
        .unwrap();
    ledger
        .grant_appointment_start(&owner, "new", &grant("fresh", "next"), 16)
        .unwrap();
    assert!(
        ledger
            .check_team_action(&actor("next"), &latest, "save", 50)
            .is_err()
    );
}

#[test]
fn competing_assignments_cannot_make_one_actor_their_own_observer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("race.sqlite3");
    let mut first = setup(&path, 4);
    let mut second = Ledger::open_existing(&path).unwrap();
    let barrier = std::sync::Barrier::new(2);
    let outcomes = std::thread::scope(|s| {
        let writer = s.spawn(|| {
            barrier.wait();
            assign_role(&mut first, "a", "executor", "same", 10)
        });
        barrier.wait();
        let watcher = assign_role(&mut second, "b", "observer", "same", 10);
        [writer.join().unwrap(), watcher]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert!(
        outcomes
            .iter()
            .any(|r| matches!(r, Err(AssignmentError::Ledger(Error::ObserverDenied))))
    );
    assert_eq!(counts(&path), [1, 0, 0, 0]);
}

#[test]
fn a_legacy_role_name_is_not_a_verified_team_assignment() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("legacy.sqlite3");
    let mut ledger = setup(&path, 4);
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute(
        "INSERT INTO appointments
        (id,role_id,principal,connector,issued_epoch,issued_at,valid_from,valid_until)
        VALUES ('legacy','executor','old','link',0,10,10,50)",
        [],
    )
    .unwrap();
    let owner = actor("owner");
    let legacy = ledger
        .appointment_status(&owner, "legacy")
        .unwrap()
        .authority;
    assert!(
        ledger
            .check_team_action(&actor("old"), &legacy, "save", 11)
            .is_err()
    );
    let version = || {
        db.pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(version(), 10);
    assert!(assign_role(&mut ledger, "busy", "executor", "new", 11).is_err());
    assert_eq!(version(), 10);
    let verified = assign_role(&mut ledger, "checked", "reviewer", "reader", 11).unwrap();
    assert_eq!(version(), 11);
    drop(ledger);
    let reopened = Ledger::open_existing(&path).unwrap();
    reopened
        .check_team_action(&actor("reader"), &verified, "read", 12)
        .unwrap();
    assert!(
        reopened
            .check_team_action(&actor("old"), &legacy, "save", 12)
            .is_err()
    );
}

#[test]
fn team_execution_keeps_the_approved_observer_and_cost_limit() {
    #[derive(PartialEq)]
    enum Cutoff {
        BeforeStart,
        AfterStart,
        Never,
    }
    for cutoff in [Cutoff::BeforeStart, Cutoff::AfterStart, Cutoff::Never] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("execution.sqlite3");
        let (mut ledger, req, target) = prepared_team(&path, 50);
        let owner = actor("owner");
        let worker = actor("worker");
        if cutoff != Cutoff::BeforeStart {
            assert!(matches!(
                ledger
                    .consume_execution_start(&worker, &req, &target, 13)
                    .unwrap(),
                StartAttempt::Started(_)
            ));
        }
        if cutoff != Cutoff::Never {
            ledger
                .fence_appointment(&owner, "b", AppointmentFence::Offboard, 14)
                .unwrap();
            assign_role(&mut ledger, "b2", "observer", "witness", 15).unwrap();
        }
        drop(ledger);
        let mut ledger = Ledger::open_existing(&path).unwrap();
        if cutoff == Cutoff::BeforeStart {
            assert!(
                ledger
                    .consume_execution_start(&worker, &req, &target, 16)
                    .is_err()
            );
            let state = ledger.execution_status(&owner, "once").unwrap();
            assert!(state.start.is_none());
            assert_eq!(state.target, TargetSettlement::Cancelled);
            assert_eq!(state.cost, CostSettlement::Released);
            assert!(
                ledger
                    .prepare_execution(
                        &worker,
                        &ExecutionRequest {
                            id: "again".into(),
                            ..req.clone()
                        },
                        &target,
                        &["route"],
                        16
                    )
                    .is_err()
            );
        } else {
            let observation = EffectObservation {
                execution_id: "once".into(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                target: TargetSnapshot {
                    id: "schedule.md".into(),
                    digest: sha256(b"27"),
                },
            };
            let result = ledger.observe_execution_effect(&actor("witness"), &observation, 16);
            let state = ledger.execution_status(&owner, "once").unwrap();
            if cutoff == Cutoff::AfterStart {
                assert!(matches!(result, Err(Error::ObserverDenied)));
                assert_eq!(state.target, TargetSettlement::InFlight);
            } else {
                assert!(matches!(result, Ok(EffectAttempt::Confirmed(_))));
                assert_eq!(state.target, TargetSettlement::Confirmed);
            }
        }
    }
}

#[test]
fn team_activation_fences_writes_from_already_open_v10_connections() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("rolling.sqlite3");
    let mut ledger = setup(&path, 4);
    let stale = rusqlite::Connection::open(&path).unwrap();
    let mut old_write = stale
        .prepare("UPDATE roles SET epoch=epoch WHERE id='observer'")
        .unwrap();
    assert_eq!(old_write.execute([]).unwrap(), 1);
    assign_role(&mut ledger, "a", "executor", "worker", 10).unwrap();
    assert!(old_write.execute([]).is_err());
    assert!(
        stale
            .execute(
                "INSERT INTO effect_receipts SELECT * FROM effect_receipts",
                []
            )
            .is_err()
    );
    assert!(
        stale
            .execute("UPDATE execution_outbox SET started_at=15", [])
            .is_err()
    );
    assert!(stale.execute("DELETE FROM appointments", []).is_err());
    assign_role(&mut ledger, "b", "observer", "witness", 11).unwrap();
}

fn prepared_team(path: &std::path::Path, until: i64) -> (Ledger, ExecutionRequest, TargetSnapshot) {
    let mut ledger = setup(path, 4);
    let owner = actor("owner");
    let worker = actor("worker");
    let window = Window {
        from: 10,
        until: 50,
    };
    assign_role(&mut ledger, "a", "executor", "worker", 10).unwrap();
    let mut spec = request("b", "observer", "witness");
    spec.window.until = until;
    ledger
        .appoint_team(&owner, &spec, &connection("witness"), 0, 10)
        .unwrap();
    let scope = WikiScope {
        owner: "scheduler".into(),
        document: "due".into(),
        case_id: "due-01".into(),
        purpose: "deadline".into(),
    };
    ledger
        .create_case(
            &owner,
            &CaseSpec {
                scope: scope.clone(),
                target: "schedule.md".into(),
                window,
                max_source_age: 30,
            },
        )
        .unwrap();
    ledger
        .grant_wiki_access(
            &actor("scheduler"),
            &WikiGrant {
                id: "read".into(),
                principal: "owner".into(),
                scope,
                operation: WikiOperation::Read,
                window,
            },
        )
        .unwrap();
    ledger
        .record_source(
            &actor("scheduler"),
            &SourceObservation {
                document: "due".into(),
                revision: 1,
                observed_at: 10,
                effective: window,
                body: "27".into(),
            },
        )
        .unwrap();
    ledger
        .grant_appointment_start(
            &owner,
            "a",
            &CaseStartGrant {
                id: "grant".into(),
                case_id: "due-01".into(),
                principal: "worker".into(),
                window,
            },
            11,
        )
        .unwrap();
    let target = TargetSnapshot {
        id: "schedule.md".into(),
        digest: sha256(b"22"),
    };
    let native_target = NativeTarget {
        device: "mac-a".into(),
        provider: "test".into(),
        session: "run".into(),
        physical_id: "workspace".into(),
    };
    let approval = CaseApproval {
        id: "approval".into(),
        case_id: "due-01".into(),
        grant_id: "grant".into(),
        source: SourceVersion {
            revision: 1,
            digest: sha256(b"27"),
        },
        target: target.clone(),
    };
    let mut plan = ExecutionPlan {
        native_target: native_target.clone(),
        budget_id: "period".into(),
        max_units: 2,
        observer: "witness".into(),
        effect_digest: sha256(b"27"),
    };
    assert!(matches!(
        ledger.approve_execution(&owner, &approval, &plan, 11),
        Err(Error::BudgetExceeded)
    ));
    plan.max_units = 1;
    plan.observer = "unassigned".into();
    assert!(matches!(
        ledger.approve_execution(&owner, &approval, &plan, 11),
        Err(Error::ObserverDenied)
    ));
    plan.observer = "witness".into();
    ledger
        .approve_execution(&owner, &approval, &plan, 11)
        .unwrap();
    ledger
        .register_route(
            &worker,
            &FixtureRoute {
                id: "route".into(),
                profile: "worker".into(),
                target: native_target.clone(),
                access: RouteAccess::Execute,
                window,
            },
        )
        .unwrap();
    let req = ExecutionRequest {
        id: "once".into(),
        case_id: "due-01".into(),
        approval_id: "approval".into(),
        native_target,
    };
    ledger
        .prepare_execution(&worker, &req, &target, &["route"], 12)
        .unwrap();
    assert!(matches!(
        ledger.appoint_team(
            &owner,
            &request("c", "reviewer", "reader"),
            &connection("reader"),
            4,
            12
        ),
        Err(AssignmentError::Ledger(Error::BudgetExceeded))
    ));
    (ledger, req, target)
}

#[test]
fn readback_after_expiry_or_offboarding_requires_fresh_execution_scoped_authority() {
    for expired in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("recovery.sqlite3");
        let (mut ledger, req, target) = prepared_team(&path, if expired { 15 } else { 50 });
        let owner = actor("owner");
        let worker = actor("worker");
        let StartAttempt::Started(receipt) = ledger
            .consume_execution_start(&worker, &req, &target, 13)
            .unwrap()
        else {
            panic!()
        };
        let observation = EffectObservation {
            execution_id: req.id.clone(),
            device: "mac-a".into(),
            physical_id: "workspace".into(),
            target: TargetSnapshot {
                id: "schedule.md".into(),
                digest: sha256(b"27"),
            },
        };
        if expired {
            assert!(matches!(
                ledger.observe_execution_effect(&actor("witness"), &observation, 15),
                Err(Error::ObserverDenied)
            ));
        }
        ledger
            .fence_appointment(&owner, "b", AppointmentFence::Offboard, 15)
            .unwrap();
        let fresh = assign_role(&mut ledger, "replacement", "observer", "other", 16).unwrap();
        let other = actor("other");
        assert!(matches!(
            ledger.observe_execution_effect(&other, &observation, 16),
            Err(Error::ObserverDenied)
        ));
        assert_eq!(
            ledger.execution_status(&owner, "once").unwrap().target,
            TargetSettlement::InFlight
        );
        assert!(
            ledger
                .authorize_execution_readback(&worker, "once", &fresh, 17)
                .is_err()
        );
        let mut stale = fresh.clone();
        stale.epoch -= 1;
        assert!(
            ledger
                .authorize_execution_readback(&owner, "once", &stale, 17)
                .is_err()
        );
        ledger
            .authorize_execution_readback(&owner, "once", &fresh, 17)
            .unwrap();
        assert!(matches!(
            ledger.observe_execution_effect(&other, &observation, 16),
            Err(Error::ObserverDenied)
        ));
        drop(ledger);
        let mut ledger = Ledger::open_existing(&path).unwrap();
        for who in [&worker, &actor("witness")] {
            assert!(matches!(
                ledger.observe_execution_effect(who, &observation, 18),
                Err(Error::ObserverDenied)
            ));
        }
        assert_eq!(
            ledger
                .consume_execution_start(&worker, &req, &target, 18)
                .unwrap(),
            StartAttempt::Replay(receipt)
        );
        let mut wrong = observation.clone();
        wrong.target.id = "other.md".into();
        assert!(matches!(
            ledger.observe_execution_effect(&other, &wrong, 18),
            Err(Error::EffectMismatch)
        ));
        if expired {
            assert!(matches!(
                ledger.observe_execution_effect(&other, &observation, 18),
                Ok(EffectAttempt::Confirmed(_))
            ));
        } else {
            let mut report = ExecutionEffectReport {
                id: "check".into(),
                execution_id: "once".into(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                target_id: "schedule.md".into(),
                finding: EffectFinding::Mismatch(sha256(b"unexpected")),
            };
            ledger
                .record_execution_effect_report(&other, &report, 18)
                .unwrap();
            assert_eq!(
                ledger.execution_status(&owner, "once").unwrap().target,
                TargetSettlement::Held(EffectUncertainty::Mismatch)
            );
            report.id = "absence".into();
            report.finding = EffectFinding::AuthoritativeAbsence("sealed".into());
            ledger
                .record_execution_effect_report(&other, &report, 19)
                .unwrap();
            assert_eq!(
                ledger.execution_status(&owner, "once").unwrap().target,
                TargetSettlement::Absent
            );
        }
        assert!(
            ledger
                .authorize_execution_readback(&owner, "once", &fresh, 20)
                .is_err()
        );
        assert_eq!(
            ledger.execution_status(&owner, "once").unwrap().cost,
            CostSettlement::Unreported
        );
    }
}

#[test]
fn disputed_budget_allows_only_free_observation_to_reconcile_a_start() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("dispute.sqlite3");
    let (mut ledger, req, target) = prepared_team(&path, 50);
    let owner = actor("owner");
    let worker = actor("worker");
    ledger
        .consume_execution_start(&worker, &req, &target, 13)
        .unwrap();
    let over = CostReport {
        id: "over".into(),
        execution_id: req.id.clone(),
        units: 2,
    };
    assert_eq!(
        ledger
            .settle_execution_cost(&actor("accounts"), &over, 14)
            .unwrap(),
        CostAttempt::Disputed
    );
    ledger
        .fence_appointment(&owner, "b", AppointmentFence::Offboard, 15)
        .unwrap();
    for (role, units) in [("observer", 1), ("executor", 0), ("researcher", 0)] {
        assert!(matches!(
            ledger.appoint_team(
                &owner,
                &request("denied", role, "other"),
                &connection("other"),
                units,
                16
            ),
            Err(AssignmentError::Ledger(Error::BudgetDisputed))
        ));
    }
    let fresh = ledger
        .appoint_team(
            &owner,
            &request("fresh", "observer", "other"),
            &connection("other"),
            0,
            16,
        )
        .unwrap();
    ledger
        .authorize_execution_readback(&owner, &req.id, &fresh, 17)
        .unwrap();
    let mut ledger = Ledger::open_existing(&path).unwrap();
    ledger
        .observe_execution_effect(
            &actor("other"),
            &EffectObservation {
                execution_id: req.id.clone(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                target: TargetSnapshot {
                    id: "schedule.md".into(),
                    digest: sha256(b"27"),
                },
            },
            18,
        )
        .unwrap();
    let state = ledger.execution_status(&owner, &req.id).unwrap();
    assert_eq!(state.target, TargetSettlement::Confirmed);
    assert_eq!(state.cost, CostSettlement::Disputed { accepted: None });
    assert!(matches!(
        assign_role(&mut ledger, "paid", "reviewer", "reader", 19),
        Err(AssignmentError::Ledger(Error::BudgetDisputed))
    ));
    ledger
        .fence_appointment(&owner, "fresh", AppointmentFence::Offboard, 20)
        .unwrap();
    // The free recovery exception ends when the physical claim closes.
    assert!(matches!(
        ledger.appoint_team(
            &owner,
            &request("idle", "observer", "standby"),
            &connection("standby"),
            0,
            21
        ),
        Err(AssignmentError::Ledger(Error::BudgetDisputed))
    ));
}

#[test]
fn replay_rechecks_executor_after_suspension_and_reappointment() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("replay.sqlite3");
    let (mut ledger, req, target) = prepared_team(&path, 50);
    let owner = actor("owner");
    let worker = actor("worker");
    let StartAttempt::Started(first) = ledger
        .consume_execution_start(&worker, &req, &target, 13)
        .unwrap()
    else {
        panic!()
    };
    ledger
        .fence_appointment(&owner, "a", AppointmentFence::Suspend, 14)
        .unwrap();
    assert!(
        ledger
            .prepare_execution(&worker, &req, &target, &["route"], 15)
            .is_err()
    );
    ledger
        .fence_appointment(&owner, "a", AppointmentFence::Offboard, 16)
        .unwrap();
    assign_role(&mut ledger, "again", "executor", "worker", 17).unwrap();
    let mut ledger = Ledger::open_existing(&path).unwrap();
    assert!(
        ledger
            .prepare_execution(&worker, &req, &target, &["route"], 18)
            .is_err()
    );
    assert_eq!(
        ledger
            .consume_execution_start(&worker, &req, &target, 18)
            .unwrap(),
        StartAttempt::Replay(first)
    );
}

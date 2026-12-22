use agent_collaboration_baseline::*;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{self, Command},
    sync::{Arc, Barrier},
    thread,
};
use tempfile::{TempDir, tempdir};

const WINDOW: Window = Window {
    from: 1,
    until: 100,
};
const BEFORE: &[u8] = b"Monday\n";
const AFTER: &[u8] = b"Monday\nTuesday\n";
const CRASH_WORKER_DB: &str = "AGENTCOTTAGE_TEST_CRASH_WORKER_DB";
const CRASH_AFTER_EFFECT: i32 = 86;

fn caller(name: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(name)
}

struct Harness {
    _directory: TempDir,
    path: PathBuf,
}

impl Harness {
    fn new(limit: i64) -> Self {
        let directory = tempdir().unwrap();
        let path = directory.path().join("ledger.sqlite3");
        Ledger::open(&path)
            .unwrap()
            .create_execution_budget(
                &caller("owner"),
                &ExecutionBudget {
                    id: "period".into(),
                    limit,
                    accountant: "accountant".into(),
                },
            )
            .unwrap();
        Self {
            _directory: directory,
            path,
        }
    }

    fn ledger(&self) -> Ledger {
        Ledger::open(&self.path).unwrap()
    }

    fn request(&self, name: &str, worktree: &str, reserve: i64) -> ExecutionRequest {
        self.request_with_appointment(name, worktree, reserve, None)
    }

    fn request_with_appointment(
        &self,
        name: &str,
        worktree: &str,
        reserve: i64,
        appointment: Option<&str>,
    ) -> ExecutionRequest {
        self.request_at(name, worktree, reserve, appointment, 11)
    }

    fn request_at(
        &self,
        name: &str,
        worktree: &str,
        reserve: i64,
        appointment: Option<&str>,
        approved_at: i64,
    ) -> ExecutionRequest {
        let mut ledger = self.ledger();
        let native_target = NativeTarget {
            device: "mac".into(),
            provider: format!("provider-{name}"),
            session: format!("session-{name}"),
            physical_id: worktree.into(),
        };
        let approval_id = format!("approve-{name}");
        let grant_id = format!("grant-{name}");
        let target = TargetSnapshot {
            id: format!("{worktree}/README.md"),
            digest: sha256(BEFORE),
        };
        let scope = WikiScope {
            owner: "scheduler".into(),
            document: format!("schedule-{name}"),
            case_id: name.into(),
            purpose: "update-readme".into(),
        };
        ledger
            .create_case(
                &caller("owner"),
                &CaseSpec {
                    scope: scope.clone(),
                    target: target.id.clone(),
                    window: WINDOW,
                    max_source_age: 20,
                },
            )
            .unwrap();
        ledger
            .grant_wiki_access(
                &caller("scheduler"),
                &WikiGrant {
                    id: format!("read-{name}"),
                    principal: "owner".into(),
                    scope: scope.clone(),
                    operation: WikiOperation::Read,
                    window: WINDOW,
                },
            )
            .unwrap();
        ledger
            .record_source(
                &caller("scheduler"),
                &SourceObservation {
                    document: scope.document,
                    revision: 1,
                    observed_at: 10,
                    effective: WINDOW,
                    body: "Tuesday".into(),
                },
            )
            .unwrap();
        let grant = CaseStartGrant {
            id: grant_id.clone(),
            case_id: name.into(),
            principal: name.into(),
            window: WINDOW,
        };
        if let Some(appointment) = appointment {
            ledger
                .grant_appointment_start(&caller("owner"), appointment, &grant, approved_at)
                .unwrap();
        } else {
            ledger.grant_case_start(&caller("owner"), &grant).unwrap();
        }
        for route in [name.to_owned(), format!("alias-{name}")] {
            ledger
                .register_route(
                    &caller(name),
                    &FixtureRoute {
                        id: route,
                        profile: name.into(),
                        target: native_target.clone(),
                        access: RouteAccess::Execute,
                        window: WINDOW,
                    },
                )
                .unwrap();
        }
        ledger
            .approve_execution(
                &caller("owner"),
                &CaseApproval {
                    id: approval_id.clone(),
                    case_id: name.into(),
                    grant_id,
                    source: SourceVersion {
                        revision: 1,
                        digest: sha256(b"Tuesday"),
                    },
                    target,
                },
                &ExecutionPlan {
                    native_target: native_target.clone(),
                    budget_id: "period".into(),
                    max_units: reserve,
                    observer: "observer".into(),
                    effect_digest: sha256(AFTER),
                },
                approved_at,
            )
            .unwrap();

        ExecutionRequest {
            id: format!("execution-{name}"),
            case_id: name.into(),
            approval_id,
            native_target,
        }
    }
}

fn target(request: &ExecutionRequest, bytes: &[u8]) -> TargetSnapshot {
    TargetSnapshot {
        id: format!("{}/README.md", request.native_target.physical_id),
        digest: sha256(bytes),
    }
}

fn prepare(ledger: &mut Ledger, request: &ExecutionRequest) -> Result<ExecutionIntent, Error> {
    prepare_at(ledger, request, 12)
}

fn prepare_at(
    ledger: &mut Ledger,
    request: &ExecutionRequest,
    now: i64,
) -> Result<ExecutionIntent, Error> {
    ledger.prepare_execution(
        &caller(&request.case_id),
        request,
        &target(request, BEFORE),
        &[&format!("alias-{}", request.case_id), &request.case_id],
        now,
    )
}

fn start(
    ledger: &mut Ledger,
    request: &ExecutionRequest,
    bytes: &[u8],
    now: i64,
) -> Result<StartAttempt, Error> {
    ledger.consume_execution_start(
        &caller(&request.case_id),
        request,
        &target(request, bytes),
        now,
    )
}

fn observe(
    ledger: &mut Ledger,
    request: &ExecutionRequest,
    bytes: &[u8],
    observer: &str,
) -> Result<EffectAttempt, Error> {
    ledger.observe_execution_effect(
        &caller(observer),
        &EffectObservation {
            execution_id: request.id.clone(),
            device: request.native_target.device.clone(),
            physical_id: request.native_target.physical_id.clone(),
            target: target(request, bytes),
        },
        15,
    )
}

fn cost(request: &ExecutionRequest, id: &str, units: i64) -> CostReport {
    CostReport {
        id: id.into(),
        execution_id: request.id.clone(),
        units,
    }
}

fn settle(ledger: &mut Ledger, report: &CostReport) -> Result<CostAttempt, Error> {
    ledger.settle_execution_cost(&caller("accountant"), report, 16)
}

fn apply_if_started(attempt: StartAttempt, file: &Path) -> StartReceipt {
    match attempt {
        StartAttempt::Started(receipt) => {
            use std::io::Write;
            let mut file = fs::OpenOptions::new().append(true).open(file).unwrap();
            file.write_all(b"Tuesday\n").unwrap();
            file.sync_all().unwrap();
            receipt
        }
        StartAttempt::Replay(receipt) => receipt,
    }
}

#[test]
fn racing_sessions_and_route_aliases_allow_one_start_on_the_physical_worktree() {
    let harness = Harness::new(20);
    let file = harness.path.with_file_name("README.md");
    fs::write(&file, BEFORE).unwrap();
    let first = harness.request("first", "shared", 8);
    let second = harness.request("second", "shared", 8);
    let barrier = Arc::new(Barrier::new(2));
    let workers = [first, second].map(|request| {
        let barrier = barrier.clone();
        let path = harness.path.clone();
        let file = file.clone();
        thread::spawn(move || {
            let mut ledger = Ledger::open(path).unwrap();
            barrier.wait();
            let intent = prepare(&mut ledger, &request)?;
            assert_eq!(intent.route_id, format!("alias-{}", request.case_id));
            let receipt = start(&mut ledger, &request, BEFORE, 13)?;
            assert!(matches!(receipt, StartAttempt::Started(_)));
            apply_if_started(receipt, &file);
            Ok::<_, Error>(request)
        })
    });
    let results = workers.map(|worker| worker.join().unwrap());
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|result| matches!(result, Err(Error::PhysicalTargetBusy)))
            .count(),
        1
    );
    assert_eq!(fs::read(&file).unwrap(), AFTER);
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    let third = harness.request("third", "separate", 12);
    assert!(
        prepare(&mut harness.ledger(), &third).is_ok(),
        "losing claim left a budget reservation"
    );
    assert!(matches!(
        start(&mut harness.ledger(), &winner, AFTER, 14).unwrap(),
        StartAttempt::Replay(_)
    ));
}

#[test]
fn crash_after_effect_preserves_claim_and_replay_returns_one_original_start() {
    if let Some(path) = std::env::var_os(CRASH_WORKER_DB) {
        let path = PathBuf::from(path);
        let file = path.with_file_name("README.md");
        let mut worker = Ledger::open(&path).unwrap();
        let [intent]: [ExecutionIntent; 1] = worker
            .pending_executions(&caller("worker"))
            .unwrap()
            .try_into()
            .unwrap();
        let receipt = start(&mut worker, &intent.request, &fs::read(&file).unwrap(), 13).unwrap();
        assert!(matches!(receipt, StartAttempt::Started(_)));
        apply_if_started(receipt, &file);
        process::exit(CRASH_AFTER_EFFECT);
    }

    let harness = Harness::new(20);
    let request = harness.request("worker", "shared", 5);
    let backup = harness.request("backup", "shared", 5);
    let file = harness.path.with_file_name("README.md");
    fs::write(&file, BEFORE).unwrap();
    let saved_intent = prepare(&mut harness.ledger(), &request).unwrap();
    assert_eq!(
        harness
            .ledger()
            .pending_executions(&caller("worker"))
            .unwrap(),
        vec![saved_intent.clone()]
    );
    assert!(
        harness
            .ledger()
            .pending_executions(&caller("observer"))
            .unwrap()
            .is_empty()
    );
    let child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "crash_after_effect_preserves_claim_and_replay_returns_one_original_start",
            "--nocapture",
        ])
        .env(CRASH_WORKER_DB, &harness.path)
        .output()
        .unwrap();
    assert_eq!(
        child.status.code(),
        Some(CRASH_AFTER_EFFECT),
        "{}",
        String::from_utf8_lossy(&child.stderr),
    );
    let original_start = StartReceipt {
        execution_id: request.id.clone(),
        started_at: 13,
        authority: None,
    };

    let mut ledger = harness.ledger();
    assert!(
        ledger
            .pending_executions(&caller("worker"))
            .unwrap()
            .is_empty()
    );
    assert!(matches!(
        prepare(&mut ledger, &backup),
        Err(Error::PhysicalTargetBusy)
    ));
    assert!(matches!(
        ledger.reconcile_fixture(&caller("worker"), &request.id),
        Err(Error::ClaimUnavailable)
    ));
    let read_back = fs::read(&file).unwrap();
    assert!(matches!(
        observe(&mut ledger, &request, &read_back, "worker"),
        Err(Error::ObserverDenied)
    ));
    assert!(matches!(
        observe(&mut ledger, &request, BEFORE, "observer"),
        Err(Error::EffectMismatch)
    ));
    assert!(matches!(
        ledger.observe_execution_effect(
            &caller("observer"),
            &EffectObservation {
                execution_id: request.id.clone(),
                device: request.native_target.device.clone(),
                physical_id: "different-worktree".into(),
                target: target(&request, &read_back),
            },
            15,
        ),
        Err(Error::EffectMismatch)
    ));
    assert!(matches!(
        prepare(&mut ledger, &backup),
        Err(Error::PhysicalTargetBusy)
    ));
    let EffectAttempt::Confirmed(effect) =
        observe(&mut ledger, &request, &read_back, "observer").unwrap()
    else {
        panic!("the first independent read-back must close the original execution");
    };
    drop(ledger);

    let mut reopened = harness.ledger();
    assert_eq!(
        observe(&mut reopened, &request, &read_back, "observer").unwrap(),
        EffectAttempt::Replay(effect)
    );
    assert_eq!(prepare(&mut reopened, &request).unwrap(), saved_intent);
    let replay = start(&mut reopened, &request, &read_back, 17).unwrap();
    assert_eq!(replay, StartAttempt::Replay(original_start));
    apply_if_started(replay, &file);
    assert_eq!(fs::read(&file).unwrap(), AFTER);
    assert!(
        prepare(&mut reopened, &backup).is_ok(),
        "verified effect must release the physical claim"
    );
}

#[test]
fn missing_cost_ack_keeps_the_reservation_and_duplicates_settle_once() {
    let harness = Harness::new(10);
    let first = harness.request("first", "one", 7);
    let second = harness.request("second", "two", 4);
    let third = harness.request("third", "three", 1);
    let mut ledger = harness.ledger();
    prepare(&mut ledger, &first).unwrap();
    start(&mut ledger, &first, BEFORE, 13).unwrap();
    observe(&mut ledger, &first, AFTER, "observer").unwrap();
    drop(ledger);

    let mut ledger = harness.ledger();
    assert!(matches!(
        prepare(&mut ledger, &second),
        Err(Error::BudgetExceeded)
    ));
    assert!(
        ledger
            .pending_executions(&caller("second"))
            .unwrap()
            .is_empty()
    );
    let report = cost(&first, "charge-first", 6);
    let CostAttempt::Settled(original) = settle(&mut ledger, &report).unwrap() else {
        panic!("expected settlement")
    };
    assert_eq!(
        settle(&mut ledger, &report).unwrap(),
        CostAttempt::Replay(original.clone())
    );
    prepare(&mut ledger, &second).unwrap();
    assert_eq!(
        settle(&mut ledger, &cost(&first, "charge-first", 5)).unwrap(),
        CostAttempt::Disputed
    );
    drop(ledger);

    let mut ledger = harness.ledger();
    assert_eq!(
        settle(&mut ledger, &report).unwrap(),
        CostAttempt::Replay(original)
    );
    assert!(matches!(
        prepare(&mut ledger, &third),
        Err(Error::BudgetDisputed)
    ));
    assert!(matches!(
        start(&mut ledger, &second, BEFORE, 17),
        Err(Error::BudgetDisputed)
    ));
}

#[test]
fn cost_ack_does_not_close_the_worktree_claim() {
    let harness = Harness::new(10);
    let first = harness.request("first", "one", 6);
    let second = harness.request("second", "one", 4);
    let mut ledger = harness.ledger();
    prepare(&mut ledger, &first).unwrap();
    start(&mut ledger, &first, BEFORE, 13).unwrap();
    let report = cost(&first, "charge-first", 4);
    assert!(matches!(
        ledger.settle_execution_cost(&caller("first"), &report, 16),
        Err(Error::AccountantDenied)
    ));
    settle(&mut ledger, &report).unwrap();
    assert!(matches!(
        prepare(&mut ledger, &second),
        Err(Error::PhysicalTargetBusy)
    ));
    observe(&mut ledger, &first, AFTER, "observer").unwrap();
    assert!(prepare(&mut ledger, &second).is_ok());
}

#[test]
fn source_aging_after_approval_holds_at_consumption_and_allows_safe_cancellation() {
    let harness = Harness::new(5);
    let request = harness.request("worker", "one", 5);
    let mut ledger = harness.ledger();
    prepare(&mut ledger, &request).unwrap();
    assert!(matches!(
        start(&mut ledger, &request, BEFORE, 31),
        Err(Error::DecisionHeld(HoldReason::StaleSource))
    ));
    assert_eq!(
        ledger.pending_executions(&caller("worker")).unwrap().len(),
        1
    );
    ledger
        .cancel_prepared_execution(&caller("owner"), &request.id, 31)
        .unwrap();
    assert!(matches!(
        start(&mut ledger, &request, BEFORE, 31),
        Err(Error::InvalidTransition)
    ));
    assert!(
        ledger
            .pending_executions(&caller("worker"))
            .unwrap()
            .is_empty()
    );
    ledger
        .record_source(
            &caller("scheduler"),
            &SourceObservation {
                document: "schedule-worker".into(),
                revision: 1,
                observed_at: 31,
                effective: WINDOW,
                body: "Tuesday".into(),
            },
        )
        .unwrap();
    let retry = ExecutionRequest {
        id: "fresh-attempt".into(),
        ..request
    };
    assert!(prepare_at(&mut ledger, &retry, 32).is_ok());
    assert!(matches!(
        start(&mut ledger, &retry, BEFORE, 32),
        Ok(StartAttempt::Started(_))
    ));
}

#[test]
fn one_approval_can_only_be_consumed_for_one_execution() {
    let harness = Harness::new(10);
    let request = harness.request("worker", "one", 6);
    let mut ledger = harness.ledger();
    prepare(&mut ledger, &request).unwrap();
    let mut second = request.clone();
    second.id = "second-attempt".into();
    assert!(matches!(
        prepare(&mut ledger, &second),
        Err(Error::ExecutionApprovalBound)
    ));
    assert!(matches!(
        start(&mut ledger, &request, BEFORE, 13),
        Ok(StartAttempt::Started(_))
    ));
    assert!(matches!(
        ledger.cancel_prepared_execution(&caller("worker"), &request.id, 14),
        Err(Error::InvalidTransition)
    ));
    observe(&mut ledger, &request, AFTER, "observer").unwrap();
    settle(&mut ledger, &cost(&request, "charge", 3)).unwrap();
    drop(ledger);
    assert!(matches!(
        prepare(&mut harness.ledger(), &second),
        Err(Error::ExecutionApprovalBound)
    ));
    assert!(matches!(
        start(&mut harness.ledger(), &request, AFTER, 19),
        Ok(StartAttempt::Replay(_))
    ));
}

#[test]
fn competing_preparations_cannot_reserve_more_than_one_budget_allows() {
    let harness = Harness::new(10);
    let first = harness.request("first", "one", 6);
    let second = harness.request("second", "two", 6);
    let barrier = Barrier::new(2);
    let outcomes = thread::scope(|scope| {
        let workers = [first, second].map(|request| {
            let (harness, barrier) = (&harness, &barrier);
            scope.spawn(move || {
                let mut ledger = harness.ledger();
                barrier.wait();
                (request.clone(), prepare(&mut ledger, &request))
            })
        });
        workers.map(|worker| worker.join().unwrap())
    });
    let mut admitted = 0;
    for (request, outcome) in outcomes {
        let pending = harness
            .ledger()
            .pending_executions(&caller(&request.case_id))
            .unwrap();
        match outcome {
            Ok(intent) => {
                admitted += 1;
                assert_eq!(pending, vec![intent]);
            }
            Err(Error::BudgetExceeded) => assert!(pending.is_empty()),
            Err(error) => panic!("unexpected failure: {error}"),
        }
    }
    assert_eq!(admitted, 1);
}

#[test]
fn concurrent_consumption_returns_one_start_and_one_original_receipt() {
    let harness = Harness::new(5);
    let request = harness.request("worker", "one", 5);
    prepare(&mut harness.ledger(), &request).unwrap();
    let barrier = Barrier::new(2);
    let mut receipts = thread::scope(|scope| {
        let consume = || {
            let mut worker = harness.ledger();
            barrier.wait();
            start(&mut worker, &request, BEFORE, 13).unwrap()
        };
        let first = scope.spawn(consume);
        let second = scope.spawn(consume);
        [first.join().unwrap(), second.join().unwrap()]
    });
    if matches!(receipts[0], StartAttempt::Replay(_)) {
        receipts.swap(0, 1);
    }
    let [StartAttempt::Started(new), StartAttempt::Replay(replayed)] = receipts else {
        panic!("exactly one concurrent attempt must consume the start");
    };
    assert_eq!(new, replayed);
}

#[test]
fn over_limit_report_and_cross_execution_receipt_reuse_are_disputed() {
    let harness = Harness::new(10);
    let first = harness.request("first", "one", 4);
    let second = harness.request("second", "two", 4);
    let mut ledger = harness.ledger();
    for request in [&first, &second] {
        prepare(&mut ledger, request).unwrap();
        start(&mut ledger, request, BEFORE, 13).unwrap();
    }
    assert_eq!(
        settle(&mut ledger, &cost(&first, "reused", 5)).unwrap(),
        CostAttempt::Disputed
    );
    assert_eq!(
        settle(&mut ledger, &cost(&second, "reused", 3)).unwrap(),
        CostAttempt::Disputed
    );
    drop(ledger);

    let database = rusqlite::Connection::open(&harness.path).unwrap();
    let counts: (i64, i64) = database
        .query_row(
            "SELECT (SELECT count(*) FROM cost_disputes WHERE receipt_id = 'reused'),
                (SELECT count(*) FROM cost_receipts)",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(counts, (2, 0));
}

#[test]
fn schema_three_preserves_the_case_and_legacy_claim_when_upgraded() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("legacy.sqlite3");
    {
        let database = rusqlite::Connection::open(&path).unwrap();
        database
            .execute_batch(include_str!("../src/schema.sql"))
            .unwrap();
        database
            .execute_batch(include_str!("../src/decisions.sql"))
            .unwrap();
        database.pragma_update(None, "user_version", 3).unwrap();
        database.execute_batch(
            "INSERT INTO decision_cases VALUES
                 ('legacy', 'owner', 'scheduler', 'source', 'update', 'worktree/README.md', 1, 99, 20);
             INSERT INTO routes VALUES
                 ('route', 'worker', 'profile', 'mac', 'provider', 'session', 'worktree', 1, 1, 99);
             INSERT INTO claims VALUES
                 ('existing', 'worker', 'legacy', 'step', 'mac', 'provider', 'session', 'worktree',
                  'route', 'profile', 'unknown');"
        ).unwrap();
    }
    let mut ledger = Ledger::open(&path).unwrap();
    assert!(matches!(
        ledger.resolve_case(&caller("owner"), "legacy", 12),
        Err(Error::WikiDenied)
    ));
    assert_eq!(
        ledger
            .reconcile_fixture(&caller("worker"), "existing")
            .unwrap()
            .state,
        ClaimState::FixtureReconciled,
    );
    ledger
        .create_execution_budget(
            &caller("owner"),
            &ExecutionBudget {
                id: "new-budget".into(),
                limit: 5,
                accountant: "accountant".into(),
            },
        )
        .unwrap();
}

#[test]
fn an_outbox_write_failure_rolls_back_the_claim_and_reservation() {
    let harness = Harness::new(5);
    let request = harness.request("worker", "one", 5);
    let mut ledger = harness.ledger();
    let database = rusqlite::Connection::open(&harness.path).unwrap();
    database
        .execute_batch(
            "CREATE TRIGGER reject_outbox_insert BEFORE INSERT ON execution_outbox
         BEGIN
             SELECT RAISE(ABORT, 'fixture outbox write failure');
         END;",
        )
        .unwrap();
    assert!(matches!(
        prepare(&mut ledger, &request),
        Err(Error::Sqlite(_))
    ));
    assert!(
        ledger
            .pending_executions(&caller("worker"))
            .unwrap()
            .is_empty()
    );
    database
        .execute_batch("DROP TRIGGER reject_outbox_insert")
        .unwrap();
    assert!(prepare(&mut ledger, &request).is_ok());
    assert!(matches!(
        start(&mut ledger, &request, BEFORE, 13),
        Ok(StartAttempt::Started(_))
    ));
}

fn role_fixture(ledger: &mut Ledger, principal: &str, until: i64) {
    ledger
        .create_role(
            &caller("owner"),
            &RoleSpec {
                id: "editor".into(),
                purpose: "update-readme".into(),
                target_id: "one/README.md".into(),
                device: "mac".into(),
                physical_id: "one".into(),
                budget_id: "period".into(),
            },
        )
        .unwrap();
    add_appointment(ledger, principal, "appointment", until, 10);
}

fn add_appointment(ledger: &mut Ledger, principal: &str, id: &str, until: i64, now: i64) {
    ledger
        .appoint(
            &caller("owner"),
            &AppointmentSpec {
                id: id.into(),
                role_id: "editor".into(),
                principal: principal.into(),
                connector: "connector".into(),
                window: Window { from: 10, until },
            },
            now,
        )
        .unwrap();
}

fn offboard(ledger: &mut Ledger, now: i64) -> CutoffReceipt {
    ledger
        .fence_appointment(
            &caller("owner"),
            "appointment",
            AppointmentFence::Offboard,
            now,
        )
        .unwrap()
}

fn execution_status(ledger: &Ledger, req: &ExecutionRequest) -> ExecutionStatus {
    ledger.execution_status(&caller("owner"), &req.id).unwrap()
}

#[test]
fn offboarding_and_start_race_respects_commit_order_at_the_same_tick() {
    let harness = Harness::new(20);
    role_fixture(&mut harness.ledger(), "worker", 90);
    let req = harness.request_with_appointment("worker", "one", 6, Some("appointment"));
    prepare(&mut harness.ledger(), &req).unwrap();

    let barrier = Barrier::new(2);
    let (attempt, cutoff) = thread::scope(|scope| {
        let startup = scope.spawn(|| {
            let mut authority = harness.ledger();
            barrier.wait();
            start(&mut authority, &req, BEFORE, 13)
        });
        let fence = scope.spawn(|| {
            let mut authority = harness.ledger();
            barrier.wait();
            offboard(&mut authority, 13)
        });
        (startup.join().unwrap(), fence.join().unwrap())
    });
    let mut reopened = harness.ledger();
    let state = execution_status(&reopened, &req);
    match attempt {
        Ok(StartAttempt::Started(receipt)) => {
            let authority = receipt.authority.as_ref().unwrap();
            assert_eq!(authority.appointment_id, "appointment");
            assert_eq!(authority.epoch + 1, cutoff.epoch);
            assert_eq!(state.target, TargetSettlement::InFlight);
            assert_eq!(state.cost, CostSettlement::Unreported);
            assert_eq!(
                start(&mut reopened, &req, BEFORE, 13).unwrap(),
                StartAttempt::Replay(receipt)
            );
        }
        Err(Error::AppointmentInactive) => {
            assert_eq!(state.target, TargetSettlement::Cancelled);
            assert_eq!(state.cost, CostSettlement::Released);
            assert!(matches!(
                start(&mut reopened, &req, BEFORE, 13),
                Err(Error::AppointmentInactive)
            ));
        }
        other => panic!("unexpected start outcome: {other:?}"),
    }
    assert_eq!(offboard(&mut reopened, 19), cutoff);
}

#[test]
fn pre_cutoff_start_effect_cost_and_connector_status_stay_independent_after_restart() {
    let harness = Harness::new(20);
    let mut authority = harness.ledger();
    role_fixture(&mut authority, "worker", 90);
    let request = harness.request_with_appointment("worker", "one", 6, Some("appointment"));
    prepare(&mut authority, &request).unwrap();
    let StartAttempt::Started(receipt) = start(&mut authority, &request, BEFORE, 13).unwrap()
    else {
        panic!("expected initial start");
    };
    let cutoff = offboard(&mut authority, 13);
    assert_eq!(receipt.started_at, cutoff.recorded_at);
    assert_eq!(receipt.authority.as_ref().unwrap().epoch + 1, cutoff.epoch);
    drop(authority);

    let mut reopened = harness.ledger();
    let status = reopened
        .appointment_status(&caller("owner"), "appointment")
        .unwrap();
    assert_eq!(status.state, AppointmentState::Offboarded);
    assert_eq!(status.cutoff, Some(cutoff.clone()));
    assert_eq!(status.connector, ConnectorStatus::Pending);
    assert_eq!(
        reopened
            .pending_connector_revocations(&caller("connector"))
            .unwrap(),
        vec![ConnectorRevocation {
            cutoff: cutoff.clone(),
            in_flight: vec![request.id.clone()]
        }],
    );
    assert!(
        reopened
            .pending_connector_revocations(&caller("worker"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        execution_status(&reopened, &request).target,
        TargetSettlement::InFlight
    );

    settle(&mut reopened, &cost(&request, "final-cost", 4)).unwrap();
    assert_eq!(
        reopened
            .appointment_status(&caller("owner"), "appointment")
            .unwrap()
            .connector,
        ConnectorStatus::Pending
    );
    assert_eq!(
        execution_status(&reopened, &request).target,
        TargetSettlement::InFlight
    );
    assert!(matches!(
        execution_status(&reopened, &request).cost,
        CostSettlement::Settled(_)
    ));
    assert!(matches!(
        reopened.acknowledge_appointment_connector(&caller("worker"), &cutoff, 17),
        Err(Error::ConnectorDenied)
    ));
    reopened
        .acknowledge_appointment_connector(&caller("connector"), &cutoff, 17)
        .unwrap();
    assert_eq!(
        execution_status(&reopened, &request).target,
        TargetSettlement::InFlight
    );
    reopened
        .observe_execution_effect(
            &caller("observer"),
            &EffectObservation {
                execution_id: request.id.clone(),
                device: "mac".into(),
                physical_id: "one".into(),
                target: target(&request, AFTER),
            },
            18,
        )
        .unwrap();
    drop(reopened);

    let reopened = harness.ledger();
    assert!(
        reopened
            .pending_connector_revocations(&caller("connector"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        reopened
            .appointment_status(&caller("owner"), "appointment")
            .unwrap()
            .connector,
        ConnectorStatus::Revoked { at: 17 }
    );
    assert_eq!(
        execution_status(&reopened, &request).target,
        TargetSettlement::Confirmed
    );
    assert!(matches!(
        execution_status(&reopened, &request).cost,
        CostSettlement::Settled(_)
    ));
}

#[test]
fn post_cutoff_start_is_denied_and_the_released_claim_can_go_to_a_successor() {
    let harness = Harness::new(6);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "old", 90);
    let old = harness.request_with_appointment("old", "one", 6, Some("appointment"));
    let intent = prepare(&mut ledger, &old).unwrap();
    let cutoff = offboard(&mut ledger, 13);
    add_appointment(&mut ledger, "new", "successor", 90, 13);
    let next = harness.request_at("new", "one", 6, Some("successor"), 13);
    drop(ledger);

    let mut reopened = harness.ledger();
    assert_eq!(
        execution_status(&reopened, &old).target,
        TargetSettlement::Cancelled
    );
    assert_eq!(
        execution_status(&reopened, &old).cost,
        CostSettlement::Released
    );
    assert!(matches!(
        start(&mut reopened, &intent.request, BEFORE, 13),
        Err(Error::AppointmentInactive)
    ));
    prepare_at(&mut reopened, &next, 13).unwrap();
    let StartAttempt::Started(receipt) = start(&mut reopened, &next, BEFORE, 13).unwrap() else {
        panic!("expected successor start");
    };
    let authority = receipt.authority.unwrap();
    assert_eq!(authority.appointment_id, "successor");
    assert_eq!(authority.epoch, cutoff.epoch);
}

#[test]
fn expired_appointment_and_revoked_grant_each_deny_a_prepared_start() {
    for expiry_is_appointment in [true, false] {
        let harness = Harness::new(6);
        let mut ledger = harness.ledger();
        role_fixture(
            &mut ledger,
            "worker",
            if expiry_is_appointment { 14 } else { 90 },
        );
        let request = harness.request_with_appointment("worker", "one", 6, Some("appointment"));
        prepare(&mut ledger, &request).unwrap();
        if !expiry_is_appointment {
            ledger
                .revoke_case_start(&caller("owner"), "grant-worker")
                .unwrap();
        }
        drop(ledger);
        let mut reopened = harness.ledger();
        let outcome = start(&mut reopened, &request, BEFORE, 14);
        if expiry_is_appointment {
            assert!(matches!(outcome, Err(Error::AppointmentInactive)));
        } else {
            assert!(matches!(outcome, Err(Error::CaseGrantDenied)));
        }
        assert_eq!(execution_status(&reopened, &request).start, None);
    }
}

#[test]
fn suspension_advances_the_epoch_and_offboarding_keeps_its_own_cutoff() {
    let harness = Harness::new(6);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "worker", 90);
    let req = harness.request_with_appointment("worker", "one", 6, Some("appointment"));
    prepare(&mut ledger, &req).unwrap();
    let suspended = ledger
        .fence_appointment(
            &caller("owner"),
            "appointment",
            AppointmentFence::Suspend,
            13,
        )
        .unwrap();
    assert!(matches!(
        start(&mut ledger, &req, BEFORE, 13),
        Err(Error::AppointmentInactive)
    ));
    let offboarded = offboard(&mut ledger, 14);
    assert_eq!(offboarded.epoch, suspended.epoch + 1);
    assert!(matches!(
        ledger.acknowledge_appointment_connector(&caller("connector"), &suspended, 15),
        Err(Error::ConnectorDenied)
    ));
    assert_eq!(
        ledger
            .appointment_status(&caller("owner"), "appointment")
            .unwrap()
            .cutoff,
        Some(offboarded)
    );
}

fn effect_report(
    req: &ExecutionRequest,
    id: &str,
    finding: EffectFinding,
) -> ExecutionEffectReport {
    ExecutionEffectReport {
        id: id.into(),
        execution_id: req.id.clone(),
        device: req.native_target.device.clone(),
        physical_id: req.native_target.physical_id.clone(),
        target_id: target(req, BEFORE).id,
        finding,
    }
}

#[test]
fn unknown_and_mismatched_observations_keep_the_physical_hold_across_restart() {
    let harness = Harness::new(12);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "worker", 90);
    let first = harness.request_with_appointment("worker", "one", 5, Some("appointment"));
    prepare(&mut ledger, &first).unwrap();
    let StartAttempt::Started(receipt) = start(&mut ledger, &first, BEFORE, 13).unwrap() else {
        panic!("expected original start");
    };
    offboard(&mut ledger, 13);
    add_appointment(&mut ledger, "backup", "successor", 90, 13);
    let backup = harness.request_at("backup", "one", 5, Some("successor"), 13);
    let unknown = effect_report(
        &first,
        "unknown",
        EffectFinding::Unknown("receiver disconnected".into()),
    );
    assert!(matches!(
        ledger.record_execution_effect_report(&caller("worker"), &unknown, 14),
        Err(Error::ObserverDenied)
    ));
    ledger
        .record_execution_effect_report(&caller("observer"), &unknown, 14)
        .unwrap();
    drop(ledger);

    let mut reopened = harness.ledger();
    assert_eq!(
        execution_status(&reopened, &first).target,
        TargetSettlement::Held(EffectUncertainty::Unknown)
    );
    assert!(matches!(
        prepare_at(&mut reopened, &backup, 16),
        Err(Error::PhysicalTargetBusy)
    ));
    let mismatch = effect_report(
        &first,
        "mismatch",
        EffectFinding::Mismatch(sha256(b"unexpected")),
    );
    reopened
        .record_execution_effect_report(&caller("observer"), &mismatch, 15)
        .unwrap();
    drop(reopened);

    let mut reopened = harness.ledger();
    assert_eq!(
        execution_status(&reopened, &first).target,
        TargetSettlement::Held(EffectUncertainty::Mismatch)
    );
    assert_eq!(
        reopened
            .execution_effect_reports(&caller("owner"), &first.id)
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        start(&mut reopened, &first, BEFORE, 16).unwrap(),
        StartAttempt::Replay(receipt)
    );
    assert!(matches!(
        prepare_at(&mut reopened, &backup, 16),
        Err(Error::PhysicalTargetBusy)
    ));
    observe(&mut reopened, &first, AFTER, "observer").unwrap();
    assert_eq!(
        execution_status(&reopened, &first).target,
        TargetSettlement::Confirmed
    );
    assert_eq!(
        execution_status(&reopened, &first).cost,
        CostSettlement::Unreported
    );
    assert!(prepare_at(&mut reopened, &backup, 16).is_ok());
}

#[test]
fn authoritative_absence_releases_only_the_target_and_cannot_reissue_the_start() {
    let harness = Harness::new(8);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "worker", 90);
    let first = harness.request_with_appointment("worker", "one", 5, Some("appointment"));
    prepare(&mut ledger, &first).unwrap();
    start(&mut ledger, &first, BEFORE, 13).unwrap();
    offboard(&mut ledger, 13);
    add_appointment(&mut ledger, "backup", "successor", 90, 13);
    let backup = harness.request_at("backup", "one", 5, Some("successor"), 13);
    let no_proof = effect_report(
        &first,
        "invalid",
        EffectFinding::AuthoritativeAbsence(" ".into()),
    );
    assert!(matches!(
        ledger.record_execution_effect_report(&caller("observer"), &no_proof, 14),
        Err(Error::InvalidEffectReport)
    ));
    let absence = effect_report(
        &first,
        "terminal-read-back",
        EffectFinding::AuthoritativeAbsence("receiver-terminal-absence-receipt".into()),
    );
    let original = ledger
        .record_execution_effect_report(&caller("observer"), &absence, 14)
        .unwrap();
    drop(ledger);

    let mut reopened = harness.ledger();
    assert_eq!(
        reopened
            .record_execution_effect_report(&caller("observer"), &absence, 16)
            .unwrap(),
        original
    );
    assert_eq!(
        execution_status(&reopened, &first).target,
        TargetSettlement::Absent
    );
    assert_eq!(
        execution_status(&reopened, &first).cost,
        CostSettlement::Unreported
    );
    assert!(matches!(
        start(&mut reopened, &first, BEFORE, 16),
        Ok(StartAttempt::Replay(_))
    ));
    assert!(matches!(
        observe(&mut reopened, &first, AFTER, "observer"),
        Err(Error::InvalidTransition)
    ));
    assert!(matches!(
        prepare_at(&mut reopened, &backup, 16),
        Err(Error::BudgetExceeded)
    ));
    settle(&mut reopened, &cost(&first, "old-cost", 3)).unwrap();
    assert!(prepare_at(&mut reopened, &backup, 16).is_ok());
}

#[test]
fn role_scope_prevents_issuing_a_grant_for_an_unrelated_target() {
    let harness = Harness::new(12);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "worker", 90);
    harness.request("worker", "two", 5);
    let grant = CaseStartGrant {
        id: "outside-role".into(),
        case_id: "worker".into(),
        principal: "worker".into(),
        window: WINDOW,
    };
    assert!(matches!(
        ledger.grant_appointment_start(&caller("owner"), "appointment", &grant, 12),
        Err(Error::AppointmentScopeMismatch)
    ));
    ledger.grant_case_start(&caller("owner"), &grant).unwrap();
}

#[test]
fn migrating_schema_five_preserves_the_attention_and_budget_tables() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("schema-five.sqlite3");
    {
        let database = rusqlite::Connection::open(&path).unwrap();
        database
            .execute_batch(include_str!("../src/schema.sql"))
            .unwrap();
        database
            .execute_batch(include_str!("../src/decisions.sql"))
            .unwrap();
        database
            .execute_batch(include_str!("../src/execution.sql"))
            .unwrap();
        database
            .execute_batch(include_str!("../src/attention.sql"))
            .unwrap();
        database.pragma_update(None, "user_version", 5).unwrap();
        database
            .execute_batch(
                "INSERT INTO decision_cases VALUES
                ('existing', 'owner', 'scheduler', 'release', 'update-readme',
                 'one/README.md', 1, 100, 20);
             INSERT INTO attention_questions (id, case_id, fact, opened_at)
                VALUES ('existing-question', 'existing', 'Relevant release date', 10);
             INSERT INTO execution_budgets VALUES ('period', 'owner', 'accountant', 6);",
            )
            .unwrap();
    }
    let mut ledger = Ledger::open(&path).unwrap();
    let question = ledger
        .attention_result(&caller("owner"), "existing-question", 12)
        .unwrap();
    assert_eq!(question.fact, "Relevant release date");
    role_fixture(&mut ledger, "worker", 90);
    assert_eq!(
        ledger
            .appointment_status(&caller("owner"), "appointment")
            .unwrap()
            .state,
        AppointmentState::Active
    );
}

#[test]
fn cutoff_revokes_preexisting_one_off_grants_in_the_exact_appointment_scope() {
    let harness = Harness::new(20);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "worker", 90);
    let one_off = harness.request("worker", "one", 6);
    prepare(&mut ledger, &one_off).unwrap();

    for (id, owner, purpose, target, principal) in [
        (
            "other-purpose",
            "owner",
            "review-readme",
            "one/README.md",
            "worker",
        ),
        (
            "other-target",
            "owner",
            "update-readme",
            "two/README.md",
            "worker",
        ),
        (
            "other-principal",
            "owner",
            "update-readme",
            "one/README.md",
            "backup",
        ),
        (
            "other-owner",
            "other-owner",
            "update-readme",
            "one/README.md",
            "worker",
        ),
    ] {
        ledger
            .create_case(
                &caller(owner),
                &CaseSpec {
                    scope: WikiScope {
                        owner: "scheduler".into(),
                        document: "scope".into(),
                        case_id: id.into(),
                        purpose: purpose.into(),
                    },
                    target: target.into(),
                    window: WINDOW,
                    max_source_age: 20,
                },
            )
            .unwrap();
        ledger
            .grant_case_start(
                &caller(owner),
                &CaseStartGrant {
                    id: id.into(),
                    case_id: id.into(),
                    principal: principal.into(),
                    window: WINDOW,
                },
            )
            .unwrap();
    }

    offboard(&mut ledger, 13);
    drop(ledger);
    let mut reopened = harness.ledger();
    assert!(matches!(
        reopened.check_case_start(
            &caller("worker"),
            &one_off.case_id,
            &one_off.approval_id,
            &target(&one_off, BEFORE),
            13
        ),
        Err(Error::CaseGrantDenied)
    ));
    assert!(start(&mut reopened, &one_off, BEFORE, 13).is_err());
    assert_eq!(
        execution_status(&reopened, &one_off).target,
        TargetSettlement::Cancelled
    );
    assert_eq!(
        execution_status(&reopened, &one_off).cost,
        CostSettlement::Released
    );

    let db = rusqlite::Connection::open(&harness.path).unwrap();
    let unaffected: i64 = db
        .query_row(
            "SELECT COUNT(*) FROM case_start_grants
         WHERE id IN ('other-purpose', 'other-target', 'other-principal', 'other-owner') AND revoked = 0",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(unaffected, 4);
}

#[test]
fn cutoff_keeps_a_pre_cutoff_one_off_receipt_and_its_holds() {
    let harness = Harness::new(20);
    let mut ledger = harness.ledger();
    role_fixture(&mut ledger, "worker", 90);
    let one_off = harness.request("worker", "one", 6);
    let contender = harness.request("backup", "one", 6);
    prepare(&mut ledger, &one_off).unwrap();
    let StartAttempt::Started(original) = start(&mut ledger, &one_off, BEFORE, 13).unwrap() else {
        panic!("expected a consumed start");
    };
    offboard(&mut ledger, 13);
    drop(ledger);

    let mut reopened = harness.ledger();
    let reported = execution_status(&reopened, &one_off);
    assert_eq!(reported.target, TargetSettlement::InFlight);
    assert_eq!(reported.cost, CostSettlement::Unreported);
    assert_eq!(
        start(&mut reopened, &one_off, BEFORE, 14).unwrap(),
        StartAttempt::Replay(original)
    );
    assert!(matches!(
        prepare_at(&mut reopened, &contender, 14),
        Err(Error::PhysicalTargetBusy)
    ));
}

#[test]
fn legacy_executor_settles_before_and_after_unrelated_team_activation() {
    for upgrade in [false, true] {
        for expected in [
            TargetSettlement::Cancelled,
            TargetSettlement::Confirmed,
            TargetSettlement::Absent,
            TargetSettlement::Held(EffectUncertainty::Mismatch),
        ] {
            let h = Harness::new(2);
            let mut ledger = h.ledger();
            role_fixture(&mut ledger, "worker", 90);
            let req = h.request_with_appointment("worker", "one", 1, Some("appointment"));
            prepare(&mut ledger, &req).unwrap();
            if expected != TargetSettlement::Cancelled {
                start(&mut ledger, &req, BEFORE, 13).unwrap();
            }
            drop(ledger);
            // v10 allowed arbitrary role ids, including all four names reserved by v11.
            let db = rusqlite::Connection::open(&h.path).unwrap();
            db.execute_batch(
                "BEGIN; PRAGMA defer_foreign_keys=ON;
                UPDATE roles SET id='executor' WHERE id='editor';
                UPDATE appointments SET role_id='executor' WHERE id='appointment'; COMMIT;",
            )
            .unwrap();
            let owner = caller("owner");
            if upgrade {
                let mut ledger = h.ledger();
                ledger
                    .create_role(
                        &owner,
                        &RoleSpec {
                            id: "reviewer".into(),
                            purpose: "other".into(),
                            target_id: "two".into(),
                            device: "mac".into(),
                            physical_id: "two".into(),
                            budget_id: "period".into(),
                        },
                    )
                    .unwrap();
                ledger
                    .appoint_team(
                        &owner,
                        &AppointmentSpec {
                            id: "review".into(),
                            role_id: "reviewer".into(),
                            principal: "peer".into(),
                            connector: "link".into(),
                            window: WINDOW,
                        },
                        &VerifiedConnection::from_trusted_adapter(
                            caller("peer"),
                            caller("link"),
                            "mac",
                            100,
                            &["read", "propose"],
                        ),
                        0,
                        14,
                    )
                    .unwrap();
            }
            let mut ledger = Ledger::open_existing(h.path.canonicalize().unwrap()).unwrap();
            if expected == TargetSettlement::Cancelled {
                assert!(matches!(
                    start(&mut ledger, &req, BEFORE, 15),
                    Err(Error::AppointmentScopeMismatch)
                ));
                ledger
                    .cancel_prepared_execution(&owner, &req.id, 15)
                    .unwrap();
                assert_eq!(execution_status(&h.ledger(), &req).target, expected);
                continue;
            }
            assert!(matches!(
                observe(&mut ledger, &req, AFTER, "worker"),
                Err(Error::ObserverDenied)
            ));
            let mut wrong = effect_report(
                &req,
                "wrong",
                EffectFinding::AuthoritativeAbsence("proof".into()),
            );
            wrong.physical_id = "two".into();
            assert!(matches!(
                ledger.record_execution_effect_report(&caller("observer"), &wrong, 15),
                Err(Error::EffectMismatch)
            ));
            if expected == TargetSettlement::Confirmed {
                observe(&mut ledger, &req, AFTER, "observer").unwrap();
            } else {
                let finding = if expected == TargetSettlement::Absent {
                    EffectFinding::AuthoritativeAbsence("proof".into())
                } else {
                    EffectFinding::Mismatch(sha256(BEFORE))
                };
                ledger
                    .record_execution_effect_report(
                        &caller("observer"),
                        &effect_report(&req, "result", finding),
                        15,
                    )
                    .unwrap();
            }
            assert_eq!(execution_status(&h.ledger(), &req).target, expected);
        }
    }
}

fn replacement_grant(id: &str, operation: WikiOperation) -> WikiGrant {
    WikiGrant {
        id: id.into(),
        principal: "owner".into(),
        scope: WikiScope {
            owner: "scheduler".into(),
            document: "schedule-worker".into(),
            case_id: "worker".into(),
            purpose: "update-readme".into(),
        },
        operation,
        window: WINDOW,
    }
}

#[test]
fn wiki_revocation_releases_only_unstarted_work_and_requires_new_review() {
    let h = Harness::new(1);
    let mut req = h.request("worker", "one", 1);
    let scheduler = caller("scheduler");
    let owner = caller("owner");
    prepare(&mut h.ledger(), &req).unwrap();
    h.ledger()
        .revoke_wiki_access(&scheduler, "read-worker")
        .unwrap();
    let mut ledger = Ledger::open_existing(h.path.canonicalize().unwrap()).unwrap();
    assert_eq!(
        execution_status(&ledger, &req).target,
        TargetSettlement::Cancelled
    );
    assert_eq!(
        execution_status(&ledger, &req).cost,
        CostSettlement::Released
    );
    ledger
        .grant_wiki_access(&scheduler, &replacement_grant("new", WikiOperation::Read))
        .unwrap();
    assert!(
        ledger
            .pending_executions(&caller("worker"))
            .unwrap()
            .is_empty()
    );
    assert!(start(&mut ledger, &req, BEFORE, 14).is_err());
    assert!(prepare_at(&mut ledger, &req, 14).is_err());
    req.id = "fresh".into();
    assert!(matches!(
        prepare_at(&mut ledger, &req, 14),
        Err(Error::WikiDenied)
    ));
    req.approval_id = "new-review".into();
    ledger
        .approve_execution(
            &owner,
            &CaseApproval {
                id: req.approval_id.clone(),
                case_id: req.case_id.clone(),
                grant_id: "grant-worker".into(),
                source: SourceVersion {
                    revision: 1,
                    digest: sha256(b"Tuesday"),
                },
                target: target(&req, BEFORE),
            },
            &ExecutionPlan {
                native_target: req.native_target.clone(),
                budget_id: "period".into(),
                max_units: 1,
                observer: "observer".into(),
                effect_digest: sha256(AFTER),
            },
            15,
        )
        .unwrap();
    let intent = prepare_at(&mut ledger, &req, 16).unwrap();
    ledger
        .revoke_wiki_access(&scheduler, "read-worker")
        .unwrap();
    assert_eq!(
        ledger.pending_executions(&caller("worker")).unwrap(),
        vec![intent]
    );
    assert!(matches!(
        start(&mut ledger, &req, BEFORE, 17),
        Ok(StartAttempt::Started(_))
    ));
}

#[test]
fn wiki_revocation_blocks_duplicate_intent_but_preserves_started_receipt_and_hold() {
    for started in [false, true] {
        let h = Harness::new(1);
        let req = h.request("worker", "one", 1);
        prepare(&mut h.ledger(), &req).unwrap();
        let receipt = started.then(|| start(&mut h.ledger(), &req, BEFORE, 13).unwrap());
        h.ledger()
            .revoke_wiki_access(&caller("scheduler"), "read-worker")
            .unwrap();
        let mut ledger = h.ledger();
        assert!(matches!(
            prepare_at(&mut ledger, &req, 14),
            Err(Error::WikiDenied)
        ));
        if let Some(attempt) = receipt {
            let StartAttempt::Started(original) = attempt else {
                panic!("first start cannot replay")
            };
            assert_eq!(
                start(&mut ledger, &req, BEFORE, 15).unwrap(),
                StartAttempt::Replay(original)
            );
            assert_eq!(
                execution_status(&ledger, &req).target,
                TargetSettlement::InFlight
            );
            assert_eq!(
                execution_status(&ledger, &req).cost,
                CostSettlement::Unreported
            );
            observe(&mut ledger, &req, AFTER, "observer").unwrap();
        }
    }
}

#[test]
fn wiki_revocation_evicts_cached_snapshot_even_after_restart_and_regrant() {
    for op in [WikiOperation::Read, WikiOperation::Cache] {
        let h = Harness::new(1);
        h.request("worker", "one", 1);
        let mut ledger = h.ledger();
        let scheduler = caller("scheduler");
        let owner = caller("owner");
        let cache = replacement_grant("cache", WikiOperation::Cache);
        ledger.grant_wiki_access(&scheduler, &cache).unwrap();
        ledger
            .publish_wiki_page(&scheduler, &cache.scope.document, 1, 10, "snapshot")
            .unwrap();
        ledger.ingest_wiki(&owner, &cache.scope, 12).unwrap();
        ledger
            .revoke_wiki_access(
                &scheduler,
                if op == WikiOperation::Read {
                    "read-worker"
                } else {
                    "cache"
                },
            )
            .unwrap();
        drop(ledger);
        let mut ledger = h.ledger();
        ledger
            .grant_wiki_access(&scheduler, &replacement_grant("new", op))
            .unwrap();
        assert!(
            ledger
                .local_evidence(&owner, &cache.scope, 14)
                .unwrap()
                .is_empty()
        );
        ledger.ingest_wiki(&owner, &cache.scope, 15).unwrap();
        assert_eq!(
            ledger
                .local_evidence(&owner, &cache.scope, 16)
                .unwrap()
                .len(),
            1
        );
    }
}

#[test]
fn wiki_revocation_is_scoped_and_rolls_back_on_release_failure() {
    let h = Harness::new(1);
    let req = h.request("worker", "one", 1);
    let scheduler = caller("scheduler");
    let mut ledger = h.ledger();
    let original = prepare(&mut ledger, &req).unwrap();
    let mut peer = replacement_grant("peer", WikiOperation::Read);
    peer.principal = "peer".into();
    ledger.grant_wiki_access(&scheduler, &peer).unwrap();
    // A different principal keeps a separate receipt on the same v10 ledger.
    ledger
        .revoke_wiki_access_at(&scheduler, "peer", 13)
        .unwrap();
    assert_eq!(prepare_at(&mut ledger, &req, 13).unwrap(), original);
    // A fault in the last write must leave the grant, approval and claim intact.
    let db = rusqlite::Connection::open(&h.path).unwrap();
    db.execute_batch(
        "CREATE TRIGGER fail_close BEFORE UPDATE OF execution_closed ON claims
                      BEGIN SELECT RAISE(ABORT,'synthetic failure'); END;",
    )
    .unwrap();
    assert!(matches!(
        ledger.revoke_wiki_access_at(&scheduler, "read-worker", 14),
        Err(Error::Sqlite(_))
    ));
    assert_eq!(prepare_at(&mut h.ledger(), &req, 14).unwrap(), original);
    assert_eq!(
        execution_status(&ledger, &req).target,
        TargetSettlement::Prepared
    );
    assert_eq!(
        h.ledger()
            .wiki_revocation_receipt(&scheduler, "read-worker")
            .unwrap(),
        None
    );
    assert_eq!(
        h.ledger()
            .wiki_cancellation_time(&caller("owner"), &req.id)
            .unwrap(),
        None
    );
    assert_eq!(
        db.query_row(
            "SELECT
        (SELECT count(*) FROM wiki_revocations WHERE grant_id='read-worker'),
        (SELECT count(*) FROM wiki_cancellations),
        (SELECT count(*) FROM revoked_case_approvals),
        (SELECT count(*) FROM claims WHERE execution_closed=0)",
            [],
            |r| Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?
            ))
        )
        .unwrap(),
        (0, 0, 0, 1)
    );
    db.execute_batch("DROP TRIGGER fail_close").unwrap();
    assert_eq!(
        ledger
            .revoke_wiki_access_at(&scheduler, "read-worker", 16)
            .unwrap()
            .revoked_at,
        Some(16)
    );
    assert_eq!(outbox_times(&h, &req), (12, None, Some(16)));
    assert_eq!(
        execution_status(&ledger, &req).target,
        TargetSettlement::Cancelled
    );
}

fn outbox_times(h: &Harness, req: &ExecutionRequest) -> (i64, Option<i64>, Option<i64>) {
    rusqlite::Connection::open(&h.path)
        .unwrap()
        .query_row(
            "SELECT prepared_at, started_at, cancelled_at FROM execution_outbox WHERE id=?1",
            [&req.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
}

#[test]
fn wiki_revocation_uses_trusted_time_and_preserves_the_first_receipt() {
    let h = Harness::new(1);
    let req = h.request("worker", "one", 1);
    let scheduler = caller("scheduler");
    prepare(&mut h.ledger(), &req).unwrap();
    let revoked_at = 19;

    let first = h
        .ledger()
        .revoke_wiki_access_at(&scheduler, "read-worker", revoked_at)
        .unwrap();
    assert_eq!(
        first,
        WikiRevocationReceipt {
            grant_id: "read-worker".into(),
            revoked_at: Some(19)
        }
    );
    assert_eq!(outbox_times(&h, &req), (12, None, Some(19)));
    let reopened = Ledger::open_existing(h.path.canonicalize().unwrap()).unwrap();
    assert_eq!(
        reopened
            .wiki_revocation_receipt(&scheduler, "read-worker")
            .unwrap(),
        Some(first.clone())
    );
    assert_eq!(
        reopened
            .wiki_cancellation_time(&caller("owner"), &req.id)
            .unwrap(),
        Some(WikiCancellationTime::Recorded(19))
    );
    assert!(
        reopened
            .wiki_cancellation_time(&scheduler, &req.id)
            .is_err()
    );
    assert!(matches!(
        reopened.wiki_revocation_receipt(&caller("worker"), "read-worker"),
        Err(Error::WikiDenied)
    ));
    reopened
        .grant_wiki_access(&scheduler, &replacement_grant("new", WikiOperation::Read))
        .unwrap();
    for tick in [24, 8] {
        assert_eq!(
            reopened
                .revoke_wiki_access_at(&scheduler, "read-worker", tick)
                .unwrap(),
            first
        );
    }
    reopened
        .revoke_wiki_access(&scheduler, "read-worker")
        .unwrap();
    assert_eq!(outbox_times(&h, &req), (12, None, Some(19)));
    assert_eq!(
        reopened.wiki_revocation_receipt(&scheduler, "new").unwrap(),
        None
    );
    assert_eq!(
        reopened
            .wiki_revocation_receipt(&scheduler, "read-worker")
            .unwrap(),
        Some(first)
    );
}

#[test]
fn wiki_revocation_distinguishes_a_same_tick_from_an_unknown_time() {
    for known in [true, false] {
        let h = Harness::new(1);
        let req = h.request("worker", "one", 1);
        let scheduler = caller("scheduler");
        prepare(&mut h.ledger(), &req).unwrap();
        if known {
            h.ledger()
                .revoke_wiki_access_at(&scheduler, "read-worker", 12)
                .unwrap();
        } else {
            h.ledger()
                .revoke_wiki_access(&scheduler, "read-worker")
                .unwrap();
        }
        assert_eq!(outbox_times(&h, &req), (12, None, Some(12)));
        let reopened = h.ledger();
        let first = reopened
            .revoke_wiki_access_at(&scheduler, "read-worker", 30)
            .unwrap();
        assert_eq!(first.revoked_at, known.then_some(12));
        let time = if known {
            WikiCancellationTime::Recorded(12)
        } else {
            WikiCancellationTime::LowerBound(12)
        };
        assert_eq!(
            reopened
                .wiki_cancellation_time(&caller("owner"), &req.id)
                .unwrap(),
            Some(time)
        );
    }
}

#[test]
fn wiki_revocation_rejects_backdating_and_preserves_a_committed_start() {
    let h = Harness::new(1);
    let req = h.request("worker", "one", 1);
    let scheduler = caller("scheduler");
    let mut ledger = h.ledger();
    prepare(&mut ledger, &req).unwrap();
    assert!(matches!(
        ledger.revoke_wiki_access_at(&caller("owner"), "read-worker", 14),
        Err(Error::WikiDenied)
    ));
    assert!(matches!(
        ledger.revoke_wiki_access_at(&scheduler, "read-worker", 11),
        Err(Error::InvalidTransition)
    ));
    assert_eq!(outbox_times(&h, &req), (12, None, None));
    assert_eq!(
        ledger
            .wiki_revocation_receipt(&scheduler, "read-worker")
            .unwrap(),
        None
    );
    let StartAttempt::Started(original) = start(&mut ledger, &req, BEFORE, 15).unwrap() else {
        panic!()
    };
    assert!(matches!(
        ledger.revoke_wiki_access_at(&scheduler, "read-worker", 14),
        Err(Error::InvalidTransition)
    ));
    assert_eq!(
        ledger
            .wiki_revocation_receipt(&scheduler, "read-worker")
            .unwrap(),
        None
    );
    let receipt = ledger
        .revoke_wiki_access_at(&scheduler, "read-worker", 17)
        .unwrap();
    assert_eq!(receipt.revoked_at, Some(17));
    assert_eq!(outbox_times(&h, &req), (12, Some(15), None));
    assert_eq!(
        ledger
            .wiki_cancellation_time(&caller("owner"), &req.id)
            .unwrap(),
        None
    );
    assert_eq!(
        start(&mut h.ledger(), &req, BEFORE, 20).unwrap(),
        StartAttempt::Replay(original)
    );
    assert_eq!(
        execution_status(&ledger, &req).target,
        TargetSettlement::InFlight
    );
}

#[test]
fn wiki_revocation_does_not_upgrade_an_unrelated_v10_writer() {
    let h = Harness::new(1);
    let req = h.request("worker", "one", 1);
    prepare(&mut h.ledger(), &req).unwrap();
    let other = rusqlite::Connection::open(&h.path).unwrap();
    h.ledger()
        .revoke_wiki_access_at(&caller("scheduler"), "read-worker", 19)
        .unwrap();
    assert_eq!(
        other
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap(),
        10
    );
    other
        .execute(
            "INSERT INTO execution_budgets VALUES ('other','other','other',1)",
            [],
        )
        .unwrap();
    let reopened = rusqlite::Connection::open(&h.path).unwrap();
    reopened
        .execute(
            "UPDATE execution_budgets SET unit_limit=2 WHERE id='other'",
            [],
        )
        .unwrap();
}

#[test]
fn wiki_revocation_of_redundant_grant_keeps_the_authorized_approval() {
    for until in [10, 100] {
        let h = Harness::new(1);
        let mut ledger = h.ledger();
        let scheduler = caller("scheduler");
        let mut extra = replacement_grant("extra", WikiOperation::Read);
        extra.window.until = until;
        ledger.grant_wiki_access(&scheduler, &extra).unwrap();
        let req = h.request("worker", "one", 1);
        let intent = prepare(&mut ledger, &req).unwrap();
        ledger
            .revoke_wiki_access_at(&scheduler, "extra", 14)
            .unwrap();
        assert_eq!(prepare_at(&mut h.ledger(), &req, 15).unwrap(), intent);
        assert_eq!(outbox_times(&h, &req), (12, None, None));
        ledger
            .revoke_wiki_access_at(&scheduler, "read-worker", 16)
            .unwrap();
        assert_eq!(outbox_times(&h, &req), (12, None, Some(16)));
    }
}

#[test]
fn wiki_revocation_keeps_old_versions_with_independent_read_and_cache_grants() {
    for op in [WikiOperation::Read, WikiOperation::Cache] {
        let h = Harness::new(1);
        let mut ledger = h.ledger();
        let scheduler = caller("scheduler");
        let owner = caller("owner");
        h.request("worker", "one", 1);
        let cache = replacement_grant("cache", WikiOperation::Cache);
        ledger.grant_wiki_access(&scheduler, &cache).unwrap();
        ledger
            .grant_wiki_access(&scheduler, &replacement_grant("extra", op))
            .unwrap();
        ledger
            .publish_wiki_page(&scheduler, &cache.scope.document, 1, 10, "old")
            .unwrap();
        let old = ledger.ingest_wiki(&owner, &cache.scope, 12).unwrap();
        ledger
            .publish_wiki_page(&scheduler, &cache.scope.document, 2, 13, "new")
            .unwrap();
        ledger.revoke_wiki_access(&scheduler, "extra").unwrap();
        assert_eq!(
            h.ledger().local_evidence(&owner, &cache.scope, 14).unwrap(),
            vec![old]
        );
        ledger
            .revoke_wiki_access_at(
                &scheduler,
                if op == WikiOperation::Read {
                    "read-worker"
                } else {
                    "cache"
                },
                15,
            )
            .unwrap();
        ledger
            .grant_wiki_access(&scheduler, &replacement_grant("fresh", op))
            .unwrap();
        assert!(
            ledger
                .local_evidence(&owner, &cache.scope, 16)
                .unwrap()
                .is_empty()
        );
    }
}

#[test]
fn later_grants_cannot_reauthorize_an_old_approval_or_cached_version() {
    let h = Harness::new(1);
    let scheduler = caller("scheduler");
    let owner = caller("owner");
    let mut ledger = h.ledger();
    let mut short = replacement_grant("short", WikiOperation::Read);
    short.window.until = 13;
    ledger.grant_wiki_access(&scheduler, &short).unwrap();
    let req = h.request("worker", "one", 1);
    let scope = &short.scope;
    ledger
        .grant_wiki_access(
            &scheduler,
            &replacement_grant("cache", WikiOperation::Cache),
        )
        .unwrap();
    ledger
        .publish_wiki_page(&scheduler, &scope.document, 1, 10, "first")
        .unwrap();
    ledger.ingest_wiki(&owner, scope, 12).unwrap();
    prepare(&mut ledger, &req).unwrap();
    ledger
        .revoke_wiki_access(&scheduler, "read-worker")
        .unwrap();
    assert!(prepare_at(&mut ledger, &req, 12).is_ok());
    ledger
        .grant_wiki_access(&scheduler, &replacement_grant("later", WikiOperation::Read))
        .unwrap();
    assert!(matches!(
        prepare_at(&mut ledger, &req, 14),
        Err(Error::WikiDenied)
    ));
    assert!(ledger.local_evidence(&owner, scope, 14).unwrap().is_empty());
    ledger
        .revoke_wiki_access_at(&scheduler, "short", 15)
        .unwrap();
    assert_eq!(
        execution_status(&ledger, &req).target,
        TargetSettlement::Cancelled
    );
    ledger.ingest_wiki(&owner, scope, 16).unwrap();
    assert_eq!(ledger.local_evidence(&owner, scope, 16).unwrap().len(), 1);
}

#[test]
fn replay_of_a_one_off_intent_also_requires_the_original_start_grant() {
    let h = Harness::new(1);
    let req = h.request("worker", "one", 1);
    let mut ledger = h.ledger();
    let intent = prepare(&mut ledger, &req).unwrap();
    assert_eq!(prepare_at(&mut ledger, &req, 13).unwrap(), intent);
    ledger
        .revoke_case_start(&caller("owner"), "grant-worker")
        .unwrap();
    assert!(matches!(
        prepare_at(&mut h.ledger(), &req, 14),
        Err(Error::CaseGrantDenied)
    ));
}

#[test]
fn unclocked_v10_writer_also_cancels_the_last_read_and_cannot_reuse_an_approval() {
    let h = Harness::new(1);
    let req = h.request("worker", "one", 1);
    prepare(&mut h.ledger(), &req).unwrap();
    let legacy = rusqlite::Connection::open(&h.path).unwrap();
    legacy
        .execute(
            "UPDATE wiki_grants SET revoked = 1 WHERE id = 'read-worker' AND owner = 'scheduler'",
            [],
        )
        .unwrap();
    assert_eq!(outbox_times(&h, &req), (12, None, Some(12)));
    let ledger = h.ledger();
    assert_eq!(
        ledger
            .wiki_cancellation_time(&caller("owner"), &req.id)
            .unwrap(),
        Some(WikiCancellationTime::LowerBound(12))
    );
    ledger
        .grant_wiki_access(
            &caller("scheduler"),
            &replacement_grant("new", WikiOperation::Read),
        )
        .unwrap();
    // Old clients have no knowledge of the approval tombstone.
    let err = legacy
        .execute(
            "INSERT INTO execution_outbox (id,approval_id,prepared_at)
                            VALUES ('another', 'approve-worker', 14)",
            [],
        )
        .unwrap_err();
    assert!(err.to_string().contains("wiki approval revoked"));
}

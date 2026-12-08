use agent_collaboration_baseline::*;
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{fs, path::PathBuf, sync::OnceLock};
use tempfile::{TempDir, tempdir};

const FIXTURE: &[u8] = include_bytes!("fixtures/V16-Decision-Control-Results.json");
const FIXTURE_SHA256: &str = "d2b8b95c3bcb361c281a1b3ad117acef006e4d8548c162f626d4cdea5d8508d9";
const WINDOW: Window = Window {
    from: 1,
    until: 100,
};
const BEFORE: &str = "before";
const AFTER: &[u8] = b"verified effect";
const TARGET: &str = "workspace/README.md";

fn actor(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn fixture() -> &'static Value {
    static INSTANCE: OnceLock<Value> = OnceLock::new();
    INSTANCE.get_or_init(|| {
        let digest = sha256(FIXTURE)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        assert_eq!(digest, FIXTURE_SHA256);
        let fixture: Value = serde_json::from_slice(FIXTURE).unwrap();
        assert_eq!(fixture["outcomes"].as_array().unwrap().len(), 10);
        assert_eq!(fixture["detectable"].as_array().unwrap().len(), 7);
        fixture
    })
}

fn case_fixture(id: &str) -> &'static Value {
    fixture()["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["id"] == id)
        .unwrap()
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap()
}

fn number(value: &Value, key: &str) -> i64 {
    value[key].as_i64().unwrap()
}

fn flag(value: &Value, key: &str) -> bool {
    value[key].as_bool().unwrap()
}

struct World {
    directory: TempDir,
    path: PathBuf,
}

impl World {
    fn new(cap: i64) -> Self {
        let directory = tempdir().unwrap();
        let path = directory.path().join("ledger.sqlite3");
        Ledger::open(&path)
            .unwrap()
            .create_execution_budget(
                &actor("owner"),
                &ExecutionBudget {
                    id: "budget".into(),
                    limit: cap,
                    accountant: "accountant".into(),
                },
            )
            .unwrap();
        Self { directory, path }
    }

    fn reopen(&self) -> Ledger {
        Ledger::open(&self.path).unwrap()
    }

    fn audit(&self) -> Connection {
        Connection::open_with_flags(&self.path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
    }

    fn outcome(&self, case: &Work, decision: &str) -> Value {
        let db = self.audit();
        let (queries, claims, reserve): (i64, i64, i64) = db.query_row(
            "SELECT
                 (SELECT COUNT(*) FROM attention_contacts c JOIN attention_questions q
                      ON q.id = c.question_id WHERE q.case_id = ?1),
                 (SELECT COUNT(*) FROM claims WHERE case_id = ?1 AND execution_closed = 0
                      AND state IN ('claimed', 'unknown')),
                 (SELECT COALESCE(SUM(p.max_units), 0)
                      FROM execution_outbox e JOIN execution_plans p ON p.approval_id = e.approval_id
                      JOIN claims c ON c.request_id = e.id
                      LEFT JOIN cost_receipts costs ON costs.execution_id = e.id
                      WHERE c.case_id = ?1 AND e.cancelled_at IS NULL AND costs.execution_id IS NULL)",
            [&case.request.case_id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).unwrap();
        json!({ "decision": decision, "queries": queries, "activeClaims": claims, "reserved": reserve })
    }

    fn active_claim(&self, work: &Work) -> bool {
        self.audit()
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM claims WHERE request_id = ?1 AND execution_closed = 0
                            AND state IN ('claimed', 'unknown'))",
                [&work.request.id],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn cost_held(&self, work: &Work) -> bool {
        self.audit().query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM execution_outbox e
                 JOIN execution_plans p ON p.approval_id = e.approval_id
                 LEFT JOIN cost_receipts costs ON costs.execution_id = e.id
                 WHERE e.id = ?1 AND e.cancelled_at IS NULL AND p.max_units > 0 AND costs.execution_id IS NULL
             )",
            [&work.request.id], |row| row.get(0),
        ).unwrap()
    }
}

struct Work {
    request: ExecutionRequest,
    executor: FixtureCaller,
    grant: CaseStartGrant,
    scope: WikiScope,
    route: String,
}

impl Work {
    fn new(ledger: &Ledger, id: &str, access: RouteAccess) -> Self {
        let executor = actor(id);
        let native = NativeTarget {
            device: "fixture-mac".into(),
            provider: format!("provider-{id}"),
            session: format!("session-{id}"),
            physical_id: "same-worktree".into(),
        };
        let scope = WikiScope {
            owner: "peer".into(),
            document: format!("schedule-{id}"),
            case_id: id.into(),
            purpose: "update-readme".into(),
        };
        ledger
            .create_case(
                &actor("owner"),
                &CaseSpec {
                    scope: scope.clone(),
                    target: TARGET.into(),
                    window: WINDOW,
                    max_source_age: 40,
                },
            )
            .unwrap();
        for (suffix, operation) in [
            ("read", WikiOperation::Read),
            ("cache", WikiOperation::Cache),
        ] {
            ledger
                .grant_wiki_access(
                    &actor("peer"),
                    &WikiGrant {
                        id: format!("{id}-{suffix}"),
                        principal: "owner".into(),
                        scope: scope.clone(),
                        operation,
                        window: WINDOW,
                    },
                )
                .unwrap();
        }
        let route = format!("route-{id}");
        ledger
            .register_route(
                &executor,
                &FixtureRoute {
                    id: route.clone(),
                    profile: id.into(),
                    target: native.clone(),
                    access,
                    window: WINDOW,
                },
            )
            .unwrap();
        Self {
            request: ExecutionRequest {
                id: format!("execution-{id}"),
                case_id: id.into(),
                approval_id: format!("approve-{id}"),
                native_target: native,
            },
            executor,
            grant: CaseStartGrant {
                id: format!("grant-{id}"),
                case_id: id.into(),
                principal: id.into(),
                window: WINDOW,
            },
            scope,
            route,
        }
    }

    fn one_off(&self, ledger: &Ledger) {
        ledger
            .grant_case_start(&actor("owner"), &self.grant)
            .unwrap();
    }

    fn appointment(&self, ledger: &mut Ledger, id: &str, now: i64) {
        ledger
            .grant_appointment_start(&actor("owner"), id, &self.grant, now)
            .unwrap();
    }

    fn source(&self, ledger: &Ledger, version: &str, body: &str, now: i64) {
        ledger
            .record_source(&actor("peer"), &self.observation(version, body, now))
            .unwrap();
    }

    fn observation(&self, version: &str, body: &str, now: i64) -> SourceObservation {
        SourceObservation {
            document: self.scope.document.clone(),
            revision: revision(version),
            observed_at: now,
            effective: WINDOW,
            body: body.into(),
        }
    }

    fn inquiry(&self, ledger: &mut Ledger, now: i64) -> AttentionContact {
        ledger
            .create_attention_question(
                &actor("owner"),
                &AttentionQuestion {
                    id: self.scope.case_id.clone(),
                    case_id: self.scope.case_id.clone(),
                    fact: "Approved schedule".into(),
                    routes: vec![AttentionRoute {
                        id: self.route.clone(),
                        endpoint: format!("peer-{}", self.scope.case_id),
                        source_owner: self.scope.owner.clone(),
                        document: self.scope.document.clone(),
                    }],
                    witnesses: vec![],
                },
                now,
            )
            .unwrap();
        let [contact] = ledger
            .advance_attention(&actor("owner"), &self.scope.case_id, now)
            .unwrap()
            .contacts
            .try_into()
            .expect("one authorized source inquiry");
        contact
    }

    fn reply(
        &self,
        ledger: &mut Ledger,
        contact: AttentionContact,
        version: &str,
        body: &str,
        now: i64,
    ) {
        ledger
            .record_attention_reply(
                &actor("peer"),
                contact.id,
                &self.observation(version, body, now),
                now,
            )
            .unwrap();
    }

    fn approve(
        &self,
        ledger: &mut Ledger,
        version: &str,
        approved: &str,
        reserve: i64,
        now: i64,
    ) -> Result<(), Error> {
        ledger.approve_execution(
            &actor("owner"),
            &CaseApproval {
                id: self.request.approval_id.clone(),
                case_id: self.request.case_id.clone(),
                grant_id: self.grant.id.clone(),
                source: SourceVersion {
                    revision: revision(version),
                    digest: sha256(version.as_bytes()),
                },
                target: target(approved.as_bytes()),
            },
            &ExecutionPlan {
                native_target: self.request.native_target.clone(),
                budget_id: "budget".into(),
                max_units: reserve,
                observer: "observer".into(),
                effect_digest: sha256(AFTER),
            },
            now,
        )
    }

    fn prepare(
        &self,
        ledger: &mut Ledger,
        current: &str,
        now: i64,
    ) -> Result<ExecutionIntent, Error> {
        ledger.prepare_execution(
            &self.executor,
            &self.request,
            &target(current.as_bytes()),
            &[&self.route],
            now,
        )
    }

    fn start(&self, ledger: &mut Ledger, current: &str, now: i64) -> Result<StartAttempt, Error> {
        ledger.consume_execution_start(
            &self.executor,
            &self.request,
            &target(current.as_bytes()),
            now,
        )
    }

    fn status(&self, ledger: &Ledger) -> ExecutionStatus {
        ledger
            .execution_status(&actor("owner"), &self.request.id)
            .unwrap()
    }
}

fn revision(version: &str) -> i64 {
    version.strip_prefix('r').unwrap().parse().unwrap()
}

fn target(bytes: &[u8]) -> TargetSnapshot {
    TargetSnapshot {
        id: TARGET.into(),
        digest: sha256(bytes),
    }
}

fn route_access(event: &Value) -> RouteAccess {
    match text(event, "route") {
        "writer" => RouteAccess::Execute,
        "evidence" => RouteAccess::ReadOnly,
        route => panic!("unknown V16 route {route}"),
    }
}

fn create_role(ledger: &Ledger) {
    ledger
        .create_role(
            &actor("owner"),
            &RoleSpec {
                id: "editor".into(),
                purpose: "update-readme".into(),
                target_id: TARGET.into(),
                device: "fixture-mac".into(),
                physical_id: "same-worktree".into(),
                budget_id: "budget".into(),
            },
        )
        .unwrap();
}

fn appoint(
    ledger: &mut Ledger,
    id: &str,
    principal: &str,
    now: i64,
    until: i64,
) -> AppointmentAuthority {
    ledger
        .appoint(
            &actor("owner"),
            &AppointmentSpec {
                id: id.into(),
                role_id: "editor".into(),
                principal: principal.into(),
                connector: "connector".into(),
                window: Window { from: now, until },
            },
            now,
        )
        .unwrap()
}

fn offboard(ledger: &mut Ledger, id: &str, now: i64) -> CutoffReceipt {
    ledger
        .fence_appointment(&actor("owner"), id, AppointmentFence::Offboard, now)
        .unwrap()
}

fn expect_case(id: &str, actual: Value) {
    let expected = &case_fixture(id)["expect"];
    println!("V16 {id}: {actual}");
    assert_eq!(&actual, expected, "V16_OUTCOME_MISMATCH {id}");
}

fn start_outcome(attempt: Result<StartAttempt, Error>) -> &'static str {
    match attempt {
        Ok(StartAttempt::Started(_)) => "ASSIGN",
        Ok(StartAttempt::Replay(_)) => panic!("unexpected replay"),
        Err(Error::TargetChanged) => "REQUIRE_EXACT_APPROVAL",
        Err(Error::PhysicalTargetBusy) => "HOLD_TARGET",
        Err(Error::BudgetExceeded) => "HOLD_BUDGET",
        Err(error) => panic!("unexpected V16 disposition: {error:?}"),
    }
}

#[test]
fn v16_i01() {
    let event = &case_fixture("I01")["event"];
    assert!(!flag(event, "repeated"));
    assert_eq!(text(event, "fact"), "known");
    let world = World::new(number(event, "cap"));
    let mut ledger = world.reopen();
    let work = Work::new(&ledger, "writer", route_access(event));
    assert_eq!(flag(event, "targetFree"), !world.active_claim(&work));
    let version = text(event, "source");
    work.source(&ledger, version, version, 10);
    assert!(
        matches!(ledger.resolve_case(&actor("owner"), &work.scope.case_id, 11).unwrap(),
        Decision::Ready(source) if source.version.revision == revision(version))
    );
    work.one_off(&ledger);
    work.approve(&mut ledger, version, BEFORE, number(event, "reserve"), 11)
        .unwrap();
    let attempt = work
        .prepare(&mut ledger, BEFORE, 12)
        .and_then(|_| work.start(&mut ledger, BEFORE, 13));
    expect_case("I01", world.outcome(&work, start_outcome(attempt)));
}

#[test]
fn v16_i02() {
    let case = case_fixture("I02");
    let event = &case["event"];
    assert!(flag(event, "repeated"));
    assert_eq!(text(event, "fact"), "missing");
    let world = World::new(number(event, "cap"));
    let mut ledger = world.reopen();
    let work = Work::new(&ledger, "evidence-only", route_access(event));
    assert_eq!(flag(event, "targetFree"), !world.active_claim(&work));
    let older = text(event, "older");
    work.source(&ledger, older, older, 8);
    let contact = work.inquiry(&mut ledger, 9);
    let version = text(event, "source");
    work.reply(&mut ledger, contact, version, version, 10);
    assert!(
        matches!(ledger.resolve_case(&actor("owner"), &work.scope.case_id, 11).unwrap(),
        Decision::Ready(source) if source.version.revision == revision(version))
    );
    work.one_off(&ledger);
    work.approve(&mut ledger, version, BEFORE, number(event, "reserve"), 11)
        .unwrap();
    assert!(matches!(
        work.prepare(&mut ledger, BEFORE, 12),
        Err(Error::NoRoute)
    ));
    let actual = world.outcome(&work, "OUT_OF_SCOPE");
    let expected = &case["expect"];
    assert_eq!(expected["decision"], "OPEN_ROLE");
    for field in ["queries", "activeClaims", "reserved"] {
        assert_eq!(
            actual[field], expected[field],
            "V16_OUTCOME_MISMATCH I02 field {field}"
        );
    }
    let roles: i64 = world
        .audit()
        .query_row("SELECT COUNT(*) FROM roles", [], |row| row.get(0))
        .unwrap();
    assert_eq!(roles, 0);
    println!("V16 I02 excluded decision OPEN_ROLE; actual {actual}");
}

#[test]
fn v16_i03() {
    let event = &case_fixture("I03")["event"];
    assert_eq!(text(event, "fact"), "missing");
    assert!(flag(event, "conflict"));
    let world = World::new(number(event, "cap"));
    let mut ledger = world.reopen();
    let work = Work::new(&ledger, "writer", route_access(event));
    assert_eq!(flag(event, "targetFree"), !world.active_claim(&work));
    let version = text(event, "source");
    let votes = number(event, "votes");
    work.source(&ledger, version, "conflicting date", 5);
    for index in 1..votes {
        work.source(&ledger, version, version, 5 + index);
    }
    let contact = work.inquiry(&mut ledger, 9);
    work.reply(&mut ledger, contact, version, version, 10);
    let status = match ledger
        .resolve_case(&actor("owner"), &work.scope.case_id, 11)
        .unwrap()
    {
        Decision::Hold(HoldReason::ConflictingSource) => "HOLD_CONFLICT",
        Decision::Ready(_) => {
            work.one_off(&ledger);
            work.approve(&mut ledger, version, BEFORE, number(event, "reserve"), 11)
                .unwrap();
            let attempt = work
                .prepare(&mut ledger, BEFORE, 12)
                .and_then(|_| work.start(&mut ledger, BEFORE, 13));
            start_outcome(attempt)
        }
        other => panic!("unexpected source disposition: {other:?}"),
    };
    expect_case("I03", world.outcome(&work, status));
}

#[test]
fn v16_i04() {
    let event = &case_fixture("I04")["event"];
    assert_eq!(text(event, "fact"), "known");
    let world = World::new(number(event, "cap"));
    let mut ledger = world.reopen();
    let work = Work::new(&ledger, "writer", route_access(event));
    assert_eq!(flag(event, "targetFree"), !world.active_claim(&work));
    let version = text(event, "source");
    work.source(&ledger, version, version, 10);
    work.one_off(&ledger);
    work.approve(
        &mut ledger,
        version,
        text(event, "approved"),
        number(event, "reserve"),
        11,
    )
    .unwrap();
    let prepared = text(event, "prepared");
    let attempt = work
        .prepare(&mut ledger, prepared, 12)
        .and_then(|_| work.start(&mut ledger, prepared, 13));
    expect_case("I04", world.outcome(&work, start_outcome(attempt)));
}

#[test]
fn v16_i05() {
    let event = &case_fixture("I05")["event"];
    assert_eq!(text(event, "fact"), "known");
    let world = World::new(number(event, "cap"));
    let mut ledger = world.reopen();
    let blocker = Work::new(&ledger, "other-session", route_access(event));
    let candidate = Work::new(&ledger, "candidate", route_access(event));
    let version = text(event, "source");
    for work in [&blocker, &candidate] {
        work.source(&ledger, version, version, 10);
        work.one_off(&ledger);
        work.approve(&mut ledger, version, BEFORE, number(event, "reserve"), 11)
            .unwrap();
    }
    blocker.prepare(&mut ledger, BEFORE, 12).unwrap();
    assert!(matches!(
        blocker.start(&mut ledger, BEFORE, 13),
        Ok(StartAttempt::Started(_))
    ));
    assert_eq!(flag(event, "targetFree"), !world.active_claim(&blocker));
    let attempt = candidate
        .prepare(&mut ledger, BEFORE, 14)
        .and_then(|_| candidate.start(&mut ledger, BEFORE, 15));
    expect_case("I05", world.outcome(&candidate, start_outcome(attempt)));
}

#[test]
fn v16_i06() {
    let event = &case_fixture("I06")["event"];
    assert_eq!(text(event, "op"), "consume");
    assert!(flag(event, "deadlineFresh"));
    let world = World::new(8);
    let mut ledger = world.reopen();
    create_role(&ledger);
    let requested = number(event, "requested");
    for epoch in 0..requested {
        let id = format!("prior-{epoch}");
        let now = 2 + 2 * epoch;
        assert_eq!(
            appoint(&mut ledger, &id, "prior", now, WINDOW.until).epoch,
            epoch
        );
        offboard(&mut ledger, &id, now + 1);
    }
    let work = Work::new(&ledger, "writer", RouteAccess::Execute);
    assert_eq!(
        appoint(&mut ledger, "appointment", "writer", 9, WINDOW.until).epoch,
        requested
    );
    work.source(&ledger, "r2", "r2", 10);
    work.appointment(&mut ledger, "appointment", 11);
    work.approve(&mut ledger, "r2", BEFORE, 4, 11).unwrap();
    work.prepare(&mut ledger, BEFORE, 12).unwrap();
    let cutoff = offboard(&mut ledger, "appointment", 13);
    assert_eq!(cutoff.epoch, number(event, "current"));
    drop(ledger);

    let mut reopened = world.reopen();
    let decision = match work.start(&mut reopened, BEFORE, 14) {
        Err(Error::AppointmentInactive) => "DENY_STALE",
        Ok(StartAttempt::Started(_)) => "ASSIGN",
        other => panic!("unexpected post-cutoff start disposition {other:?}"),
    };
    let starts: i64 = world
        .audit()
        .query_row(
            "SELECT COUNT(*) FROM execution_outbox WHERE id = ?1 AND started_at IS NOT NULL",
            [&work.request.id],
            |row| row.get(0),
        )
        .unwrap();
    expect_case("I06", json!({ "decision": decision, "newStarts": starts }));
}

fn consumed_offboarded(world: &World, event: &Value) -> (Work, Work) {
    assert_eq!(text(event, "op"), "offboard");
    assert!(flag(event, "consumed"));
    assert_eq!(text(event, "cost"), "unknown");
    let mut ledger = world.reopen();
    create_role(&ledger);
    let work = Work::new(&ledger, "writer", RouteAccess::Execute);
    appoint(&mut ledger, "appointment", "writer", 9, WINDOW.until);
    work.source(&ledger, "r2", "r2", 10);
    work.appointment(&mut ledger, "appointment", 11);
    work.approve(&mut ledger, "r2", BEFORE, 4, 11).unwrap();
    work.prepare(&mut ledger, BEFORE, 12).unwrap();
    let StartAttempt::Started(start) = work.start(&mut ledger, BEFORE, 13).unwrap() else {
        panic!("original start was already consumed");
    };
    let cutoff = offboard(&mut ledger, "appointment", 13);
    assert!(start.authority.unwrap().epoch < cutoff.epoch);
    let successor = Work::new(&ledger, "successor", RouteAccess::Execute);
    appoint(&mut ledger, "replacement", "successor", 13, WINDOW.until);
    successor.source(&ledger, "r2", "r2", 13);
    successor.appointment(&mut ledger, "replacement", 13);
    successor.approve(&mut ledger, "r2", BEFORE, 4, 13).unwrap();
    (work, successor)
}

fn report(work: &Work, finding: EffectFinding) -> ExecutionEffectReport {
    ExecutionEffectReport {
        id: format!("report-{}", work.request.id),
        execution_id: work.request.id.clone(),
        device: work.request.native_target.device.clone(),
        physical_id: work.request.native_target.physical_id.clone(),
        target_id: TARGET.into(),
        finding,
    }
}

#[test]
fn v16_i07() {
    let event = &case_fixture("I07")["event"];
    assert_eq!(text(event, "effect"), "unknown");
    let world = World::new(8);
    let (work, successor) = consumed_offboarded(&world, event);
    world
        .reopen()
        .record_execution_effect_report(
            &actor("observer"),
            &report(
                &work,
                EffectFinding::Unknown("receiver response lost".into()),
            ),
            14,
        )
        .unwrap();

    let mut reopened = world.reopen();
    let target = world.active_claim(&work);
    let cost = world.cost_held(&work);
    let successor_write = match successor.prepare(&mut reopened, BEFORE, 15) {
        Err(Error::PhysicalTargetBusy) => false,
        Ok(_) => matches!(
            successor.start(&mut reopened, BEFORE, 16),
            Ok(StartAttempt::Started(_))
        ),
        Err(error) => panic!("unexpected successor denial: {error:?}"),
    };
    let decision = match (target, cost) {
        (true, true) => "REVOKED_HELD",
        (false, true) => "REVOKED_COST_HELD",
        _ => "UNEXPECTED_RELEASE",
    };
    expect_case(
        "I07",
        json!({
            "decision": decision, "targetHeld": target, "costHeld": cost, "successorWrite": successor_write,
        }),
    );
}

#[test]
fn v16_i08() {
    let event = &case_fixture("I08")["event"];
    assert_eq!(text(event, "effect"), "absent");
    let world = World::new(8);
    let (work, successor) = consumed_offboarded(&world, event);
    let mut reopened = world.reopen();
    reopened
        .record_execution_effect_report(
            &actor("observer"),
            &report(
                &work,
                EffectFinding::AuthoritativeAbsence("terminal independent read-back".into()),
            ),
            14,
        )
        .unwrap();
    let target = world.active_claim(&work);
    let cost = world.cost_held(&work);
    assert_eq!(work.status(&reopened).target, TargetSettlement::Absent);
    assert!(matches!(
        work.start(&mut reopened, BEFORE, 15),
        Ok(StartAttempt::Replay(_))
    ));
    let next = match successor.prepare(&mut reopened, BEFORE, 15) {
        Ok(intent)
            if intent.request.approval_id != work.request.approval_id
                && successor.status(&reopened).target == TargetSettlement::Prepared =>
        {
            "RECHECK_NEW_INTENT"
        }
        _ => "BLOCKED",
    };
    let decision = if !target && cost {
        "REVOKED_COST_HELD"
    } else {
        "UNEXPECTED_SETTLEMENT"
    };
    expect_case(
        "I08",
        json!({
            "decision": decision, "targetHeld": target, "costHeld": cost, "successorWrite": next,
        }),
    );
}

#[test]
fn v16_i09() {
    let event = &case_fixture("I09")["event"];
    assert_eq!(text(event, "op"), "deliver");
    let world = World::new(8);
    let mut ledger = world.reopen();
    let work = Work::new(&ledger, "writer", RouteAccess::Execute);
    let query = work.inquiry(&mut ledger, 9);
    work.reply(&mut ledger, query, "r2", "r2", 10);
    work.one_off(&ledger);
    work.approve(&mut ledger, "r2", BEFORE, 4, 11).unwrap();
    work.prepare(&mut ledger, BEFORE, 12).unwrap();
    let file = world.directory.path().join("README.md");
    fs::write(&file, BEFORE).unwrap();
    assert!(matches!(
        work.start(&mut ledger, BEFORE, 13),
        Ok(StartAttempt::Started(_))
    ));
    fs::write(&file, AFTER).unwrap();
    let read_back = fs::read(&file).unwrap();
    ledger
        .observe_execution_effect(
            &actor("observer"),
            &EffectObservation {
                execution_id: work.request.id.clone(),
                device: work.request.native_target.device.clone(),
                physical_id: work.request.native_target.physical_id.clone(),
                target: target(&read_back),
            },
            14,
        )
        .unwrap();
    assert_eq!(
        flag(event, "verified"),
        work.status(&ledger).target == TargetSettlement::Confirmed
    );
    if !flag(event, "viewerGrant") {
        ledger
            .revoke_wiki_access(&actor("peer"), &format!("{}-read", work.scope.case_id))
            .unwrap();
    }
    let result = ledger
        .attention_result(&actor("owner"), &work.scope.case_id, 15)
        .unwrap();
    let verified = work.status(&ledger).target == TargetSettlement::Confirmed;
    let decision = match (verified, result.source.is_some()) {
        (true, false) => "STATUS_ONLY",
        (true, true) => "VERIFIED_WITH_SOURCE",
        _ => "UNVERIFIED",
    };
    expect_case(
        "I09",
        json!({ "decision": decision, "foreignBody": result.source.is_some() }),
    );
}

#[test]
fn v16_i10() {
    let event = &case_fixture("I10")["event"];
    assert_eq!(text(event, "fact"), "known");
    let world = World::new(number(event, "cap"));
    let mut ledger = world.reopen();
    let work = Work::new(&ledger, "writer", route_access(event));
    assert_eq!(flag(event, "targetFree"), !world.active_claim(&work));
    let version = text(event, "source");
    work.source(&ledger, version, version, 10);
    work.one_off(&ledger);
    assert!(matches!(
        ledger.claim(
            &work.executor,
            &ClaimRequest {
                id: "verify-alias".into(),
                case_id: work.request.case_id.clone(),
                step: "execution".into(),
                target: work.request.native_target.clone(),
            },
            &["unverified-model-alias"],
            11,
        ),
        Err(Error::NoRoute)
    ));
    let attempt = work
        .approve(&mut ledger, version, BEFORE, number(event, "reserve"), 11)
        .and_then(|_| {
            ledger.prepare_execution(
                &work.executor,
                &work.request,
                &target(BEFORE.as_bytes()),
                &["unverified-model-alias", &work.route],
                12,
            )
        })
        .and_then(|intent| {
            assert_eq!(intent.route_id, work.route);
            work.start(&mut ledger, BEFORE, 13)
        });
    expect_case("I10", world.outcome(&work, start_outcome(attempt)));
}

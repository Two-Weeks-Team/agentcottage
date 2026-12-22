use agent_collaboration_baseline::*;

const TERM: Window = Window {
    from: 1,
    until: 100,
};
fn actor(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn observation(revision: i64, date: &str, observed_at: i64) -> SourceObservation {
    SourceObservation {
        document: "deadline".into(),
        revision,
        observed_at,
        effective: TERM,
        body: date.into(),
    }
}

fn scope(id: &str, purpose: &str) -> WikiScope {
    WikiScope {
        owner: "source".into(),
        document: "deadline".into(),
        case_id: id.into(),
        purpose: purpose.into(),
    }
}

fn grant(db: &Ledger, wiki: &WikiScope, id: &str, until: i64) {
    db.grant_wiki_access(
        &actor("source"),
        &WikiGrant {
            id: id.into(),
            principal: "viewer".into(),
            scope: wiki.clone(),
            operation: WikiOperation::Read,
            window: Window { until, ..TERM },
        },
    )
    .unwrap();
}

fn setup(db: &Ledger, wiki: &WikiScope, until: i64) {
    db.create_case(
        &actor("viewer"),
        &CaseSpec {
            scope: wiki.clone(),
            target: "schedule.md".into(),
            window: TERM,
            max_source_age: 50,
        },
    )
    .unwrap();
    grant(db, wiki, &wiki.case_id, until);
}

#[test]
fn scope_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("ledger");
    let mut db = Ledger::open(&path).unwrap();
    let cases = [
        ("shared", "team", "design", "plan", 80),
        ("other-room", "team", "ops", "plan", 80),
        ("other-project", "other", "design", "plan", 80),
        ("other-purpose", "team", "design", "billing", 80),
        ("private", "team", "design", "plan", 80),
        ("proposal", "team", "design", "plan", 80),
        ("expired", "team", "design", "plan", 15),
    ];
    let event = observation(1, "2026-12-22", 10);
    for (case, project, room, purpose, until) in cases {
        let location = ProjectScope {
            project_id: project.into(),
            room_id: room.into(),
            wiki: scope(case, purpose),
        };
        setup(&db, &location.wiki, until);
        db.bind_project_case(&actor("viewer"), &location, 9)
            .unwrap();
        let kind = match case {
            "private" => MemoryKind::Personal,
            "proposal" => MemoryKind::Proposal,
            _ => MemoryKind::Shared,
        };
        let result = db.share_project_source(&actor("source"), &location, kind, &event, 11);
        if kind == MemoryKind::Shared {
            result.unwrap()
        } else {
            assert!(matches!(result, Err(Error::WikiDenied)))
        }
    }
    drop(db);
    let db = Ledger::open_existing(&path).unwrap();
    let read = |user: &str, now| {
        db.project_memory(&actor(user), "team", "design", "plan", now)
            .unwrap()
    };
    let refs = read("viewer", 15);
    let visible: Vec<_> = refs.iter().map(|e| e.case_id.as_str()).collect();
    assert_eq!(visible, ["shared"]);
    assert_eq!(refs[0].expires_at, 61);
    assert_eq!(refs[0].digest, sha256(b"2026-12-22"));
    assert_eq!(refs[0].source_id, "deadline");
    assert_eq!(refs[0].revision, 1);
    assert!(read("viewer", 61).is_empty());
    assert!(read("other", 15).is_empty());
    assert!(read("viewer", 10).is_empty());
    assert_eq!(read("viewer", 14).len(), 2);
    assert_eq!(
        db.project_memory(&actor("viewer"), "team", "ops", "plan", 15)
            .unwrap()[0]
            .case_id,
        "other-room"
    );
    db.revoke_wiki_access_at(&actor("source"), "shared", 16)
        .unwrap();
    grant(&db, &scope("shared", "plan"), "replacement", 99);
    assert!(read("viewer", 17).is_empty());
}

#[test]
fn only_authenticated_parties_can_publish_to_the_bound_room() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Ledger::open(dir.path().join("ledger")).unwrap();
    let mut location = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: scope("case", "plan"),
    };
    setup(&db, &location.wiki, 50);
    assert!(db.bind_project_case(&actor("other"), &location, 2).is_err());
    db.bind_project_case(&actor("viewer"), &location, 2)
        .unwrap();
    let obs = observation(1, "private sample", 3);
    assert!(
        db.share_project_source(&actor("other"), &location, MemoryKind::Shared, &obs, 4)
            .is_err()
    );
    assert!(
        db.share_project_source(&actor("source"), &location, MemoryKind::Shared, &obs, 2)
            .is_err()
    );
    location.room_id = "other".into();
    assert!(
        db.bind_project_case(&actor("viewer"), &location, 4)
            .is_err()
    );
    assert!(
        db.share_project_source(&actor("source"), &location, MemoryKind::Shared, &obs, 4)
            .is_err()
    );
    assert!(
        db.project_memory(&actor("viewer"), "team", "design", "plan", 4)
            .unwrap()
            .is_empty()
    );
}

fn project(db: &mut Ledger) -> ProjectScope {
    let loc = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: scope("due-01", "plan"),
    };
    setup(db, &loc.wiki, 90);
    db.bind_project_case(&actor("viewer"), &loc, 9).unwrap();
    let first = observation(1, "2026-12-22", 10);
    db.record_source(&actor("source"), &first).unwrap();
    db.share_project_source(&actor("source"), &loc, MemoryKind::Shared, &first, 10)
        .unwrap();
    loc
}

fn ready(db: &Ledger, t: i64) -> ResolvedSource {
    match db.resolve_case(&actor("viewer"), "due-01", t).unwrap() {
        Decision::Ready(source) => source,
        Decision::Hold(why) => panic!("{why:?}"),
    }
}

#[test]
fn revision_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let mut db = Ledger::open(&path).unwrap();
    let loc = project(&mut db);
    execution_setup(&db);
    let old = prepare(&mut db, "r1", 11);
    let second = observation(2, "2026-12-27", 13);
    db.record_source(&actor("source"), &second).unwrap();
    assert_eq!(
        ready(&db, 13).version.revision,
        1,
        "observation alone must not promote r2"
    );
    let author = actor("source");
    let viewer = actor("viewer");
    assert!(
        db.share_project_source(&author, &loc, MemoryKind::Shared, &second, 13)
            .is_err()
    );
    assert!(
        db.correct_project_source(&viewer, &loc, 1, &second, 13)
            .is_err()
    );
    assert!(
        db.correct_project_source(&author, &loc, 3, &second, 13)
            .is_err()
    );
    assert_eq!(
        db.deadline_summary(&viewer, &loc, 13)
            .unwrap()
            .unwrap()
            .deadline,
        "2026-12-22"
    );
    db.correct_project_source(&author, &loc, 1, &second, 14)
        .unwrap();
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    assert_eq!(ready(&db, 15).version.revision, 2);
    assert_eq!(
        db.deadline_summary(&viewer, &loc, 15)
            .unwrap()
            .unwrap()
            .deadline,
        "2026-12-27"
    );
    assert_stale(&mut db, &old, 15);
    let revised = prepare(&mut db, "r2", 16);
    let other = observation(2, "2026-12-28", 18);
    db.record_source(&author, &other).unwrap();
    db.share_project_source(&author, &loc, MemoryKind::Shared, &other, 18)
        .unwrap();
    assert_eq!(
        db.resolve_case(&viewer, "due-01", 18).unwrap(),
        Decision::Hold(HoldReason::ConflictingSource)
    );
    assert_stale(&mut db, &revised, 18);
    assert!(
        db.project_memory(&viewer, "team", "design", "plan", 18)
            .unwrap()
            .is_empty()
    );
    db.revoke_wiki_access_at(&author, "due-01", 19).unwrap();
    assert!(db.deadline_summary(&viewer, &loc, 20).unwrap().is_none());
}

fn target() -> TargetSnapshot {
    TargetSnapshot {
        id: "schedule.md".into(),
        digest: sha256(b"before"),
    }
}
fn native() -> NativeTarget {
    NativeTarget {
        device: "mac-a".into(),
        provider: "fixture".into(),
        session: "isolated".into(),
        physical_id: "sample".into(),
    }
}

fn execution_setup(db: &Ledger) {
    let viewer = actor("viewer");
    db.grant_case_start(
        &viewer,
        &CaseStartGrant {
            id: "start".into(),
            case_id: "due-01".into(),
            principal: "editor".into(),
            window: TERM,
        },
    )
    .unwrap();
    db.create_execution_budget(
        &viewer,
        &ExecutionBudget {
            id: "period".into(),
            accountant: "accounts".into(),
            limit: 1,
        },
    )
    .unwrap();
    db.register_route(
        &actor("editor"),
        &FixtureRoute {
            id: "fixture".into(),
            profile: "sample".into(),
            target: native(),
            access: RouteAccess::Execute,
            window: TERM,
        },
    )
    .unwrap();
}

fn prepare(db: &mut Ledger, id: &str, now: i64) -> ExecutionRequest {
    let approval = CaseApproval {
        id: id.into(),
        case_id: "due-01".into(),
        grant_id: "start".into(),
        source: ready(db, now).version,
        target: target(),
    };
    let plan = ExecutionPlan {
        native_target: native(),
        budget_id: "period".into(),
        max_units: 1,
        observer: "reader".into(),
        effect_digest: sha256(b"proposed"),
    };
    let request = ExecutionRequest {
        id: id.into(),
        case_id: "due-01".into(),
        approval_id: id.into(),
        native_target: native(),
    };
    db.approve_execution(&actor("viewer"), &approval, &plan, now)
        .unwrap();
    db.prepare_execution(&actor("editor"), &request, &target(), &["fixture"], now + 1)
        .unwrap();
    request
}

fn assert_stale(db: &mut Ledger, old: &ExecutionRequest, now: i64) {
    let editor = actor("editor");
    assert!(
        db.check_case_start(&editor, "due-01", &old.approval_id, &target(), now)
            .is_err()
    );
    assert!(
        db.prepare_execution(&editor, old, &target(), &["fixture"], now)
            .is_err()
    );
    assert!(db.pending_executions(&editor).unwrap().is_empty());
    assert!(
        db.consume_execution_start(&editor, old, &target(), now)
            .is_err()
    );
}

#[test]
fn correction_expiry_and_removal_never_restore_an_earlier_review() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let mut db = Ledger::open(&path).unwrap();
    let loc = project(&mut db);
    execution_setup(&db);
    let old = prepare(&mut db, "old", 11);
    let viewer = actor("viewer");
    let author = actor("source");
    let mut second = observation(2, "2026-12-27", 13);
    second.effective.until = 15;
    db.record_source(&author, &second).unwrap();
    db.correct_project_source(&author, &loc, 1, &second, 13)
        .unwrap();
    assert_eq!(ready(&db, 14).version.revision, 2);
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    assert!(matches!(
        db.resolve_case(&viewer, "due-01", 15),
        Ok(Decision::Hold(_))
    ));
    assert_stale(&mut db, &old, 15);
    let renewed = observation(2, "2026-12-27", 16);
    db.record_source(&author, &renewed).unwrap();
    db.share_project_source(&author, &loc, MemoryKind::Shared, &renewed, 16)
        .unwrap();
    let new = prepare(&mut db, "new", 16);
    assert!(db.forget_project_memory(&actor("other"), &loc, 18).is_err());
    db.forget_project_memory(&viewer, &loc, 18).unwrap();
    assert_stale(&mut db, &new, 19);
    assert!(db.deadline_summary(&viewer, &loc, 19).unwrap().is_none());
    assert!(
        db.share_project_source(&author, &loc, MemoryKind::Shared, &renewed, 20)
            .is_err()
    );
}

#[test]
fn revoke_reopen_regrant_requires_a_new_share_and_review() {
    for correction_first in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap().join("db");
        let mut db = Ledger::open(&path).unwrap();
        let loc = project(&mut db);
        execution_setup(&db);
        let old = prepare(&mut db, "old", 11);
        let viewer = actor("viewer");
        let author = actor("source");
        let second = observation(2, "2026-12-27", 13);
        db.record_source(&author, &second).unwrap();
        if correction_first {
            db.correct_project_source(&author, &loc, 1, &second, 13)
                .unwrap();
        }
        db.revoke_wiki_access_at(&author, "due-01", 14).unwrap();
        if !correction_first {
            assert!(
                db.correct_project_source(&author, &loc, 1, &second, 15)
                    .is_err()
            );
        }
        drop(db);
        let mut db = Ledger::open_existing(&path).unwrap();
        grant(&db, &loc.wiki, "new-read", 90);
        assert!(db.deadline_summary(&viewer, &loc, 16).unwrap().is_none());
        assert_stale(&mut db, &old, 16);
        if correction_first {
            db.share_project_source(&author, &loc, MemoryKind::Shared, &second, 17)
                .unwrap();
        } else {
            db.correct_project_source(&author, &loc, 1, &second, 17)
                .unwrap();
        }
        assert_stale(&mut db, &old, 17);
        let only = prepare(&mut db, "new", 18);
        let pending = db.pending_executions(&actor("editor")).unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].request, only);
    }
}

#[test]
fn correction_preserves_started_claim_and_first_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let mut db = Ledger::open(&path).unwrap();
    let loc = project(&mut db);
    execution_setup(&db);
    let old = prepare(&mut db, "started", 11);
    let editor = actor("editor");
    let StartAttempt::Started(first) = db
        .consume_execution_start(&editor, &old, &target(), 13)
        .unwrap()
    else {
        panic!()
    };
    let next = observation(2, "2026-12-27", 14);
    db.record_source(&actor("source"), &next).unwrap();
    db.correct_project_source(&actor("source"), &loc, 1, &next, 14)
        .unwrap();
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    assert_eq!(
        db.consume_execution_start(&editor, &old, &target(), 15)
            .unwrap(),
        StartAttempt::Replay(first)
    );
    assert!(
        db.prepare_execution(&editor, &old, &target(), &["fixture"], 15)
            .is_err()
    );
    let sql = rusqlite::Connection::open(path).unwrap();
    let open: i64 = sql
        .query_row(
            "SELECT COUNT(*) FROM claims WHERE execution_closed=0",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(open, 1);
}

#[test]
fn failed_release_rolls_back_correction_and_fences_old_connection() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let mut db = Ledger::open(&path).unwrap();
    let sql = rusqlite::Connection::open(&path).unwrap();
    sql.create_scalar_function(
        "agentcottage_v11",
        0,
        rusqlite::functions::FunctionFlags::SQLITE_UTF8,
        |_| Ok(1),
    )
    .unwrap();
    sql.execute("UPDATE wiki_grants SET revoked=1", []).unwrap();
    let loc = project(&mut db);
    assert!(
        sql.execute("UPDATE wiki_grants SET revoked=1", [])
            .unwrap_err()
            .to_string()
            .contains("agentcottage_v12")
    );
    execution_setup(&db);
    let old = prepare(&mut db, "old", 11);
    let second = observation(2, "2026-12-27", 13);
    db.record_source(&actor("source"), &second).unwrap();
    sql.execute_batch("CREATE TRIGGER skip_release BEFORE UPDATE OF execution_closed ON claims BEGIN SELECT RAISE(IGNORE); END;").unwrap();
    assert!(matches!(
        db.correct_project_source(&actor("source"), &loc, 1, &second, 13),
        Err(Error::InvalidTransition)
    ));
    assert_eq!(ready(&db, 14).version.revision, 1);
    assert_eq!(db.pending_executions(&actor("editor")).unwrap().len(), 1);
    db.check_case_start(&actor("editor"), "due-01", "old", &target(), 14)
        .unwrap();
    sql.execute_batch("DROP TRIGGER skip_release").unwrap();
    db.correct_project_source(&actor("source"), &loc, 1, &second, 15)
        .unwrap();
    assert_stale(&mut db, &old, 16);
}

#[test]
fn renewed_evidence_does_not_reopen_an_expired_approval() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Ledger::open(dir.path().join("db")).unwrap();
    let loc = project(&mut db);
    execution_setup(&db);
    let old = prepare(&mut db, "old", 11);
    let refreshed = observation(1, "2026-12-22", 62);
    db.record_source(&actor("source"), &refreshed).unwrap();
    db.share_project_source(&actor("source"), &loc, MemoryKind::Shared, &refreshed, 62)
        .unwrap();
    assert_stale(&mut db, &old, 63);
    prepare(&mut db, "new", 64);
}

#[test]
fn a_reference_without_a_matching_observation_ends_the_review() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let mut db = Ledger::open(&path).unwrap();
    let loc = project(&mut db);
    execution_setup(&db);
    let old = prepare(&mut db, "old", 11);
    let source = actor("source");
    let viewer = actor("viewer");
    let new = observation(1, "2026-12-22", 13);
    db.share_project_source(&source, &loc, MemoryKind::Shared, &new, 13)
        .unwrap();
    assert_eq!(
        db.project_memory(&viewer, "team", "design", "plan", 14)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        db.resolve_case(&viewer, "due-01", 14).unwrap(),
        Decision::Hold(HoldReason::MissingSource)
    );
    assert_stale(&mut db, &old, 14);
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    db.record_source(&source, &new).unwrap();
    assert_stale(&mut db, &old, 15);
    prepare(&mut db, "fresh", 16);
}

#[test]
fn deadline_summary_checks_calendar_boundaries() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Ledger::open(dir.path().join("db")).unwrap();
    let loc = project(&mut db);
    let viewer = actor("viewer");
    let author = actor("source");
    let samples = [
        ("2026-02-30", false),
        ("2026-02-29", false),
        ("2026-13-01", false),
        ("2026-04-31", false),
        ("2100-02-29", false),
        ("2026-00-10", false),
        ("2026-03-00", false),
        ("0000-01-01", false),
        ("2026-1-10", false),
        ("2026-01-31 note", false),
        ("2026-02-28", true),
        ("2026-04-30", true),
        ("2026-01-31", true),
        ("2026-12-31", true),
        ("2000-02-29", true),
        ("2028-02-29", true),
    ];
    for (i, (date, valid)) in samples.into_iter().enumerate() {
        let t = 11 + i as i64;
        let obs = observation(2 + i as i64, date, t);
        db.record_source(&author, &obs).unwrap();
        db.correct_project_source(&author, &loc, obs.revision - 1, &obs, t)
            .unwrap();
        let summary = db.deadline_summary(&viewer, &loc, t).unwrap();
        assert_eq!(
            summary.as_ref().map(|s| s.deadline.as_str()),
            valid.then_some(date),
            "{date}"
        );
    }
    db.revoke_wiki_access_at(&author, "due-01", 30).unwrap();
    assert_eq!(db.deadline_summary(&viewer, &loc, 31).unwrap(), None);
}

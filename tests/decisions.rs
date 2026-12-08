use agent_collaboration_baseline::*;
use tempfile::{TempDir, tempdir};

const CASE: &str = "schedule";
const TARGET: &str = "worktree-a/README.md";
const GRANT: &str = "start-grant";
const APPROVAL: &str = "approval";
const WINDOW: Window = Window {
    from: 10,
    until: 100,
};

fn fresh_ledger() -> (TempDir, Ledger) {
    let directory = tempdir().unwrap();
    let ledger = Ledger::open(directory.path().join("ledger.sqlite3")).unwrap();
    (directory, ledger)
}

fn principal(name: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(name)
}

fn case(id: &str) -> CaseSpec {
    CaseSpec {
        scope: WikiScope {
            owner: "scheduler".into(),
            document: "delivery-date".into(),
            case_id: id.into(),
            purpose: "update-readme".into(),
        },
        target: TARGET.into(),
        window: WINDOW,
        max_source_age: 20,
    }
}

fn grant_read(ledger: &Ledger, scope: WikiScope, operation: WikiOperation, window: Window) {
    ledger
        .grant_wiki_access(
            &principal("scheduler"),
            &WikiGrant {
                id: format!("read-{}", scope.case_id),
                principal: "owner".into(),
                scope,
                operation,
                window,
            },
        )
        .unwrap();
}

fn open_case(ledger: &Ledger) {
    ledger
        .create_case(&principal("owner"), &case(CASE))
        .unwrap();
    grant_read(ledger, case(CASE).scope, WikiOperation::Read, WINDOW);
}

fn record(
    ledger: &Ledger,
    owner: &str,
    revision: i64,
    observed_at: i64,
    effective: Window,
    body: &str,
) {
    ledger
        .record_source(
            &principal(owner),
            &SourceObservation {
                document: "delivery-date".into(),
                revision,
                observed_at,
                effective,
                body: body.into(),
            },
        )
        .unwrap();
}

fn read_decision(ledger: &Ledger, now: i64) -> Decision {
    ledger.resolve_case(&principal("owner"), CASE, now).unwrap()
}

fn source_version(revision: i64, body: &str) -> SourceVersion {
    SourceVersion {
        revision,
        digest: sha256(body.as_bytes()),
    }
}

fn target(id: &str, bytes: &[u8]) -> TargetSnapshot {
    TargetSnapshot {
        id: id.into(),
        digest: sha256(bytes),
    }
}

fn start_grant(id: &str, case_id: &str) -> CaseStartGrant {
    CaseStartGrant {
        id: id.into(),
        case_id: case_id.into(),
        principal: "executor".into(),
        window: Window {
            from: 10,
            until: 50,
        },
    }
}

fn approval() -> CaseApproval {
    CaseApproval {
        id: APPROVAL.into(),
        case_id: CASE.into(),
        grant_id: GRANT.into(),
        source: source_version(2, "Tuesday"),
        target: target(TARGET, b"original"),
    }
}

fn approve(ledger: &mut Ledger) {
    open_case(ledger);
    record(ledger, "scheduler", 2, 19, WINDOW, "Tuesday");
    ledger
        .grant_case_start(&principal("owner"), &start_grant(GRANT, CASE))
        .unwrap();
    ledger
        .approve_case_action(&principal("owner"), &approval(), 20)
        .unwrap();
}

fn check_start(ledger: &Ledger, now: i64) -> Result<(), Error> {
    ledger.check_case_start(
        &principal("executor"),
        CASE,
        APPROVAL,
        &target(TARGET, b"original"),
        now,
    )
}

#[test]
fn decision_requires_an_active_case_and_its_owner() {
    let (_directory, ledger) = fresh_ledger();
    open_case(&ledger);
    assert!(matches!(
        ledger.create_case(&principal("intruder"), &case(CASE)),
        Err(Error::CaseExists)
    ));
    for (principal_name, id, now) in [
        ("intruder", CASE, 20),
        ("owner", "unknown", 20),
        ("owner", CASE, 9),
        ("owner", CASE, 100),
    ] {
        assert!(matches!(
            ledger.resolve_case(&principal(principal_name), id, now),
            Err(Error::CaseDenied)
        ));
    }
    assert_eq!(
        read_decision(&ledger, 10),
        Decision::Hold(HoldReason::MissingSource)
    );
}

#[test]
fn decision_requires_a_current_read_grant_for_the_exact_scope() {
    let (_directory, ledger) = fresh_ledger();
    ledger
        .create_case(&principal("owner"), &case(CASE))
        .unwrap();
    record(&ledger, "scheduler", 2, 19, WINDOW, "Tuesday");
    let mut wrong = case(CASE).scope;
    wrong.case_id = "other-case".into();
    grant_read(&ledger, wrong, WikiOperation::Read, WINDOW);
    ledger
        .grant_wiki_access(
            &principal("scheduler"),
            &WikiGrant {
                id: "wrong-purpose".into(),
                principal: "owner".into(),
                scope: WikiScope {
                    purpose: "browse".into(),
                    ..case(CASE).scope
                },
                operation: WikiOperation::Read,
                window: WINDOW,
            },
        )
        .unwrap();
    ledger
        .grant_wiki_access(
            &principal("scheduler"),
            &WikiGrant {
                id: "cache-only".into(),
                principal: "owner".into(),
                scope: case(CASE).scope,
                operation: WikiOperation::Cache,
                window: WINDOW,
            },
        )
        .unwrap();
    let resolve = |now| ledger.resolve_case(&principal("owner"), CASE, now);
    assert!(matches!(resolve(20), Err(Error::WikiDenied)));
    grant_read(
        &ledger,
        case(CASE).scope,
        WikiOperation::Read,
        Window {
            from: 20,
            until: 22,
        },
    );
    assert!(matches!(resolve(19), Err(Error::WikiDenied)));
    assert!(matches!(resolve(20), Ok(Decision::Ready(_))));
    assert!(matches!(resolve(22), Err(Error::WikiDenied)));
    ledger
        .revoke_wiki_access(&principal("scheduler"), "read-schedule")
        .unwrap();
    assert!(matches!(resolve(21), Err(Error::WikiDenied)));
}

#[test]
fn selects_the_highest_effective_governing_revision() {
    let (_directory, ledger) = fresh_ledger();
    open_case(&ledger);
    record(&ledger, "scheduler", 2, 15, WINDOW, "Tuesday");
    record(&ledger, "scheduler", 1, 19, WINDOW, "Monday");
    record(
        &ledger,
        "scheduler",
        3,
        19,
        Window {
            from: 21,
            until: 22,
        },
        "Wednesday",
    );
    record(&ledger, "scheduler", 4, 23, WINDOW, "Thursday");
    record(&ledger, "unrelated-peer", 9, 20, WINDOW, "Friday");
    assert_eq!(
        read_decision(&ledger, 20),
        Decision::Ready(ResolvedSource {
            version: source_version(2, "Tuesday"),
            body: "Tuesday".into()
        })
    );
    assert!(
        matches!(read_decision(&ledger, 21), Decision::Ready(source) if source.version.revision == 3)
    );
    assert!(
        matches!(read_decision(&ledger, 22), Decision::Ready(source) if source.version.revision == 2)
    );
}

#[test]
fn stale_governing_revision_holds_even_with_fresher_older_evidence() {
    let (_directory, ledger) = fresh_ledger();
    open_case(&ledger);
    record(&ledger, "scheduler", 2, 10, WINDOW, "Tuesday");
    record(&ledger, "scheduler", 1, 30, WINDOW, "Monday");
    assert!(
        matches!(read_decision(&ledger, 30), Decision::Ready(source) if source.version.revision == 2)
    );
    assert_eq!(
        read_decision(&ledger, 31),
        Decision::Hold(HoldReason::StaleSource)
    );
}

#[test]
fn agreeing_replies_count_as_one_source_but_conflicting_top_replies_hold() {
    let (_directory, ledger) = fresh_ledger();
    open_case(&ledger);
    record(&ledger, "scheduler", 1, 19, WINDOW, "Monday");
    record(&ledger, "scheduler", 2, 18, WINDOW, "Tuesday");
    record(&ledger, "scheduler", 2, 18, WINDOW, "Tuesday");
    record(&ledger, "scheduler", 2, 19, WINDOW, "Tuesday");
    assert!(
        matches!(read_decision(&ledger, 20), Decision::Ready(source) if source.version.revision == 2)
    );
    record(&ledger, "scheduler", 2, 19, WINDOW, "Wednesday");
    assert_eq!(
        read_decision(&ledger, 20),
        Decision::Hold(HoldReason::ConflictingSource)
    );
    record(&ledger, "scheduler", 3, 20, WINDOW, "Thursday");
    assert!(
        matches!(read_decision(&ledger, 20), Decision::Ready(source) if source.version.revision == 3)
    );
}

#[test]
fn approval_requires_an_exact_source_and_a_current_grant_for_this_case() {
    let (_directory, mut ledger) = fresh_ledger();
    open_case(&ledger);
    record(&ledger, "scheduler", 2, 19, WINDOW, "Tuesday");
    let owner = principal("owner");
    ledger.create_case(&owner, &case("other-case")).unwrap();
    assert!(matches!(
        ledger.grant_case_start(&principal("intruder"), &start_grant(GRANT, CASE)),
        Err(Error::CaseDenied)
    ));
    assert!(matches!(
        ledger.approve_case_action(&owner, &approval(), 20),
        Err(Error::CaseGrantDenied)
    ));
    ledger
        .grant_case_start(&owner, &start_grant("other-grant", "other-case"))
        .unwrap();
    let mut request = approval();
    request.grant_id = "other-grant".into();
    assert!(matches!(
        ledger.approve_case_action(&owner, &request, 20),
        Err(Error::CaseGrantDenied)
    ));
    ledger
        .grant_case_start(&owner, &start_grant(GRANT, CASE))
        .unwrap();
    assert!(matches!(
        ledger.approve_case_action(&owner, &approval(), 50),
        Err(Error::CaseGrantDenied)
    ));
    request = approval();
    request.source = source_version(2, "Thursday");
    assert!(matches!(
        ledger.approve_case_action(&owner, &request, 20),
        Err(Error::SourceChanged)
    ));
    request = approval();
    request.target.id = "worktree-b/README.md".into();
    assert!(matches!(
        ledger.approve_case_action(&owner, &request, 20),
        Err(Error::TargetChanged)
    ));
    ledger.approve_case_action(&owner, &approval(), 20).unwrap();
    assert!(check_start(&ledger, 20).is_ok());
}

#[test]
fn source_revision_changed_after_approval_denies_start() {
    let (_directory, mut ledger) = fresh_ledger();
    approve(&mut ledger);
    assert!(check_start(&ledger, 20).is_ok());
    record(&ledger, "scheduler", 3, 21, WINDOW, "Tuesday");
    assert!(matches!(
        check_start(&ledger, 21),
        Err(Error::SourceChanged)
    ));
    assert!(matches!(
        ledger.approve_case_action(
            &principal("owner"),
            &CaseApproval {
                source: source_version(3, "Tuesday"),
                ..approval()
            },
            21
        ),
        Err(Error::CaseApprovalExists)
    ));
}

#[test]
fn governing_source_conflict_after_approval_denies_start() {
    let (_directory, mut ledger) = fresh_ledger();
    approve(&mut ledger);
    record(&ledger, "scheduler", 2, 21, WINDOW, "Thursday");
    assert!(matches!(
        check_start(&ledger, 21),
        Err(Error::DecisionHeld(HoldReason::ConflictingSource))
    ));
}

#[test]
fn different_payload_at_the_same_revision_does_not_reuse_approval() {
    let (_directory, mut ledger) = fresh_ledger();
    open_case(&ledger);
    record(
        &ledger,
        "scheduler",
        2,
        19,
        Window {
            from: 10,
            until: 21,
        },
        "Tuesday",
    );
    ledger
        .grant_case_start(&principal("owner"), &start_grant(GRANT, CASE))
        .unwrap();
    ledger
        .approve_case_action(&principal("owner"), &approval(), 20)
        .unwrap();
    record(
        &ledger,
        "scheduler",
        2,
        21,
        Window {
            from: 21,
            until: 100,
        },
        "Thursday",
    );
    assert!(matches!(
        check_start(&ledger, 21),
        Err(Error::SourceChanged)
    ));
}

#[test]
fn target_digest_or_identity_changed_after_approval_denies_start() {
    let (_directory, mut ledger) = fresh_ledger();
    approve(&mut ledger);
    let executor = principal("executor");
    for changed in [
        target(TARGET, b"edited"),
        target("worktree-b/README.md", b"original"),
    ] {
        assert!(matches!(
            ledger.check_case_start(&executor, CASE, APPROVAL, &changed, 21),
            Err(Error::TargetChanged)
        ));
    }
    assert!(check_start(&ledger, 21).is_ok());
}

#[test]
fn an_approval_cannot_start_a_different_case_on_the_same_target() {
    let (_directory, mut ledger) = fresh_ledger();
    approve(&mut ledger);
    ledger
        .create_case(&principal("owner"), &case("other-case"))
        .unwrap();
    assert!(matches!(
        ledger.check_case_start(
            &principal("executor"),
            "other-case",
            APPROVAL,
            &target(TARGET, b"original"),
            21,
        ),
        Err(Error::CaseApprovalUnavailable)
    ));
}

#[test]
fn restart_keeps_approval_bound_to_the_original_active_grant() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("ledger.sqlite3");
    {
        let mut ledger = Ledger::open(&path).unwrap();
        approve(&mut ledger);
    }
    let ledger = Ledger::open(&path).unwrap();
    assert!(check_start(&ledger, 20).is_ok());
    assert!(matches!(
        check_start(&ledger, 19),
        Err(Error::CaseApprovalUnavailable)
    ));
    assert!(matches!(
        check_start(&ledger, 50),
        Err(Error::CaseGrantDenied)
    ));
    assert!(matches!(
        ledger.check_case_start(
            &principal("intruder"),
            CASE,
            APPROVAL,
            &target(TARGET, b"original"),
            21
        ),
        Err(Error::CaseGrantDenied)
    ));
    assert!(matches!(
        ledger.revoke_case_start(&principal("intruder"), GRANT),
        Err(Error::CaseGrantDenied)
    ));
    ledger
        .revoke_case_start(&principal("owner"), GRANT)
        .unwrap();
    ledger
        .grant_case_start(&principal("owner"), &start_grant("replacement-grant", CASE))
        .unwrap();
    assert!(matches!(
        check_start(&ledger, 21),
        Err(Error::CaseGrantDenied)
    ));
}

#[test]
fn start_rechecks_governing_source_read_authority() {
    let (_directory, mut ledger) = fresh_ledger();
    approve(&mut ledger);
    ledger
        .revoke_wiki_access(&principal("scheduler"), "read-schedule")
        .unwrap();
    assert!(matches!(check_start(&ledger, 21), Err(Error::WikiDenied)));
}

#[test]
fn schema_two_upgrades_without_losing_existing_wiki_data() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("ledger.sqlite3");
    {
        let database = rusqlite::Connection::open(&path).unwrap();
        database
            .execute_batch(include_str!("../src/schema.sql"))
            .unwrap();
        database.pragma_update(None, "user_version", 2).unwrap();
        database
            .execute_batch(
                "INSERT INTO wiki_pages VALUES ('scheduler', 'delivery-date', 1, 11, 'Monday');
             INSERT INTO wiki_grants VALUES
                 ('legacy', 'owner', 'scheduler', 'delivery-date', 'schedule',
                  'update-readme', 'read', 10, 100, 0);",
            )
            .unwrap();
    }
    let ledger = Ledger::open(&path).unwrap();
    let spec = case(CASE);
    assert_eq!(
        ledger
            .read_wiki(&principal("owner"), &spec.scope, WikiOperation::Read, 20)
            .unwrap()
            .body,
        "Monday"
    );
    ledger.create_case(&principal("owner"), &spec).unwrap();
    record(&ledger, "scheduler", 2, 19, WINDOW, "Tuesday");
    assert!(
        matches!(read_decision(&ledger, 20), Decision::Ready(source) if source.version.revision == 2)
    );
    drop(ledger);
    assert!(matches!(
        read_decision(&Ledger::open(&path).unwrap(), 20),
        Decision::Ready(_)
    ));
}

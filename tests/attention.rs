use agent_collaboration_baseline::*;
use tempfile::{TempDir, tempdir};

const ACTIVE: Window = Window {
    from: 1,
    until: 100,
};
const CASE: &str = "schedule";
const QUESTION: &str = "delivery-date";
const DOCUMENT: &str = "release";

fn actor(name: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(name)
}

fn scope(owner: &str) -> WikiScope {
    WikiScope {
        owner: owner.into(),
        document: DOCUMENT.into(),
        case_id: CASE.into(),
        purpose: "update-readme".into(),
    }
}

fn grant(ledger: &Ledger, source: &str, id: &str, operation: WikiOperation) {
    ledger
        .grant_wiki_access(
            &actor(source),
            &WikiGrant {
                id: id.into(),
                principal: "coordinator".into(),
                scope: scope(source),
                operation,
                window: ACTIVE,
            },
        )
        .unwrap();
}

fn observation(revision: i64, now: i64, body: &str) -> SourceObservation {
    SourceObservation {
        document: DOCUMENT.into(),
        revision,
        observed_at: now,
        effective: ACTIVE,
        body: body.into(),
    }
}

fn route(id: &str, endpoint: &str, source: &str) -> AttentionRoute {
    AttentionRoute {
        id: id.into(),
        endpoint: endpoint.into(),
        source_owner: source.into(),
        document: DOCUMENT.into(),
    }
}

fn question(id: &str, routes: Vec<AttentionRoute>) -> AttentionQuestion {
    AttentionQuestion {
        id: id.into(),
        case_id: CASE.into(),
        fact: "Which release date should the README use?".into(),
        routes,
        witnesses: ["witness-a", "witness-b", "witness-c"]
            .map(String::from)
            .to_vec(),
    }
}

fn setup() -> (TempDir, Ledger) {
    let directory = tempdir().unwrap();
    let ledger = Ledger::open(directory.path().join("state.sqlite3")).unwrap();
    ledger
        .create_case(
            &actor("coordinator"),
            &CaseSpec {
                scope: scope("scheduler"),
                target: "worktree-a/README.md".into(),
                window: ACTIVE,
                max_source_age: 20,
            },
        )
        .unwrap();
    grant(&ledger, "scheduler", "scheduler-read", WikiOperation::Read);
    grant(
        &ledger,
        "scheduler",
        "scheduler-cache",
        WikiOperation::Cache,
    );
    ledger
        .record_source(&actor("scheduler"), &observation(2, 9, "Monday"))
        .unwrap();
    (directory, ledger)
}

fn open_question(ledger: &mut Ledger) {
    ledger
        .create_attention_question(
            &actor("coordinator"),
            &question(
                QUESTION,
                vec![
                    route("route-a", "peer-a", "scheduler"),
                    route("route-b", "peer-b", "scheduler"),
                ],
            ),
            10,
        )
        .unwrap();
}

fn vote(ledger: &Ledger, selected: &[&str], until: i64) -> CoverageVote {
    CoverageVote {
        basis: ledger
            .attention_coverage_basis(&actor("coordinator"), QUESTION, 10)
            .unwrap()
            .unwrap(),
        selected: selected.iter().map(|id| (*id).into()).collect(),
        window: Window { from: 10, until },
    }
}

fn attest(ledger: &mut Ledger, witness: &str, evidence: &CoverageVote) {
    ledger
        .attest_attention_coverage(&actor(witness), QUESTION, evidence, 10)
        .unwrap();
}

fn plan(ledger: &mut Ledger, now: i64) -> AttentionDispatch {
    ledger
        .advance_attention(&actor("coordinator"), QUESTION, now)
        .unwrap()
}

fn respond(ledger: &mut Ledger, contact: &AttentionContact, revision: i64, now: i64, body: &str) {
    ledger
        .record_attention_reply(
            &actor("scheduler"),
            contact.id,
            &observation(revision, now, body),
            now,
        )
        .unwrap();
}

fn result(ledger: &Ledger, now: i64) -> AttentionResult {
    ledger
        .attention_result(&actor("coordinator"), QUESTION, now)
        .unwrap()
}

#[test]
fn missing_proof_asks_every_authorized_endpoint_once_and_records_retry_and_suppression() {
    let (directory, mut ledger) = setup();
    ledger
        .create_attention_question(
            &actor("coordinator"),
            &question(
                QUESTION,
                vec![
                    route("route-a", "peer-a", "scheduler"),
                    route("route-a-alias", "peer-a", "scheduler"),
                    route("route-b", "peer-b", "scheduler"),
                    route("private", "private", "other"),
                ],
            ),
            10,
        )
        .unwrap();
    let first = plan(&mut ledger, 10);
    assert_eq!(first.mode, AttentionMode::Fallback);
    assert_eq!(
        first
            .contacts
            .iter()
            .map(|contact| contact.route.id.as_str())
            .collect::<Vec<_>>(),
        ["route-a", "route-b"]
    );
    assert!(
        first
            .contacts
            .iter()
            .all(|contact| contact.kind == ContactKind::Fallback)
    );
    assert!(plan(&mut ledger, 11).contacts.is_empty());

    let missed = first.contacts[0].id;
    ledger
        .record_attention_no_answer(&actor("coordinator"), missed, 11)
        .unwrap();
    let retry = ledger
        .retry_attention_contact(&actor("coordinator"), missed, 12)
        .unwrap()
        .unwrap();
    assert_eq!(retry.kind, ContactKind::Retry);
    assert_eq!(retry.retry_of, Some(missed));
    assert!(
        ledger
            .retry_attention_contact(&actor("coordinator"), missed, 12)
            .unwrap()
            .is_none()
    );
    respond(&mut ledger, &retry, 2, 13, "Monday");
    respond(&mut ledger, &first.contacts[1], 2, 13, "Monday");
    drop(ledger);

    let ledger = Ledger::open(directory.path().join("state.sqlite3")).unwrap();
    let counts = ledger
        .attention_contact_counts(&actor("coordinator"), QUESTION, 13)
        .unwrap();
    assert_eq!((counts.issuance, counts.fallback, counts.retry), (0, 2, 1));
    assert!(counts.suppressed >= 2);
    let log = ledger
        .attention_contact_log(&actor("coordinator"), QUESTION, 13)
        .unwrap();
    assert_eq!(log.len(), 3);
    assert_eq!(log[0].finished_at, Some(11));
    assert_eq!(log[2].contact.retry_of, Some(log[0].contact.id));
    assert_eq!(result(&ledger, 13).status, AttentionStatus::Complete);
}

#[test]
fn false_closure_falls_back_and_preserves_the_newer_governing_source() {
    let (_directory, mut ledger) = setup();
    let target = TargetSnapshot {
        id: "worktree-a/README.md".into(),
        digest: sha256(b"original"),
    };
    ledger
        .grant_case_start(
            &actor("coordinator"),
            &CaseStartGrant {
                id: "executor-grant".into(),
                case_id: CASE.into(),
                principal: "executor".into(),
                window: ACTIVE,
            },
        )
        .unwrap();
    ledger
        .approve_case_action(
            &actor("coordinator"),
            &CaseApproval {
                id: "approved-monday".into(),
                case_id: CASE.into(),
                grant_id: "executor-grant".into(),
                source: SourceVersion {
                    revision: 2,
                    digest: sha256(b"Monday"),
                },
                target: target.clone(),
            },
            9,
        )
        .unwrap();
    open_question(&mut ledger);
    let evidence = vote(&ledger, &["route-a"], 30);
    attest(&mut ledger, "witness-a", &evidence);
    attest(&mut ledger, "witness-b", &evidence);
    let selective = plan(&mut ledger, 10);
    assert_eq!(selective.mode, AttentionMode::Selective);
    assert_eq!(selective.contacts.len(), 1);
    assert_eq!(selective.contacts[0].kind, ContactKind::Issuance);
    respond(&mut ledger, &selective.contacts[0], 1, 11, "Friday");
    assert_eq!(result(&ledger, 11).status, AttentionStatus::Pending);
    assert!(matches!(
        ledger.check_case_start(&actor("executor"), CASE, "approved-monday", &target, 11),
        Err(Error::DecisionHeld(HoldReason::AttentionPending))
    ));
    assert_eq!(
        ledger
            .resolve_case(&actor("coordinator"), CASE, 11)
            .unwrap(),
        Decision::Hold(HoldReason::AttentionPending)
    );

    let fallback = plan(&mut ledger, 11);
    assert_eq!(fallback.mode, AttentionMode::Fallback);
    assert_eq!(fallback.contacts.len(), 1);
    assert_eq!(fallback.contacts[0].route.id, "route-b");
    respond(&mut ledger, &fallback.contacts[0], 3, 12, "Tuesday");

    let completed = result(&ledger, 12);
    assert!(matches!(
        ledger.check_case_start(&actor("executor"), CASE, "approved-monday", &target, 12),
        Err(Error::SourceChanged)
    ));
    assert_eq!(completed.status, AttentionStatus::Complete);
    let source = completed.source.unwrap();
    assert_eq!(
        (source.version.revision, source.body.as_str()),
        (3, "Tuesday")
    );
    assert!(
        matches!(ledger.resolve_case(&actor("coordinator"), CASE, 12).unwrap(), Decision::Ready(source) if source.version.revision == 3)
    );
    let counts = ledger
        .attention_contact_counts(&actor("coordinator"), QUESTION, 12)
        .unwrap();
    assert_eq!((counts.issuance, counts.fallback, counts.retry), (1, 1, 0));
}

#[test]
fn revoked_read_or_cache_grant_hides_the_body_without_writing_another_wiki() {
    for revoked in ["scheduler-read", "scheduler-cache"] {
        let (_directory, mut ledger) = setup();
        open_question(&mut ledger);
        ledger
            .publish_wiki_page(&actor("coordinator"), DOCUMENT, 1, 7, "My notes")
            .unwrap();
        grant(&ledger, "coordinator", "own-notes", WikiOperation::Read);
        let issues = plan(&mut ledger, 10);
        for contact in &issues.contacts {
            respond(&mut ledger, contact, 3, 11, "Private date");
        }
        assert_eq!(result(&ledger, 12).source.unwrap().body, "Private date");
        ledger
            .revoke_wiki_access(&actor("scheduler"), revoked)
            .unwrap();

        let redacted = result(&ledger, 12);
        assert_eq!(redacted.status, AttentionStatus::Held);
        assert!(redacted.source.is_none());
        assert!(matches!(
            ledger.attention_result(&actor("other"), QUESTION, 12),
            Err(Error::CaseDenied)
        ));
        assert!(plan(&mut ledger, 12).contacts.is_empty());
        let existing = ledger
            .read_wiki(
                &actor("coordinator"),
                &scope("coordinator"),
                WikiOperation::Read,
                12,
            )
            .unwrap();
        assert_eq!((existing.version, existing.body.as_str()), (1, "My notes"));
    }
}

#[test]
fn duplicate_witnesses_expired_votes_and_disagreement_do_not_authorize_a_skip() {
    for fault in ["duplicate", "stale", "conflict"] {
        let (_directory, mut ledger) = setup();
        open_question(&mut ledger);
        let evidence = vote(&ledger, &["route-a"], 11);
        attest(&mut ledger, "witness-a", &evidence);
        match fault {
            "duplicate" => attest(&mut ledger, "witness-a", &evidence),
            "stale" => attest(&mut ledger, "witness-b", &evidence),
            "conflict" => {
                attest(&mut ledger, "witness-b", &evidence);
                let conflicting = vote(&ledger, &["route-b"], 11);
                attest(&mut ledger, "witness-c", &conflicting);
            }
            _ => unreachable!(),
        }
        let dispatch = plan(&mut ledger, if fault == "stale" { 11 } else { 10 });
        assert_eq!(dispatch.mode, AttentionMode::Fallback, "{fault}");
        assert_eq!(dispatch.contacts.len(), 2, "{fault}");
    }
}

#[test]
fn proof_binds_the_question_authorized_route_set_and_grants() {
    let (_directory, mut ledger) = setup();
    open_question(&mut ledger);
    let evidence = vote(&ledger, &["route-a"], 30);
    assert!(matches!(
        ledger.attest_attention_coverage(&actor("other"), QUESTION, &evidence, 10),
        Err(Error::CoverageDenied)
    ));
    ledger
        .create_attention_question(
            &actor("coordinator"),
            &question(
                "different",
                vec![
                    route("route-a", "peer-a", "scheduler"),
                    route("route-b", "peer-b", "scheduler"),
                ],
            ),
            10,
        )
        .unwrap();
    assert!(matches!(
        ledger.attest_attention_coverage(&actor("witness-a"), "different", &evidence, 10),
        Err(Error::CoverageDenied)
    ));
    attest(&mut ledger, "witness-a", &evidence);
    attest(&mut ledger, "witness-b", &evidence);
    ledger
        .revoke_wiki_access(&actor("scheduler"), "scheduler-read")
        .unwrap();
    grant(&ledger, "scheduler", "reissued-read", WikiOperation::Read);
    assert_eq!(plan(&mut ledger, 11).contacts.len(), 2);
}

#[test]
fn an_expired_proof_cannot_keep_a_previously_complete_question_closed() {
    let (_directory, mut ledger) = setup();
    open_question(&mut ledger);
    let evidence = vote(&ledger, &["route-a"], 12);
    attest(&mut ledger, "witness-a", &evidence);
    attest(&mut ledger, "witness-b", &evidence);
    let initial = plan(&mut ledger, 10);
    respond(&mut ledger, &initial.contacts[0], 2, 11, "Monday");
    assert_eq!(result(&ledger, 11).status, AttentionStatus::Complete);
    assert_eq!(result(&ledger, 12).status, AttentionStatus::Pending);
    let fallback = plan(&mut ledger, 12);
    assert_eq!(fallback.mode, AttentionMode::Fallback);
    assert_eq!(fallback.contacts.len(), 1);
    assert_eq!(fallback.contacts[0].route.id, "route-b");
}

#[test]
fn retrying_a_failed_selective_contact_does_not_cancel_fallback() {
    let (_directory, mut ledger) = setup();
    open_question(&mut ledger);
    let evidence = vote(&ledger, &["route-a"], 30);
    attest(&mut ledger, "witness-a", &evidence);
    attest(&mut ledger, "witness-b", &evidence);
    let initial = plan(&mut ledger, 10);
    let id = initial.contacts[0].id;
    ledger
        .record_attention_no_answer(&actor("coordinator"), id, 11)
        .unwrap();
    let retry = ledger
        .retry_attention_contact(&actor("coordinator"), id, 12)
        .unwrap()
        .unwrap();
    respond(&mut ledger, &retry, 2, 13, "Monday");
    let fallback = plan(&mut ledger, 13);
    assert_eq!(fallback.mode, AttentionMode::Fallback);
    assert_eq!(fallback.contacts[0].route.id, "route-b");
}

#[test]
fn refreshing_the_same_source_does_not_refresh_an_old_coverage_statement() {
    let (_directory, mut ledger) = setup();
    open_question(&mut ledger);
    let evidence = vote(&ledger, &["route-a"], 90);
    attest(&mut ledger, "witness-a", &evidence);
    attest(&mut ledger, "witness-b", &evidence);
    ledger
        .record_source(&actor("scheduler"), &observation(2, 30, "Monday"))
        .unwrap();
    assert_eq!(
        ledger
            .attention_coverage_basis(&actor("coordinator"), QUESTION, 31)
            .unwrap(),
        Some(evidence.basis),
    );
    let fallback = plan(&mut ledger, 31);
    assert_eq!(fallback.mode, AttentionMode::Fallback);
    assert_eq!(fallback.contacts.len(), 2);
}

#[test]
fn upgrading_schema_four_retains_existing_cases_and_budgets() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("schema-four.sqlite3");
    {
        let legacy = rusqlite::Connection::open(&path).unwrap();
        legacy
            .execute_batch(include_str!("../src/schema.sql"))
            .unwrap();
        legacy
            .execute_batch(include_str!("../src/decisions.sql"))
            .unwrap();
        legacy
            .execute_batch(include_str!("../src/execution.sql"))
            .unwrap();
        legacy.pragma_update(None, "user_version", 4).unwrap();
        legacy.execute_batch(
            "INSERT INTO decision_cases VALUES
                 ('schedule', 'coordinator', 'scheduler', 'release', 'update-readme',
                  'worktree-a/README.md', 1, 100, 20);
             INSERT INTO execution_budgets VALUES ('existing-budget', 'coordinator', 'accountant', 5);",
        ).unwrap();
    }
    {
        let mut ledger = Ledger::open(&path).unwrap();
        open_question(&mut ledger);
        assert_eq!(result(&ledger, 10).status, AttentionStatus::Held);
    }
    let migrated = rusqlite::Connection::open(path).unwrap();
    let units: i64 = migrated
        .query_row(
            "SELECT unit_limit FROM execution_budgets WHERE id = 'existing-budget'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(units, 5);
    assert_eq!(
        migrated
            .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
            .unwrap(),
        10
    );
}

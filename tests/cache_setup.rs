#[path = "support/cache_setup_inputs.rs"]
mod cache_setup_inputs;
#[path = "support/cache_setup_request.rs"]
mod cache_setup_request;

use agent_collaboration_baseline::{Error, Ledger, MemoryKind};
use cache_setup_inputs::*;
use cache_setup_request::{RequestFixture, enrollment};
use std::{fs, path::Path, sync::Barrier, thread};

fn counts(path: &Path) -> [i64; 5] {
    let db =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    [
        "decision_cases",
        "project_cases",
        "source_observations",
        "project_evidence",
        "cache_candidate_setups",
    ]
    .map(|table| {
        if db.table_exists(None, table).unwrap() {
            db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        } else {
            0
        }
    })
}

#[test]
fn existing_enrollment_supports_one_setup_and_atomic_replay() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().canonicalize().unwrap().join("team.sqlite3");
    let mut ledger = Ledger::open(&path).unwrap();
    let members = enroll(&mut ledger, true);
    assert_eq!(counts(&path), [0; 5]);
    drop(ledger);

    let gate = Barrier::new(2);
    let results = thread::scope(|scope| {
        let attempt = || {
            gate.wait();
            let mut ledger = Ledger::open_existing(&path).unwrap();
            RequestFixture::from_enrollment(members.clone())
                .run(&mut ledger, 12)
                .unwrap()
        };
        let left = scope.spawn(attempt);
        let right = scope.spawn(attempt);
        [left.join().unwrap(), right.join().unwrap()]
    });
    assert_eq!(results[0].evidence_id, results[1].evidence_id);
    assert_eq!(results[0].version, results[1].version);
    assert_ne!(results[0].created, results[1].created);
    assert_eq!(counts(&path), [1; 5]);

    let before = fs::read(&path).unwrap();
    let mut ledger = Ledger::open_existing(&path).unwrap();
    let retry = RequestFixture::from_enrollment(members)
        .run(&mut ledger, 13)
        .unwrap();
    assert!(!retry.created);
    assert_eq!(retry.evidence_id, results[0].evidence_id);
    assert_eq!(retry.version, results[0].version);
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn missing_grant_ambiguous_case_and_failed_publication_leave_no_setup() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let path = root.join("missing.sqlite3");
    let mut ledger = Ledger::open(&path).unwrap();
    let request = RequestFixture::from_enrollment(enroll(&mut ledger, false));
    let before = fs::read(&path).unwrap();
    assert!(matches!(
        request.run(&mut ledger, 12),
        Err(Error::WikiDenied)
    ));
    assert_eq!(counts(&path), [0; 5]);
    assert_eq!(before, fs::read(&path).unwrap());

    let path = root.join("publish.sqlite3");
    let mut ledger = Ledger::open(&path).unwrap();
    let mut request = RequestFixture::from_enrollment(enroll(&mut ledger, true));
    let before = fs::read(&path).unwrap();
    assert!(matches!(
        ledger.setup_cache_candidate(
            &caller("other-owner"),
            &caller(PUBLISHER),
            &request.setup(),
            || UNIX + 12
        ),
        Err(Error::CaseDenied)
    ));
    assert!(matches!(
        ledger.setup_cache_candidate(
            &caller(OWNER),
            &caller("other-publisher"),
            &request.setup(),
            || UNIX + 12
        ),
        Err(Error::WikiDenied)
    ));
    request.observation.observed_at = UNIX + 13;
    assert!(matches!(
        request.run(&mut ledger, 12),
        Err(Error::WikiDenied)
    ));
    assert_eq!(counts(&path), [0; 5]);
    assert_eq!(before, fs::read(&path).unwrap());

    request.observation = observation();
    ledger.create_case(&caller(OWNER), &case()).unwrap();
    let before = fs::read(&path).unwrap();
    assert!(matches!(
        request.run(&mut ledger, 12),
        Err(Error::CaseExists)
    ));
    assert_eq!(counts(&path), [1, 0, 0, 0, 0]);
    assert_eq!(before, fs::read(&path).unwrap());
}

#[test]
fn changed_enrollment_source_and_current_read_right_never_resume_the_pin() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().canonicalize().unwrap().join("team.sqlite3");
    let mut ledger = Ledger::open(&path).unwrap();
    let members = enroll(&mut ledger, true);
    let original = RequestFixture::from_enrollment(members.clone());
    let first = original.run(&mut ledger, 12).unwrap();
    let before = fs::read(&path).unwrap();
    let mut changed = RequestFixture::from_enrollment(members);
    changed.enrollment = enrollment(2);
    changed.plan.registration = format!("setup-reg.2.2.{}", UNIX + 5);
    assert!(matches!(
        changed.run(&mut ledger, 13),
        Err(Error::RequestConflict)
    ));
    changed = RequestFixture::from_enrollment(original.authority.clone());
    changed.observation.body.push('!');
    assert!(matches!(
        changed.run(&mut ledger, 13),
        Err(Error::RequestConflict)
    ));
    assert_eq!(counts(&path), [1; 5]);
    assert_eq!(before, fs::read(&path).unwrap());

    // A separate explicit source publication may still be refreshed by its owner.
    ledger
        .share_project_source(
            &caller(PUBLISHER),
            &project(),
            MemoryKind::Shared,
            &observation(),
            UNIX + 14,
        )
        .unwrap();
    let current = ledger
        .cache_candidate_parent_source(&caller(OWNER), &project(), &plan(), UNIX + 14)
        .unwrap();
    assert_ne!(current.evidence_id, first.evidence_id);
    assert!(matches!(
        original.run(&mut ledger, 14),
        Err(Error::SourceChanged)
    ));
    assert_eq!(counts(&path), [1, 1, 1, 2, 1]);

    ledger
        .revoke_wiki_access_at(&caller(PUBLISHER), REVIEW_GRANT, UNIX + 15)
        .unwrap();
    let before = fs::read(&path).unwrap();
    assert!(matches!(
        original.run(&mut ledger, 15),
        Err(Error::WikiDenied)
    ));
    assert_eq!(before, fs::read(&path).unwrap());
}

const C5_TABLES: &[&str] = &[
    "cache_candidate_close_links",
    "cache_candidate_close_seals",
    "cache_candidate_consultations",
    "cache_candidate_opinions",
    "cache_candidate_reads",
];

fn remove_c5_tables(path: &Path, tables: &[&str]) {
    // Model pre-C5 registration without going through the opening path that
    // installs optional tables. The product probe also uses unmodified main.
    let db = rusqlite::Connection::open(path).unwrap();
    for table in tables {
        db.execute_batch(&format!("DROP TABLE {table}")).unwrap();
    }
}

#[test]
fn first_setup_installs_c5_on_an_enrolled_ledger_and_fences_the_new_tables() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("team.sqlite3");
    let mut ledger = Ledger::open(&path).unwrap();
    let request = RequestFixture::from_enrollment(enroll(&mut ledger, true));
    remove_c5_tables(&path, C5_TABLES);

    let receipt = request.run(&mut ledger, 12).unwrap();
    assert!(receipt.created);
    assert_eq!(counts(&path), [1; 5]);
    let before_retry = fs::read(&path).unwrap();
    let retry = request.run(&mut ledger, 13).unwrap();
    assert_eq!(receipt.evidence_id, retry.evidence_id);
    assert_eq!(receipt.version, retry.version);
    assert!(!retry.created);
    assert_eq!(fs::read(&path).unwrap(), before_retry);

    let db = rusqlite::Connection::open(&path).unwrap();
    for table in C5_TABLES.iter().copied().chain(["cache_candidate_setups"]) {
        for operation in ["INSERT", "UPDATE", "DELETE"] {
            let trigger = format!("v12_{operation}_{table}");
            let sql: String = db
                .query_row(
                    "SELECT sql FROM sqlite_schema WHERE type='trigger' AND tbl_name=?1 AND name=?2",
                    rusqlite::params![table, trigger],
                    |row| row.get(0),
                )
                .unwrap();
            assert!(sql.contains("agentcottage_v12()"));
        }
    }
}

#[test]
fn legacy_setup_rejection_and_publication_failure_restore_the_original_schema() {
    let tmp = tempfile::tempdir().unwrap();
    for (name, issue_owner_grant) in [("grant", false), ("publish", true)] {
        let path = tmp.path().join(format!("{name}.sqlite3"));
        let mut ledger = Ledger::open(&path).unwrap();
        let mut request = RequestFixture::from_enrollment(enroll(&mut ledger, issue_owner_grant));
        request.observation.observed_at = UNIX + 13;
        remove_c5_tables(&path, C5_TABLES);
        let original = fs::read(&path).unwrap();
        assert!(matches!(
            request.run(&mut ledger, 12),
            Err(Error::WikiDenied)
        ));
        assert_eq!(counts(&path), [0; 5]);
        assert_eq!(fs::read(&path).unwrap(), original, "{name}");
    }
}

#[test]
fn incomplete_c5_schema_is_not_treated_as_an_uninitialized_ledger() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("team.sqlite3");
    let mut ledger = Ledger::open(&path).unwrap();
    let request = RequestFixture::from_enrollment(enroll(&mut ledger, true));
    remove_c5_tables(&path, &["cache_candidate_close_links"]);
    let original = fs::read(&path).unwrap();
    assert!(matches!(
        request.run(&mut ledger, 12),
        Err(Error::CaseDenied)
    ));
    assert_eq!(counts(&path), [0; 5]);
    assert_eq!(fs::read(&path).unwrap(), original);
}

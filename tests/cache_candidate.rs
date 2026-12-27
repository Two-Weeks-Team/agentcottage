use agent_collaboration_baseline::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

const BODY: &str = r#"{"kind":"cache-candidate","alias":"X","forecast":104857600}"#;

fn caller(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn version(revision: i64, body: &str) -> SourceVersion {
    SourceVersion {
        revision,
        digest: Sha256::digest(body.as_bytes()).into(),
    }
}

#[test]
fn cache_candidate_reads_bind_distinct_authors_to_the_live_plan() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("team.sqlite3");
    let mut db = Ledger::open(&path).unwrap();
    let owner = caller("owner");
    let source = caller("source");
    let researcher = caller("A1");
    let reviewer = caller("J1");
    let window = Window {
        from: 1,
        until: 100,
    };
    let project = ProjectScope {
        project_id: "project".into(),
        room_id: "room".into(),
        wiki: WikiScope {
            owner: "source".into(),
            document: "candidate-X".into(),
            case_id: "cache-case".into(),
            purpose: "cache-review".into(),
        },
    };
    db.create_case(
        &owner,
        &CaseSpec {
            scope: project.wiki.clone(),
            target: "X".into(),
            window,
            max_source_age: 100,
        },
    )
    .unwrap();
    db.bind_project_case(&owner, &project, 2).unwrap();
    let grant = |db: &Ledger, principal: &str, grant_id: &str, from| {
        db.grant_wiki_access(
            &source,
            &WikiGrant {
                id: grant_id.into(),
                principal: principal.into(),
                scope: project.wiki.clone(),
                operation: WikiOperation::Read,
                window: Window { from, until: 100 },
            },
        )
        .unwrap();
    };
    grant(&db, "owner", "read-owner", 1);
    grant(&db, "A1", "read-A1", 1);
    grant(&db, "J1", "read-J1", 1);
    let publish = |db: &mut Ledger, revision, body: &str, at| {
        let observation = SourceObservation {
            document: project.wiki.document.clone(),
            revision,
            observed_at: at,
            effective: window,
            body: body.into(),
        };
        db.record_source(&source, &observation).unwrap();
        if revision == 2 {
            db.share_project_source(&source, &project, MemoryKind::Shared, &observation, at)
                .unwrap();
        } else {
            db.correct_project_source(&source, &project, 2, &observation, at)
                .unwrap();
        }
    };
    publish(&mut db, 2, BODY, 3);
    db.create_execution_budget(
        &owner,
        &ExecutionBudget {
            id: "scope-budget".into(),
            accountant: "accounts".into(),
            limit: 1,
        },
    )
    .unwrap();
    let appoint = |db: &mut Ledger, role: &str, principal: &str| {
        db.create_role(
            &owner,
            &RoleSpec {
                id: role.into(),
                purpose: project.wiki.purpose.clone(),
                target_id: "X".into(),
                device: "M".into(),
                physical_id: "fixture-machine".into(),
                budget_id: "scope-budget".into(),
            },
        )
        .unwrap();
        let verified = VerifiedConnection::from_trusted_adapter(
            caller(principal),
            caller("connector"),
            "M",
            100,
            &["read", "propose"],
        );
        db.appoint_team(
            &owner,
            &AppointmentSpec {
                id: format!("assignment-{role}"),
                role_id: role.into(),
                principal: principal.into(),
                connector: "connector".into(),
                window,
            },
            &verified,
            0,
            4,
        )
        .unwrap()
    };
    let research_assignment = appoint(&mut db, "researcher", "A1");
    let review_assignment = appoint(&mut db, "reviewer", "J1");
    let plan = CacheCandidatePlan {
        registration: "P".into(),
        mac: "M".into(),
        volume: "V".into(),
        task: "K".into(),
        target: "X".into(),
        fingerprint: "F".into(),
        event: std::env::var("C5_FIXTURE_EVENT").unwrap_or_else(|_| "event-K".into()),
        revision: 2,
        basis: "basis-X-2".into(),
        seq: 40,
    };
    let research = CacheCandidateReadContext {
        plan: &plan,
        project: &project,
        source: version(2, BODY),
        actor: &researcher,
        appointment: &research_assignment,
        grant_id: "read-A1",
        device: "M",
        physical_id: "fixture-machine",
        session: "research-session",
        session_window: Window { from: 5, until: 90 },
        now: 10,
    };
    let review = CacheCandidateReadContext {
        actor: &reviewer,
        appointment: &review_assignment,
        grant_id: "read-J1",
        session: "review-session",
        now: 11,
        ..research
    };

    assert_eq!(
        db.project_memory(&owner, "project", "room", "cache-review", 9)
            .unwrap()
            .len(),
        1
    );
    // Visibility and the exact same plan text do not attest an actual read.
    assert!(
        db.cache_candidate_read_proof(Some(&research), 1)
            .unwrap()
            .is_none()
    );
    assert!(db.read_cache_candidate(None).unwrap().is_none());
    let first = db.read_cache_candidate(Some(&research)).unwrap().unwrap();
    assert_eq!(first.body, BODY);
    assert_eq!(first.receipt.role, "researcher");
    assert_eq!(first.receipt.author, "A1");
    assert_eq!(first.receipt.read_at, 10);
    assert!(
        db.cache_candidate_read_proof(Some(&review), first.receipt.id)
            .unwrap()
            .is_none()
    );

    let second = db.read_cache_candidate(Some(&review)).unwrap().unwrap();
    assert_eq!(second.body, BODY);
    assert_eq!(second.receipt.role, "reviewer");
    assert_eq!(second.receipt.author, "J1");
    assert_eq!(second.receipt.read_at, 11);
    assert_ne!(first.receipt.id, second.receipt.id);
    assert_ne!(first.receipt.session_digest, second.receipt.session_digest);
    assert_eq!(first.receipt.evidence_id, second.receipt.evidence_id);
    assert_eq!(first.receipt.plan, second.receipt.plan);
    assert_eq!(
        first.receipt.source_revision,
        second.receipt.source_revision
    );
    assert_eq!(first.receipt.source_digest, second.receipt.source_digest);

    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    // The model label in the upstream synthetic session catalog changes;
    // the verified principal, assignment and actual session remain the same.
    let catalog = |model| (research.actor, model);
    let (old_actor, _) = catalog("fixture-model-one");
    let (new_actor, _) = catalog("fixture-model-two");
    assert!(std::ptr::eq(old_actor, new_actor));
    let retry = CacheCandidateReadContext {
        actor: new_actor,
        now: 12,
        ..research
    };
    assert_eq!(
        db.read_cache_candidate(Some(&retry)).unwrap(),
        Some(first.clone())
    );
    let review_later = CacheCandidateReadContext { now: 12, ..review };
    let bytes = fs::read(&path).unwrap();
    let a = db
        .cache_candidate_read_proof(Some(&retry), first.receipt.id)
        .unwrap()
        .unwrap();
    let b = db
        .cache_candidate_read_proof(Some(&review_later), second.receipt.id)
        .unwrap()
        .unwrap();
    assert_eq!(a, first.receipt);
    assert_eq!(b, second.receipt);
    assert_eq!(fs::read(&path).unwrap(), bytes);

    if let Some(out) = std::env::var_os("C5_CANDIDATE_PROOFS") {
        let out = PathBuf::from(out);
        let missed_review = db
            .cache_candidate_read_proof(Some(&review_later), a.id)
            .unwrap();
        let differing_session = CacheCandidateReadContext {
            session: "unread-session",
            ..retry
        };
        let missed_research = db
            .cache_candidate_read_proof(Some(&differing_session), a.id)
            .unwrap();
        fs::write(
            &out,
            json!({
                "research": a, "review": b, "unread_reviewer": missed_review,
                "unread_researcher": missed_research,
            })
            .to_string(),
        )
        .unwrap();

        if let Some(driver) = std::env::var_os("C5_ML_TEST_DRIVER") {
            let output = Command::new(std::env::var_os("C5_ML_TEST_PYTHON").unwrap())
                .arg(driver)
                .arg("consume")
                .arg(&out)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let mark: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(mark["event"], plan.event);
            assert_eq!(mark["contributions"], 2);
            assert_eq!(mark["status"], "closed");
            // The other ledger now has a real close signal. Its host adapter
            // answers with no live planning context for subsequent access.
            assert!(db.read_cache_candidate(None).unwrap().is_none());
            assert!(db.cache_candidate_read_proof(None, b.id).unwrap().is_none());
            println!("C5 product contributions and durable close: {mark}");
        }
    }

    let other_plan = CacheCandidatePlan {
        revision: 3,
        ..plan.clone()
    };
    let other_event = CacheCandidatePlan {
        event: "other-event".into(),
        ..plan.clone()
    };
    let other_basis = CacheCandidatePlan {
        basis: "same-text-other-reference".into(),
        ..plan.clone()
    };
    let wrong_project = ProjectScope {
        room_id: "other-room".into(),
        ..project.clone()
    };
    for different in [
        CacheCandidateReadContext {
            plan: &other_plan,
            ..retry
        },
        CacheCandidateReadContext {
            plan: &other_event,
            ..retry
        },
        CacheCandidateReadContext {
            plan: &other_basis,
            ..retry
        },
        CacheCandidateReadContext {
            source: version(3, BODY),
            ..retry
        },
        CacheCandidateReadContext {
            project: &wrong_project,
            ..retry
        },
        CacheCandidateReadContext {
            session: "unread-session",
            ..retry
        },
        CacheCandidateReadContext {
            device: "other-M",
            ..retry
        },
        CacheCandidateReadContext {
            physical_id: "other-machine",
            ..retry
        },
        CacheCandidateReadContext { now: 90, ..retry },
        CacheCandidateReadContext { now: 9, ..retry },
    ] {
        assert!(
            db.cache_candidate_read_proof(Some(&different), first.receipt.id)
                .unwrap()
                .is_none()
        );
    }
    assert!(
        db.cache_candidate_read_proof(None, first.receipt.id)
            .unwrap()
            .is_none()
    );
    println!("distinct same-basis receipts, model-independent reopen, no post-close proof");

    let wrong_reader_grant = CacheCandidateReadContext {
        grant_id: "read-J1",
        ..retry
    };
    assert!(
        db.read_cache_candidate(Some(&wrong_reader_grant))
            .unwrap()
            .is_none()
    );
    db.revoke_wiki_access_at(&source, "read-J1", 13).unwrap();
    let revoked = CacheCandidateReadContext { now: 14, ..review };
    assert!(db.read_cache_candidate(Some(&revoked)).unwrap().is_none());
    assert!(
        db.cache_candidate_read_proof(Some(&revoked), second.receipt.id)
            .unwrap()
            .is_none()
    );
    grant(&db, "J1", "read-J1-new", 15);
    let renewed = CacheCandidateReadContext {
        now: 15,
        grant_id: "read-J1-new",
        ..review
    };
    assert!(
        db.cache_candidate_read_proof(Some(&renewed), second.receipt.id)
            .unwrap()
            .is_none()
    );
    let fresh = db.read_cache_candidate(Some(&renewed)).unwrap().unwrap();
    assert_ne!(fresh.receipt.id, second.receipt.id);
    assert_eq!(fresh.receipt.read_at, 15);
    let read_after = CacheCandidateReadContext { now: 15, ..retry };
    assert_eq!(
        db.cache_candidate_read_proof(Some(&read_after), first.receipt.id)
            .unwrap(),
        Some(first.receipt.clone())
    );

    db.fence_appointment(
        &owner,
        &research_assignment.appointment_id,
        AppointmentFence::Suspend,
        16,
    )
    .unwrap();
    let cut_off = CacheCandidateReadContext { now: 16, ..retry };
    assert!(
        db.cache_candidate_read_proof(Some(&cut_off), first.receipt.id)
            .unwrap()
            .is_none()
    );
    publish(
        &mut db,
        3,
        r#"{"kind":"cache-candidate","alias":"X","changed":true}"#,
        16,
    );
    let superseded = CacheCandidateReadContext { now: 17, ..renewed };
    assert!(
        db.read_cache_candidate(Some(&superseded))
            .unwrap()
            .is_none()
    );
    assert!(
        db.cache_candidate_read_proof(Some(&superseded), fresh.receipt.id)
            .unwrap()
            .is_none()
    );
    let conn = rusqlite::Connection::open(&path).unwrap();
    for table in [
        "case_approvals",
        "case_start_grants",
        "claims",
        "execution_outbox",
        "effect_receipts",
    ] {
        let rows: i64 = conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 0, "unexpected {table}");
    }
    let count: i64 = conn
        .query_row("SELECT count(*) FROM cache_candidate_reads", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(count, 3);
    println!(
        "revoked and superseded evidence denied, regrant required new read, no approvals or execution"
    );
}

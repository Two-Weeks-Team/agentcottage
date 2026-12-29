use super::{Exchange, Permission, Response, Step};
use crate::{
    AppointmentAuthority, AppointmentSpec, CacheCandidateOpinion, CacheCandidatePlan,
    CacheCandidateReadContext, CacheReviewReason, CacheReviewVote, CaseSpec, ExecutionBudget,
    FixtureCaller, Ledger, MemoryKind, ProjectScope, RoleSpec, SourceObservation,
    VerifiedConnection, WikiGrant, WikiOperation, WikiScope, Window,
};

fn window(from: i64, until: i64) -> Window {
    Window { from, until }
}

fn appoint(
    db: &mut Ledger,
    owner: &FixtureCaller,
    actor: &str,
    role: &str,
) -> AppointmentAuthority {
    db.create_role(
        owner,
        &RoleSpec {
            id: role.into(),
            purpose: "plan".into(),
            target_id: "cache-fixture".into(),
            device: "mac-fixture".into(),
            physical_id: "local-fixture".into(),
            budget_id: "period".into(),
        },
    )
    .unwrap();
    db.appoint_team(
        owner,
        &AppointmentSpec {
            id: format!("assign-{role}"),
            role_id: role.into(),
            principal: actor.into(),
            connector: "fixture-link".into(),
            window: window(10, 100),
        },
        &VerifiedConnection::from_trusted_adapter(
            FixtureCaller::from_trusted_adapter(actor),
            FixtureCaller::from_trusted_adapter("fixture-link"),
            "mac-fixture",
            100,
            &["read", "propose"],
        ),
        0,
        10,
    )
    .unwrap()
}

#[test]
fn every_consultation_stage_checks_the_pin_inside_its_write_transaction() {
    let dir = tempfile::tempdir().unwrap();
    // open_existing refuses symlinks; macOS temp dirs sit under /var -> /private/var.
    let path = dir.path().canonicalize().unwrap().join("team.sqlite3");
    let mut db = Ledger::open(&path).unwrap();
    let owner = FixtureCaller::from_trusted_adapter("research");
    let reviewer = FixtureCaller::from_trusted_adapter("advisor");
    let source = FixtureCaller::from_trusted_adapter("issuer");
    let scope = WikiScope {
        owner: "issuer".into(),
        document: "cache-source".into(),
        case_id: "cache-case".into(),
        purpose: "plan".into(),
    };
    let project = ProjectScope {
        project_id: "team".into(),
        room_id: "fixture".into(),
        wiki: scope.clone(),
    };
    db.create_case(
        &owner,
        &CaseSpec {
            scope: scope.clone(),
            target: "cache-fixture".into(),
            window: window(1, 100),
            max_source_age: 100,
        },
    )
    .unwrap();
    db.bind_project_case(&owner, &project, 6).unwrap();
    db.create_execution_budget(
        &owner,
        &ExecutionBudget {
            id: "period".into(),
            accountant: "accounting".into(),
            limit: 1,
        },
    )
    .unwrap();
    for (id, principal) in [
        ("research-grant", "research"),
        ("reviewer-grant", "advisor"),
    ] {
        db.grant_wiki_access(
            &source,
            &WikiGrant {
                id: id.into(),
                principal: principal.into(),
                scope: scope.clone(),
                operation: WikiOperation::Read,
                window: window(1, 100),
            },
        )
        .unwrap();
    }
    let observation = SourceObservation {
        document: "cache-source".into(),
        revision: 2,
        observed_at: 7,
        effective: window(1, 100),
        body: "synthetic-cache".into(),
    };
    db.record_source(&source, &observation).unwrap();
    db.share_project_source(&source, &project, MemoryKind::Shared, &observation, 8)
        .unwrap();
    let research = appoint(&mut db, &owner, "research", "researcher");
    let review = appoint(&mut db, &owner, "advisor", "reviewer");
    let plan = CacheCandidatePlan {
        registration: "fixture.1.1.9".into(),
        mac: "mac-fixture".into(),
        volume: "fixture-volume".into(),
        task: "consult".into(),
        target: "cache-fixture".into(),
        fingerprint: "fixture-fingerprint".into(),
        event: "consult-event".into(),
        revision: 1,
        basis: "fixture-basis".into(),
        seq: 1,
    };
    let old = db
        .cache_candidate_parent_source(&owner, &project, &plan, 11)
        .unwrap();
    Ledger::open_existing(&path)
        .unwrap()
        .share_project_source(&source, &project, MemoryKind::Shared, &observation, 12)
        .unwrap();
    let current = db
        .cache_candidate_parent_source(&owner, &project, &plan, 12)
        .unwrap();
    assert_eq!(old.version, current.version);
    assert_ne!(old.evidence_id, current.evidence_id);

    let a = CacheCandidateReadContext {
        plan: &plan,
        project: &project,
        source: old.version,
        actor: &owner,
        appointment: &research,
        grant_id: "research-grant",
        device: "mac-fixture",
        physical_id: "local-fixture",
        session: "research-session",
        session_window: window(10, 100),
        now: 13,
    };
    let b = CacheCandidateReadContext {
        actor: &reviewer,
        appointment: &review,
        grant_id: "reviewer-grant",
        session: "reviewer-session",
        ..a
    };
    let sample = serde_json::from_value(serde_json::json!({
        "device_id":"mac-fixture","measured_at":"2030-01-01T00:00:13Z","retain_until":90
    }))
    .unwrap();
    assert!(
        db.read_cache_candidate_with_sample(Some(&a), Some(old.evidence_id), Some(&sample))
            .unwrap()
            .is_none()
    );
    let samples: i64 = db
        .connection
        .query_row("SELECT count(*) FROM cache_work_events", [], |r| r.get(0))
        .unwrap();
    assert_eq!(samples, 0);
    let ra = db
        .read_cache_candidate_for_publication(Some(&a), Some(current.evidence_id))
        .unwrap()
        .unwrap()
        .receipt;
    let rb = db
        .read_cache_candidate_for_publication(Some(&b), Some(current.evidence_id))
        .unwrap()
        .unwrap()
        .receipt;
    db.record_cache_candidate_opinion_for_publication(
        Some(&a),
        ra.id,
        CacheCandidateOpinion::Forecast {
            forecast_bytes: 4096,
        },
        Some(current.evidence_id),
    )
    .unwrap()
    .unwrap();
    let permission = Permission {
        generation: 1,
        window: window(10, 100),
    };
    let mut exchange = Exchange {
        research: a,
        review: b,
        research_read_id: ra.id,
        review_read_id: rb.id,
        publication: Some(old.evidence_id),
        permission: &permission,
        planning: true,
    };
    let unchanged = std::fs::read(&path).unwrap();
    assert!(
        db.cache_candidate_consult(&owner, &exchange, &Step::Request, None)
            .unwrap()
            .is_none()
    );
    assert_eq!(unchanged, std::fs::read(&path).unwrap());

    exchange.publication = Some(current.evidence_id);
    let Response::Requested { receipt } = db
        .cache_candidate_consult(&owner, &exchange, &Step::Request, None)
        .unwrap()
        .unwrap()
    else {
        panic!("expected a current consultation")
    };
    let step = Step::Read {
        consultation_id: receipt.id,
    };
    exchange.publication = Some(old.evidence_id);
    let unchanged = std::fs::read(&path).unwrap();
    assert!(
        db.cache_candidate_consult(&reviewer, &exchange, &step, None)
            .unwrap()
            .is_none()
    );
    assert_eq!(unchanged, std::fs::read(&path).unwrap());
    exchange.publication = Some(current.evidence_id);
    let Response::Read { citation, .. } = db
        .cache_candidate_consult(&reviewer, &exchange, &step, None)
        .unwrap()
        .unwrap()
    else {
        panic!("expected current disclosure")
    };
    let reply = Step::Reply {
        consultation_id: receipt.id,
        citation,
        independent_review_id: None,
        value: CacheCandidateOpinion::Review {
            vote: CacheReviewVote::Agree,
            reason: CacheReviewReason::ReproducibleOutput,
            prediction: None,
        },
    };
    exchange.publication = Some(old.evidence_id);
    let unchanged = std::fs::read(&path).unwrap();
    assert!(
        db.cache_candidate_consult(&reviewer, &exchange, &reply, None)
            .unwrap()
            .is_none()
    );
    assert_eq!(unchanged, std::fs::read(&path).unwrap());
    exchange.publication = Some(current.evidence_id);
    assert!(matches!(
        db.cache_candidate_consult(&reviewer, &exchange, &reply, None)
            .unwrap(),
        Some(Response::Replied { .. })
    ));
    println!(
        "consultation publication gate: all three writes denied for expired id {}, accepted for current id {}",
        old.evidence_id, current.evidence_id
    );
}

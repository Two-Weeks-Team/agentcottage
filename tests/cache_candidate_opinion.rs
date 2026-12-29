#![cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use agent_collaboration_baseline::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use team_client::{Client, caller};

struct Candidate {
    plan: CacheCandidatePlan,
    project: ProjectScope,
    source: SourceVersion,
    owner: FixtureCaller,
    reviewer: FixtureCaller,
    research: AppointmentAuthority,
    review: AppointmentAuthority,
}

impl Candidate {
    fn research(&self, now: i64) -> CacheCandidateReadContext<'_> {
        CacheCandidateReadContext {
            plan: &self.plan,
            project: &self.project,
            source: self.source,
            actor: &self.owner,
            appointment: &self.research,
            grant_id: "candidate-owner",
            device: "mac-a",
            physical_id: "workspace",
            session: "candidate-research-session",
            session_window: Window {
                from: 10,
                until: 100,
            },
            now,
        }
    }

    fn review(&self, now: i64) -> CacheCandidateReadContext<'_> {
        CacheCandidateReadContext {
            actor: &self.reviewer,
            appointment: &self.review,
            grant_id: "candidate-reviewer",
            session: "candidate-review-session",
            ..self.research(now)
        }
    }
}

fn fixture(reviewer: &str) -> (Client, Candidate) {
    let mut client = Client::new();
    let owner = caller("viewer");
    let source = caller("candidate-source");
    let window = Window {
        from: 1,
        until: 100,
    };
    let project = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: WikiScope {
            owner: "candidate-source".into(),
            document: "cache-output".into(),
            case_id: "cache-K".into(),
            purpose: "plan".into(),
        },
    };
    client
        .db
        .create_case(
            &owner,
            &CaseSpec {
                scope: project.wiki.clone(),
                target: "schedule.md".into(),
                window,
                max_source_age: 100,
            },
        )
        .unwrap();
    client.db.bind_project_case(&owner, &project, 6).unwrap();
    for (principal, id) in [
        ("viewer", "candidate-owner"),
        (reviewer, "candidate-reviewer"),
    ] {
        client
            .db
            .grant_wiki_access(
                &source,
                &WikiGrant {
                    id: id.into(),
                    principal: principal.into(),
                    scope: project.wiki.clone(),
                    operation: WikiOperation::Read,
                    window,
                },
            )
            .unwrap();
    }
    let observation = SourceObservation {
        document: project.wiki.document.clone(),
        revision: 2,
        observed_at: 7,
        effective: window,
        body: r#"{"kind":"cache-candidate","target":"synthetic-cache"}"#.into(),
    };
    client.db.record_source(&source, &observation).unwrap();
    client
        .db
        .share_project_source(&source, &project, MemoryKind::Shared, &observation, 8)
        .unwrap();
    client
        .db
        .create_role(
            &owner,
            &RoleSpec {
                id: "reviewer".into(),
                purpose: "plan".into(),
                target_id: "schedule.md".into(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                budget_id: "period".into(),
            },
        )
        .unwrap();
    let review = client
        .db
        .appoint_team(
            &owner,
            &AppointmentSpec {
                id: "assign-cache-review".into(),
                role_id: "reviewer".into(),
                principal: reviewer.into(),
                connector: "link".into(),
                window,
            },
            &VerifiedConnection::from_trusted_adapter(
                caller(reviewer),
                caller("link"),
                "mac-a",
                100,
                &["read", "propose"],
            ),
            0,
            10,
        )
        .unwrap();
    let research = client
        .db
        .appointment_status(&owner, "assign-researcher")
        .unwrap()
        .authority;
    let plan = CacheCandidatePlan {
        registration: "fixture-registration".into(),
        mac: "mac-a".into(),
        volume: "fixture-volume".into(),
        task: "K".into(),
        target: "schedule.md".into(),
        fingerprint: "fixture-fingerprint".into(),
        event: "cache-event".into(),
        revision: 2,
        basis: "cache-basis".into(),
        seq: 40,
    };
    (
        client,
        Candidate {
            plan,
            project,
            owner,
            reviewer: caller(reviewer),
            research,
            review,
            source: SourceVersion {
                revision: 2,
                digest: Sha256::digest(observation.body.as_bytes()).into(),
            },
        },
    )
}

const FORECAST: CacheCandidateOpinion = CacheCandidateOpinion::Forecast {
    forecast_bytes: 104857600,
};
const REVIEW: CacheCandidateOpinion = CacheCandidateOpinion::Review {
    vote: CacheReviewVote::Disagree,
    reason: CacheReviewReason::StillInUse,
    prediction: None,
};

#[test]
fn records_only_actual_current_opinions_and_reopens_without_duplicates() {
    let (mut client, candidate) = fixture("advisor");
    let first = client
        .db
        .read_cache_candidate(Some(&candidate.research(10)))
        .unwrap()
        .unwrap();
    let second = client
        .db
        .read_cache_candidate(Some(&candidate.review(11)))
        .unwrap()
        .unwrap();
    let a = first.receipt.id;
    let b = second.receipt.id;
    assert_eq!(client.count("cache_candidate_opinions"), 0);
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.research(12)), a)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.review(12)), b)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.review(12)), b, REVIEW)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.research(12)), b, FORECAST)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.research(12)), a, REVIEW)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(
                Some(&candidate.research(12)),
                a,
                CacheCandidateOpinion::Forecast { forecast_bytes: -1 }
            )
            .unwrap()
            .is_none()
    );

    let research = client
        .db
        .record_cache_candidate_opinion(Some(&candidate.research(13)), a, FORECAST)
        .unwrap()
        .unwrap();
    assert_eq!(research.read, first.receipt);
    assert_eq!(research.submitted_at, 13);
    assert_eq!(research.value, FORECAST);
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.research(12)), a)
            .unwrap()
            .is_none()
    );

    let same_session = CacheCandidateReadContext {
        session: candidate.research(14).session,
        ..candidate.review(14)
    };
    let mistaken = client
        .db
        .read_cache_candidate(Some(&same_session))
        .unwrap()
        .unwrap();
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&same_session), mistaken.receipt.id, REVIEW)
            .unwrap()
            .is_none()
    );
    let review = client
        .db
        .record_cache_candidate_opinion(Some(&candidate.review(14)), b, REVIEW)
        .unwrap()
        .unwrap();
    assert_eq!(review.read, second.receipt);
    assert_eq!(review.submitted_at, 14);
    assert_eq!(review.value, REVIEW);
    assert_eq!(research.read.evidence_id, review.read.evidence_id);
    assert_ne!(research.read.author, review.read.author);
    assert_ne!(research.read.session_digest, review.read.session_digest);
    println!(
        "reads alone: zero; authenticated, separately authored forecast and disagreement: two"
    );

    let different_plan = CacheCandidatePlan {
        revision: 3,
        ..candidate.plan.clone()
    };
    let altered = CacheCandidateReadContext {
        plan: &different_plan,
        ..candidate.research(15)
    };
    let different_sequence = CacheCandidatePlan {
        seq: 41,
        ..candidate.plan.clone()
    };
    let unconfirmed_epoch = AppointmentAuthority {
        epoch: candidate.research.epoch + 1,
        ..candidate.research.clone()
    };
    let different_publication = SourceVersion {
        revision: 3,
        ..candidate.source
    };
    for bad in [
        altered,
        CacheCandidateReadContext {
            plan: &different_sequence,
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            actor: &candidate.reviewer,
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            appointment: &unconfirmed_epoch,
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            source: different_publication,
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            session: "new-session",
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            session_window: Window {
                from: 12,
                until: 100,
            },
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            device: "other-mac",
            ..candidate.research(15)
        },
        CacheCandidateReadContext {
            now: 100,
            ..candidate.research(15)
        },
    ] {
        assert!(
            client
                .db
                .record_cache_candidate_opinion(Some(&bad), a, FORECAST)
                .unwrap()
                .is_none()
        );
        assert!(
            client
                .db
                .cache_candidate_opinion_proof(Some(&bad), a)
                .unwrap()
                .is_none()
        );
    }
    // A trusted adapter will supply no writer context when disconnected or closed.
    assert!(
        client
            .db
            .record_cache_candidate_opinion(None, a, FORECAST)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(None, a)
            .unwrap()
            .is_none()
    );
    let alias = CacheCandidatePlan {
        event: "copied-event".into(),
        ..candidate.plan.clone()
    };
    let aliased = CacheCandidateReadContext {
        plan: &alias,
        ..candidate.research(15)
    };
    let fresh_alias_read = client
        .db
        .read_cache_candidate(Some(&aliased))
        .unwrap()
        .unwrap();
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&aliased), fresh_alias_read.receipt.id, FORECAST)
            .unwrap()
            .is_none()
    );

    let db_path = client
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("team.sqlite3");
    let Client { dir, db, session } = client;
    drop(db);
    let mut client = Client {
        dir,
        db: Ledger::open_existing(&db_path).unwrap(),
        session,
    };
    let before = fs::read(&db_path).unwrap();
    assert_eq!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.research(16)), a)
            .unwrap(),
        Some(research.clone())
    );
    assert_eq!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.review(16)), b)
            .unwrap(),
        Some(review.clone())
    );
    assert_eq!(fs::read(&db_path).unwrap(), before);
    assert_eq!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.review(16)), b, REVIEW)
            .unwrap(),
        Some(review.clone())
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(
                Some(&candidate.review(16)),
                b,
                CacheCandidateOpinion::Review {
                    vote: CacheReviewVote::Agree,
                    reason: CacheReviewReason::StillInUse,
                    prediction: None
                },
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(client.count("cache_candidate_opinions"), 2);

    if let Some(out) = std::env::var_os("C5_OPINION_WIRE") {
        fs::write(out, json!([research, review]).to_string()).unwrap();
    }
    client
        .db
        .revoke_wiki_access_at(&caller("candidate-source"), "candidate-reviewer", 17)
        .unwrap();
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.review(18)), b, REVIEW)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.review(18)), b)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.research(18)), a)
            .unwrap(),
        Some(research)
    );
    assert_eq!(client.count("cache_candidate_opinions"), 2);
    client.no_effect();
    println!(
        "reopen and identical retry kept two opinions; scope, session, closed phase and revocation fail closed; no approval or effects"
    );
}

#[test]
fn researcher_cannot_review_their_own_candidate_through_another_appointment() {
    let (mut client, candidate) = fixture("viewer");
    let a = client
        .db
        .read_cache_candidate(Some(&candidate.research(10)))
        .unwrap()
        .unwrap();
    let b = client
        .db
        .read_cache_candidate(Some(&candidate.review(11)))
        .unwrap()
        .unwrap();
    assert_eq!(a.receipt.author, b.receipt.author);
    assert_ne!(a.receipt.session_digest, b.receipt.session_digest);
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.research(12)), a.receipt.id, FORECAST)
            .unwrap()
            .is_some()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&candidate.review(13)), b.receipt.id, REVIEW)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&candidate.review(13)), b.receipt.id)
            .unwrap()
            .is_none()
    );
    assert_eq!(client.count("cache_candidate_opinions"), 1);
    client.no_effect();
}

#[path = "support/cache_candidate_history.rs"]
mod history;

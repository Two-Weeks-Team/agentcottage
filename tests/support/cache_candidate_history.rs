use super::{FORECAST, REVIEW, caller, fixture};
use agent_collaboration_baseline::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf, process::Command};

fn ml(stage: &str, request: Value) -> Option<Value> {
    let driver = std::env::var_os("C5_HISTORY_ML_DRIVER")?;
    let folder = PathBuf::from(std::env::var_os("C5_HISTORY_ML_STORE").unwrap());
    let input = folder.join(format!("{stage}-input.json"));
    fs::write(&input, request.to_string()).unwrap();
    let output = Command::new(std::env::var_os("C5_HISTORY_ML_PYTHON").unwrap())
        .arg(driver)
        .arg(stage)
        .arg(input)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    println!("ML {stage} {value}");
    Some(value)
}

#[test]
fn only_the_prepared_committed_contributions_are_citable_under_current_scope() {
    let (mut client, mut candidate) = fixture("advisor");
    let setup = ml("prepare", json!({}));
    if let Some(ids) = &setup {
        candidate.plan.event = ids["event"].as_str().unwrap().into();
    }
    let next = CacheCandidatePlan {
        event: setup
            .as_ref()
            .map_or("next-event", |ids| ids["next"].as_str().unwrap())
            .into(),
        task: "K2".into(),
        revision: 1,
        ..candidate.plan.clone()
    };
    let mut next_project = candidate.project.clone();
    next_project.wiki.case_id = "cache-K2".into();
    next_project.wiki.document = "fixture-next-observation".into();
    let window = Window {
        from: 1,
        until: 100,
    };
    client
        .db
        .create_case(
            &candidate.owner,
            &CaseSpec {
                scope: next_project.wiki.clone(),
                target: next.target.clone(),
                window,
                max_source_age: 100,
            },
        )
        .unwrap();
    client
        .db
        .bind_project_case(&candidate.owner, &next_project, 10)
        .unwrap();
    client
        .db
        .grant_wiki_access(
            &caller("candidate-source"),
            &WikiGrant {
                id: "next-owner-read".into(),
                principal: "viewer".into(),
                scope: next_project.wiki.clone(),
                operation: WikiOperation::Read,
                window,
            },
        )
        .unwrap();

    let research = |now| CacheCandidateReadContext {
        session_window: Window {
            from: 10,
            until: 20,
        },
        ..candidate.research(now)
    };
    let review = |now| CacheCandidateReadContext {
        session_window: Window {
            from: 10,
            until: 20,
        },
        ..candidate.review(now)
    };
    let a = client
        .db
        .read_cache_candidate(Some(&research(10)))
        .unwrap()
        .unwrap()
        .receipt;
    let b = client
        .db
        .read_cache_candidate(Some(&review(11)))
        .unwrap()
        .unwrap()
        .receipt;
    let first = client
        .db
        .record_cache_candidate_opinion(Some(&research(12)), a.id, FORECAST)
        .unwrap()
        .unwrap();
    let second = client
        .db
        .record_cache_candidate_opinion(Some(&review(13)), b.id, REVIEW)
        .unwrap()
        .unwrap();
    let projected = |o: &CacheCandidateOpinionReceipt, id, at| CacheCandidateMlContribution {
        evidence_id: id,
        plan: candidate.plan.clone(),
        seen_basis: candidate.plan.basis.clone(),
        author: o.read.author.clone(),
        role: if o.read.role == "researcher" {
            "owner".into()
        } else {
            "advisor".into()
        },
        session_digest: o.read.session_digest,
        value: o.value,
        at_ms: at,
    };
    let binding = CacheCandidateCloseBinding {
        execution: "fixture-execution".into(),
        executor: "fixture-executor".into(),
        session_digest: Sha256::digest(b"close-session").into(),
        phone_row: CacheCandidatePhoneRow {
            offer: "a09bbf86-83ac-4c6a-b5bf-38b378e9d96e".into(),
            index: 1,
            selection: "8".repeat(64),
        },
    };
    let contributions: Vec<CacheCandidateMlContribution> =
        if let Some(payload) = ml("contribute", json!([first, second])) {
            serde_json::from_value(payload).unwrap()
        } else {
            vec![
                projected(&first, "ml-research".into(), 1_700_000_000_000),
                projected(&second, "ml-review".into(), 1_700_000_000_001),
            ]
        };
    let mut expected_ids: Vec<_> = contributions
        .iter()
        .map(|m| m.evidence_id.clone())
        .collect();
    expected_ids.sort();
    let close_stub = CacheCandidateCommittedClose {
        id: "fixture-close".into(),
        plan: candidate.plan.clone(),
        binding: binding.clone(),
        evidence_ids: expected_ids,
        closed_at_ms: 1_700_000_000_005,
    };
    let allowed = ["viewer", "advisor"];
    let next_scope = CacheCandidateHistoryContext {
        owner: &candidate.owner,
        origin_project: &candidate.project,
        next_plan: &next,
        next_project: &next_project,
        physical_id: "workspace",
        reusable_authors: &allowed,
        now: 30,
    };
    assert!(
        client
            .db
            .cache_candidate_citation_set(Some(&next_scope), Some(&close_stub))
            .unwrap()
            .is_none()
    );
    assert!(
        !client
            .db
            .confirm_cache_candidate_close(Some(&close_stub))
            .unwrap()
    );

    let ra = research(15);
    let rb = review(15);
    let selections = [
        CacheCandidateCloseSelection {
            context: &ra,
            read_id: a.id,
            ml: &contributions[0],
        },
        CacheCandidateCloseSelection {
            context: &rb,
            read_id: b.id,
            ml: &contributions[1],
        },
    ];
    let freeze = CacheCandidateClosePreparation {
        plan: &candidate.plan,
        binding: &binding,
        selections: &selections,
        now: 15,
    };
    let mut changed = contributions[1].clone();
    changed.author = "other-author".into();
    let bad_selections = [
        selections[0],
        CacheCandidateCloseSelection {
            ml: &changed,
            ..selections[1]
        },
    ];
    let bad = CacheCandidateClosePreparation {
        selections: &bad_selections,
        ..freeze
    };
    assert!(!client.db.prepare_cache_candidate_close(Some(&bad)).unwrap());
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&ra), a.id)
            .unwrap()
            .is_some()
    );
    assert!(
        client
            .db
            .prepare_cache_candidate_close(Some(&freeze))
            .unwrap()
    );
    assert!(
        client
            .db
            .prepare_cache_candidate_close(Some(&freeze))
            .unwrap()
    );
    assert!(
        client
            .db
            .cache_candidate_opinion_proof(Some(&ra), a.id)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&rb), b.id, REVIEW)
            .unwrap()
            .is_none()
    );
    assert!(client.db.read_cache_candidate(Some(&ra)).unwrap().is_none());

    let path = client
        .dir
        .path()
        .canonicalize()
        .unwrap()
        .join("team.sqlite3");
    let super::Client { dir, db, session } = client;
    drop(db);
    let mut client = super::Client {
        dir,
        db: Ledger::open_existing(&path).unwrap(),
        session,
    };
    ml(
        "rollback_close",
        json!({"plan":candidate.plan, "binding":binding}),
    );
    assert!(
        client
            .db
            .cache_candidate_citation_set(Some(&next_scope), None)
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .cache_candidate_citation_set(Some(&next_scope), Some(&close_stub))
            .unwrap()
            .is_none()
    );
    assert!(
        client
            .db
            .record_cache_candidate_opinion(Some(&rb), b.id, REVIEW)
            .unwrap()
            .is_none()
    );
    println!("interrupted close: no citation or reopening");

    let close: CacheCandidateCommittedClose = if let Some(payload) = ml(
        "commit_close",
        json!({"plan":candidate.plan, "binding":binding}),
    ) {
        serde_json::from_value(payload).unwrap()
    } else {
        close_stub
    };
    let mut wrong_row = close.clone();
    wrong_row.binding.phone_row.index += 1;
    let mut wrong_set = close.clone();
    wrong_set.evidence_ids.pop();
    let mut rewound = close.clone();
    rewound.closed_at_ms = 0;
    for mismatch in [&wrong_row, &wrong_set, &rewound] {
        assert!(
            !client
                .db
                .confirm_cache_candidate_close(Some(mismatch))
                .unwrap()
        );
    }
    assert!(
        client
            .db
            .confirm_cache_candidate_close(Some(&close))
            .unwrap()
    );
    assert!(
        client
            .db
            .confirm_cache_candidate_close(Some(&close))
            .unwrap()
    );
    let mut edited = close.clone();
    edited.id = "copied-close".into();
    assert!(
        !client
            .db
            .confirm_cache_candidate_close(Some(&edited))
            .unwrap()
    );
    assert!(
        client
            .db
            .cache_candidate_citation_set(Some(&next_scope), Some(&edited))
            .unwrap()
            .is_none()
    );

    let super::Client { dir, db, session } = client;
    drop(db);
    let mut client = super::Client {
        dir,
        db: Ledger::open_existing(&path).unwrap(),
        session,
    };
    let next_source = SourceObservation {
        document: next_project.wiki.document.clone(),
        revision: 1,
        observed_at: 21,
        effective: window,
        body: r#"{"candidate":"fixture-next"}"#.into(),
    };
    let publisher = caller("candidate-source");
    client.db.record_source(&publisher, &next_source).unwrap();
    client
        .db
        .share_project_source(
            &publisher,
            &next_project,
            MemoryKind::Shared,
            &next_source,
            22,
        )
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    let links = client
        .db
        .cache_candidate_citation_set(Some(&next_scope), Some(&close))
        .unwrap()
        .expect("the original publication and close still match");
    assert_eq!(links.len(), 2);
    assert!(
        links
            .iter()
            .any(|x| x.author == "viewer" && x.role == "researcher" && x.read_id == a.id)
    );
    assert!(
        links
            .iter()
            .any(|x| x.author == "advisor" && x.role == "reviewer" && x.read_id == b.id)
    );
    // A changed descriptive model never changes the authenticated principal.
    let catalog = |model| (next_scope.owner, model);
    let switched = CacheCandidateHistoryContext {
        owner: catalog("fixture-different-model").0,
        ..next_scope
    };
    assert_eq!(
        client
            .db
            .cache_candidate_citation_set(Some(&switched), Some(&close))
            .unwrap()
            .as_deref(),
        Some(links.as_slice())
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    let ml_next = ml("next", json!({"close":close, "citations":links}));
    if let Some(result) = ml_next {
        assert_eq!(result["experience_without_result"], 0);
    }
    let replacement = CacheCandidatePlan {
        registration: "replacement".into(),
        ..next.clone()
    };
    let cross_device = CacheCandidatePlan {
        mac: "elsewhere".into(),
        ..next.clone()
    };
    for (scope, expected) in [
        (
            CacheCandidateHistoryContext {
                next_plan: &replacement,
                ..next_scope
            },
            None,
        ),
        (
            CacheCandidateHistoryContext {
                next_plan: &cross_device,
                ..next_scope
            },
            None,
        ),
        (
            CacheCandidateHistoryContext {
                physical_id: "replacement-machine",
                ..next_scope
            },
            Some(vec![]),
        ),
        (
            CacheCandidateHistoryContext {
                reusable_authors: &[],
                ..next_scope
            },
            Some(vec![]),
        ),
    ] {
        assert_eq!(
            client
                .db
                .cache_candidate_citation_set(Some(&scope), Some(&close))
                .unwrap(),
            expected
        );
    }
    // The compatibility list keeps its original contract for both states.
    let no_authors = CacheCandidateHistoryContext {
        reusable_authors: &[],
        ..next_scope
    };
    assert!(
        client
            .db
            .cache_candidate_citations(Some(&no_authors), Some(&close))
            .unwrap()
            .is_empty()
    );
    assert!(
        client
            .db
            .cache_candidate_citations(None, Some(&close))
            .unwrap()
            .is_empty()
    );
    assert!(
        client
            .db
            .cache_candidate_citation_set(None, Some(&close))
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read(&path).unwrap(), bytes);
    client
        .db
        .revoke_wiki_access_at(&caller("candidate-source"), "candidate-reviewer", 31)
        .unwrap();
    let current = CacheCandidateHistoryContext {
        now: 32,
        ..next_scope
    };
    let after = client
        .db
        .cache_candidate_citation_set(Some(&current), Some(&close))
        .unwrap()
        .expect("one revoked contributor does not invalidate the matched close");
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].author, "viewer");
    let issuer = caller("candidate-source");
    let corrected = SourceObservation {
        document: candidate.project.wiki.document.clone(),
        revision: 3,
        observed_at: 33,
        effective: Window {
            from: 1,
            until: 100,
        },
        body: r#"{"kind":"cache-candidate","changed":true}"#.into(),
    };
    client.db.record_source(&issuer, &corrected).unwrap();
    // This public function takes &mut Ledger. Reopen with the same file after
    // testing the read-only restart and revocation paths.
    let mut db = Ledger::open_existing(&path).unwrap();
    db.correct_project_source(&issuer, &candidate.project, 2, &corrected, 33)
        .unwrap();
    let corrected_scope = CacheCandidateHistoryContext {
        now: 34,
        ..next_scope
    };
    let after_correction = fs::read(&path).unwrap();
    assert!(
        db.cache_candidate_citation_set(Some(&corrected_scope), Some(&close))
            .unwrap()
            .is_none()
    );
    assert_eq!(fs::read(&path).unwrap(), after_correction);
    assert_eq!(client.count("cache_candidate_opinions"), 2);
    assert_eq!(client.count("cache_candidate_close_seals"), 1);
    client.no_effect();
    println!(
        "matched closure survives reopen; current registration, device and each contributor's rights gate citation; approval, execution and measured results remain zero"
    );
}

use agent_collaboration_baseline::*;
use std::{path::Path, sync::Barrier, thread};
use tempfile::{TempDir, tempdir_in};

const LIVE: Window = Window {
    from: 10,
    until: 20,
};
const ABC: [u8; 32] = [
    0xba, 0x78, 0x16, 0xbf, 0x8f, 0x01, 0xcf, 0xea, 0x41, 0x41, 0x40, 0xde, 0x5d, 0xae, 0x22, 0x23,
    0xb0, 0x03, 0x61, 0xa3, 0x96, 0x17, 0x7a, 0x9c, 0xb4, 0x10, 0xff, 0x61, 0xf2, 0x00, 0x15, 0xad,
];

fn database() -> (TempDir, Ledger) {
    let dir = tempdir_in(".").unwrap();
    let ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    (dir, ledger)
}

#[test]
fn an_unversioned_ledger_is_left_untouched() {
    let dir = tempdir_in(".").unwrap();
    let path = dir.path().join("ledger.sqlite3");
    let legacy = rusqlite::Connection::open(&path).unwrap();
    legacy
        .execute_batch(
            "CREATE TABLE routes (id TEXT PRIMARY KEY); INSERT INTO routes VALUES ('old');",
        )
        .unwrap();
    drop(legacy);
    let before = std::fs::read(&path).unwrap();
    assert!(matches!(
        Ledger::open(&path),
        Err(Error::UnsupportedSchema(0))
    ));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

fn race<T: Send>(path: &Path, jobs: [impl FnOnce(Ledger) -> T + Send; 2]) -> [T; 2] {
    let ready = Barrier::new(2);
    thread::scope(|scope| {
        let workers = jobs.map(|job| {
            let ready = &ready;
            scope.spawn(move || {
                // Both opens finish before the competing operations start.
                let ledger = Ledger::open(path);
                ready.wait();
                job(ledger.unwrap())
            })
        });
        workers.map(|worker| worker.join().unwrap())
    })
}

fn caller(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn target(session: &str) -> NativeTarget {
    NativeTarget {
        device: "device-a".into(),
        provider: "fixture".into(),
        session: session.into(),
        physical_id: session.into(),
    }
}

fn route(id: &str, profile: &str, session: &str) -> FixtureRoute {
    FixtureRoute {
        id: id.into(),
        profile: profile.into(),
        target: target(session),
        access: RouteAccess::Execute,
        window: LIVE,
    }
}

fn request(id: &str, case_id: &str, session: &str) -> ClaimRequest {
    ClaimRequest {
        id: id.into(),
        case_id: case_id.into(),
        step: "review".into(),
        target: target(session),
    }
}

#[test]
fn route_selection_uses_only_live_permitted_exact_target() {
    let (_dir, mut ledger) = database();
    let alice = caller("alice");
    ledger
        .register_route(
            &alice,
            &FixtureRoute {
                access: RouteAccess::ReadOnly,
                ..route("browse", "p1", "native")
            },
        )
        .unwrap();
    ledger
        .register_route(
            &alice,
            &FixtureRoute {
                window: Window { from: 1, until: 10 },
                ..route("stale", "p1", "native")
            },
        )
        .unwrap();
    ledger
        .register_route(&caller("bob"), &route("other-agent", "p1", "native"))
        .unwrap();
    ledger
        .register_route(&alice, &route("other-session", "p1", "different"))
        .unwrap();
    ledger
        .register_route(&alice, &route("first", "p1", "native"))
        .unwrap();
    ledger
        .register_route(&alice, &route("second", "p2", "native"))
        .unwrap();
    let request = request("claim-1", "case-1", "native");
    let mismatched = ClaimRequest {
        target: NativeTarget {
            physical_id: "different-workspace".into(),
            ..request.target.clone()
        },
        ..request.clone()
    };
    assert!(matches!(
        ledger.claim(&alice, &mismatched, &["first"], 10),
        Err(Error::NoRoute)
    ));
    let denied = ["missing", "browse", "stale", "other-agent", "other-session"];
    for route_id in denied {
        assert!(matches!(
            ledger.claim(&alice, &request, &[route_id], 10),
            Err(Error::NoRoute)
        ));
    }
    assert!(matches!(
        ledger.claim(&alice, &request, &["first"], 9),
        Err(Error::NoRoute)
    ));
    assert_eq!(
        ledger
            .claim(&alice, &request, &["missing", "second", "first"], 10)
            .unwrap(),
        ClaimAttempt::Granted(ClaimReceipt {
            id: "claim-1".into(),
            route_id: "second".into(),
            profile: "p2".into(),
            state: ClaimState::Claimed,
        }),
    );
}

#[test]
fn concurrent_claims_exclude_the_same_case_step_across_targets() {
    let (dir, ledger) = database();
    ledger
        .register_route(&caller("alice"), &route("a", "p1", "native-a"))
        .unwrap();
    ledger
        .register_route(&caller("bob"), &route("b", "p2", "native-b"))
        .unwrap();
    drop(ledger);
    let results = race(
        &dir.path().join("ledger.sqlite3"),
        [("alice", "a", "native-a"), ("bob", "b", "native-b")].map(|(agent, id, session)| {
            move |mut ledger: Ledger| {
                ledger.claim(
                    &caller(agent),
                    &request(id, "same-case", session),
                    &[id],
                    11,
                )
            }
        }),
    );
    assert!(
        matches!(
            results,
            [Ok(ClaimAttempt::Granted(_)), Err(Error::CaseBusy)]
                | [Err(Error::CaseBusy), Ok(ClaimAttempt::Granted(_))]
        ),
        "{results:?}"
    );
}

#[test]
fn concurrent_claims_exclude_the_same_native_target_across_routes_and_profiles() {
    let (dir, ledger) = database();
    let requests = [("alice", "a", "p1"), ("bob", "b", "p2")].map(|(agent, id, profile)| {
        let mut route = route(id, profile, "same-native");
        route.target.physical_id = id.into();
        ledger.register_route(&caller(agent), &route).unwrap();
        (
            agent,
            ClaimRequest {
                target: route.target,
                ..request(id, id, "same-native")
            },
        )
    });
    drop(ledger);
    let results = race(
        &dir.path().join("ledger.sqlite3"),
        requests.map(|(agent, request)| {
            move |mut ledger: Ledger| {
                ledger.claim(&caller(agent), &request, &[request.id.as_str()], 11)
            }
        }),
    );
    assert!(
        matches!(
            results,
            [Ok(ClaimAttempt::Granted(_)), Err(Error::TargetBusy)]
                | [Err(Error::TargetBusy), Ok(ClaimAttempt::Granted(_))]
        ),
        "{results:?}"
    );
}

#[test]
fn distinct_sessions_and_case_steps_race_for_one_physical_workspace() {
    let (dir, ledger) = database();
    let contenders = [
        ("alice", "claim-a", "p1", "provider-a", "native-a", "review"),
        ("bob", "claim-b", "p2", "provider-b", "native-b", "deliver"),
    ]
    .map(|(agent, id, profile, provider, session, step)| {
        let mut route = route(id, profile, session);
        route.target.provider = provider.into();
        route.target.physical_id = "shared-workspace".into();
        ledger.register_route(&caller(agent), &route).unwrap();
        (
            caller(agent),
            ClaimRequest {
                target: route.target,
                step: step.into(),
                ..request(id, "same-case", session)
            },
        )
    });
    drop(ledger);
    let path = dir.path().join("ledger.sqlite3");
    let results = race(
        &path,
        contenders.each_ref().map(|(caller, request)| {
            move |mut ledger: Ledger| ledger.claim(caller, request, &[&request.id], 11)
        }),
    );
    let (winner, blocked) = match results {
        [Ok(ClaimAttempt::Granted(_)), Err(Error::PhysicalTargetBusy)] => (0, 1),
        [Err(Error::PhysicalTargetBusy), Ok(ClaimAttempt::Granted(_))] => (1, 0),
        other => panic!("expected one physical workspace claim, got {other:?}"),
    };
    let (winner, winning_request) = &contenders[winner];
    let (blocked, blocked_request) = &contenders[blocked];
    let mut ledger = Ledger::open(&path).unwrap();
    ledger.mark_unknown(winner, &winning_request.id).unwrap();
    drop(ledger);
    let mut ledger = Ledger::open(&path).unwrap();
    assert!(matches!(
        ledger.claim(blocked, blocked_request, &[&blocked_request.id], 15),
        Err(Error::PhysicalTargetBusy)
    ));
    ledger
        .reconcile_fixture(winner, &winning_request.id)
        .unwrap();
    assert!(matches!(
        ledger.claim(blocked, blocked_request, &[&blocked_request.id], 16),
        Ok(ClaimAttempt::Granted(_))
    ));
}

#[test]
fn request_replays_after_reopen_and_rejects_changed_meaning() {
    let (dir, mut ledger) = database();
    let alice = caller("alice");
    ledger
        .register_route(&alice, &route("a", "p1", "native"))
        .unwrap();
    ledger
        .register_route(
            &alice,
            &FixtureRoute {
                target: NativeTarget {
                    device: "device-b".into(),
                    ..target("native")
                },
                ..route("b", "p2", "native")
            },
        )
        .unwrap();
    let first = request("claim", "case", "native");
    let ClaimAttempt::Granted(receipt) = ledger.claim(&alice, &first, &["a"], 11).unwrap() else {
        panic!("first claim should win");
    };
    drop(ledger);
    let mut ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    assert_eq!(
        ledger.claim(&alice, &first, &["b"], 21).unwrap(),
        ClaimAttempt::Replay(receipt)
    );
    for changed in [
        ClaimRequest {
            case_id: "other".into(),
            ..first.clone()
        },
        ClaimRequest {
            step: "other".into(),
            ..first.clone()
        },
        ClaimRequest {
            target: target("other"),
            ..first.clone()
        },
        ClaimRequest {
            target: NativeTarget {
                physical_id: "other-workspace".into(),
                ..first.target.clone()
            },
            ..first.clone()
        },
    ] {
        assert!(matches!(
            ledger.claim(&alice, &changed, &[], 21),
            Err(Error::RequestConflict)
        ));
    }
    assert!(matches!(
        ledger.claim(&caller("bob"), &first, &[], 21),
        Err(Error::RequestConflict),
    ));
    let another_device = ClaimRequest {
        target: NativeTarget {
            device: "device-b".into(),
            ..target("native")
        },
        ..request("other", "other-case", "native")
    };
    assert!(matches!(
        ledger.claim(&alice, &another_device, &["b"], 11),
        Ok(ClaimAttempt::Granted(_))
    ));
}

#[test]
fn unknown_claim_keeps_case_and_native_locks_until_its_owner_reconciles() {
    let (dir, mut ledger) = database();
    let alice = caller("alice");
    let bob = caller("bob");
    ledger
        .register_route(&alice, &route("a", "p1", "native"))
        .unwrap();
    for (id, session) in [("b", "native"), ("c", "other-native")] {
        ledger
            .register_route(
                &bob,
                &FixtureRoute {
                    window: Window {
                        from: 100,
                        until: 200,
                    },
                    ..route(id, "p2", session)
                },
            )
            .unwrap();
    }
    let first = request("first", "case", "native");
    ledger.claim(&alice, &first, &["a"], 11).unwrap();
    assert!(matches!(
        ledger.reconcile_fixture(&alice, "first"),
        Err(Error::InvalidTransition)
    ));
    assert!(matches!(
        ledger.mark_unknown(&bob, "first"),
        Err(Error::ClaimUnavailable)
    ));
    assert_eq!(
        ledger.mark_unknown(&alice, "first").unwrap().state,
        ClaimState::Unknown
    );
    drop(ledger);
    let mut ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    let competing = request("compete", "other-case", "native");
    let other_target = request("other-target", "case", "other-native");
    assert!(matches!(
        ledger.claim(&bob, &competing, &["b"], 120),
        Err(Error::TargetBusy)
    ));
    assert!(matches!(
        ledger.claim(&bob, &other_target, &["c"], 120),
        Err(Error::CaseBusy)
    ));
    assert!(matches!(
        ledger.claim(&alice, &first, &[], 120),
        Ok(ClaimAttempt::Replay(ClaimReceipt {
            state: ClaimState::Unknown,
            ..
        }))
    ));
    assert!(matches!(
        ledger.reconcile_fixture(&bob, "first"),
        Err(Error::ClaimUnavailable)
    ));
    let terminal = ledger.reconcile_fixture(&alice, "first").unwrap();
    assert_eq!(terminal.state, ClaimState::FixtureReconciled);
    assert!(matches!(
        ledger.mark_unknown(&alice, "first"),
        Err(Error::InvalidTransition)
    ));
    drop(ledger);
    let mut ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    assert_eq!(
        ledger.claim(&alice, &first, &[], 121).unwrap(),
        ClaimAttempt::Replay(terminal)
    );
    assert!(matches!(
        ledger.claim(&bob, &competing, &["b"], 121),
        Ok(ClaimAttempt::Granted(_))
    ));
    assert!(matches!(
        ledger.claim(&bob, &other_target, &["c"], 121),
        Ok(ClaimAttempt::Granted(_))
    ));
}

fn wiki_scope() -> WikiScope {
    WikiScope {
        owner: "alice".into(),
        document: "handoff".into(),
        case_id: "case-1".into(),
        purpose: "review".into(),
    }
}

fn wiki_grant() -> WikiGrant {
    WikiGrant {
        id: "read".into(),
        principal: "bob".into(),
        scope: wiki_scope(),
        operation: WikiOperation::Read,
        window: LIVE,
    }
}

fn wiki_cache_grant() -> WikiGrant {
    WikiGrant {
        id: "cache".into(),
        operation: WikiOperation::Cache,
        ..wiki_grant()
    }
}

#[test]
fn wiki_access_requires_exact_identity_wiki_document_case_purpose_operation_and_time() {
    let (_dir, ledger) = database();
    let scope = wiki_scope();
    let alice = caller("alice");
    let bob = caller("bob");
    ledger
        .publish_wiki_page(&alice, "handoff", 1, 8, "Alice version")
        .unwrap();
    ledger
        .publish_wiki_page(&alice, "other", 1, 8, "Other document")
        .unwrap();
    ledger
        .publish_wiki_page(&caller("carol"), "handoff", 1, 8, "Carol version")
        .unwrap();
    let grant = wiki_grant();
    assert!(matches!(
        ledger.grant_wiki_access(&bob, &grant),
        Err(Error::WikiDenied)
    ));
    ledger.grant_wiki_access(&alice, &grant).unwrap();
    for (who, query, op, now) in [
        (caller("carol"), scope.clone(), WikiOperation::Read, 11),
        (
            bob.clone(),
            WikiScope {
                owner: "carol".into(),
                ..scope.clone()
            },
            WikiOperation::Read,
            11,
        ),
        (
            bob.clone(),
            WikiScope {
                document: "other".into(),
                ..scope.clone()
            },
            WikiOperation::Read,
            11,
        ),
        (
            bob.clone(),
            WikiScope {
                case_id: "case-2".into(),
                ..scope.clone()
            },
            WikiOperation::Read,
            11,
        ),
        (
            bob.clone(),
            WikiScope {
                purpose: "export".into(),
                ..scope.clone()
            },
            WikiOperation::Read,
            11,
        ),
        (bob.clone(), scope.clone(), WikiOperation::Write, 11),
        (bob.clone(), scope.clone(), WikiOperation::Read, 9),
        (bob.clone(), scope.clone(), WikiOperation::Read, 20),
    ] {
        assert!(matches!(
            ledger.read_wiki(&who, &query, op, now),
            Err(Error::WikiDenied)
        ));
    }
    assert_eq!(
        ledger
            .read_wiki(&bob, &scope, WikiOperation::Read, 10)
            .unwrap(),
        WikiEvidence {
            scope: scope.clone(),
            version: 1,
            recorded_at: 8,
            body: "Alice version".into()
        },
    );
    assert!(matches!(
        ledger.revoke_wiki_access(&bob, "read"),
        Err(Error::WikiDenied)
    ));
    ledger.revoke_wiki_access(&alice, "read").unwrap();
    ledger
        .grant_wiki_access(
            &alice,
            &WikiGrant {
                id: "write".into(),
                operation: WikiOperation::Write,
                ..grant
            },
        )
        .unwrap();
    assert!(matches!(
        ledger.read_wiki(&bob, &scope, WikiOperation::Read, 11),
        Err(Error::WikiDenied)
    ));
    assert!(matches!(
        ledger.read_wiki(&bob, &scope, WikiOperation::Write, 11),
        Err(Error::WikiDenied)
    ));
}

#[test]
fn wiki_ingestion_persists_evidence_without_writing_either_agents_pages() {
    let (dir, mut ledger) = database();
    let (alice, bob) = (caller("alice"), caller("bob"));
    let scope = wiki_scope();
    ledger
        .publish_wiki_page(&alice, "handoff", 1, 8, "Alice version")
        .unwrap();
    ledger
        .publish_wiki_page(&alice, "handoff", 2, 9, "Latest Alice version")
        .unwrap();
    ledger
        .publish_wiki_page(&bob, "handoff", 1, 8, "Bob version")
        .unwrap();
    ledger.grant_wiki_access(&alice, &wiki_grant()).unwrap();
    assert_eq!(
        ledger
            .read_wiki(&bob, &scope, WikiOperation::Read, 11)
            .unwrap()
            .version,
        2
    );
    assert!(matches!(
        ledger.ingest_wiki(&bob, &scope, 11),
        Err(Error::WikiDenied)
    ));
    assert!(matches!(
        ledger.local_evidence(&bob, &scope, 11),
        Err(Error::WikiDenied)
    ));
    ledger
        .grant_wiki_access(&alice, &wiki_cache_grant())
        .unwrap();
    assert!(matches!(
        ledger.ingest_wiki(&bob, &scope, 20),
        Err(Error::WikiDenied)
    ));
    let expected = WikiEvidence {
        scope: scope.clone(),
        version: 2,
        recorded_at: 9,
        body: "Latest Alice version".into(),
    };
    assert_eq!(ledger.ingest_wiki(&bob, &scope, 11).unwrap(), expected);
    assert_eq!(ledger.ingest_wiki(&bob, &scope, 12).unwrap(), expected);
    assert_eq!(
        ledger
            .read_wiki(&bob, &scope, WikiOperation::Read, 12)
            .unwrap(),
        expected
    );
    let bob_scope = WikiScope {
        owner: "bob".into(),
        ..scope.clone()
    };
    ledger
        .grant_wiki_access(
            &bob,
            &WikiGrant {
                id: "bob-share".into(),
                principal: "alice".into(),
                scope: bob_scope.clone(),
                ..wiki_grant()
            },
        )
        .unwrap();
    drop(ledger);
    let mut ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    assert_eq!(
        ledger.local_evidence(&bob, &scope, 12).unwrap(),
        vec![expected]
    );
    for grant in [wiki_grant(), wiki_cache_grant()] {
        ledger
            .grant_wiki_access(
                &alice,
                &WikiGrant {
                    id: format!("carol-{}", grant.id),
                    principal: "carol".into(),
                    ..grant
                },
            )
            .unwrap();
    }
    assert!(
        ledger
            .local_evidence(&caller("carol"), &scope, 12)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        ledger
            .read_wiki(&alice, &bob_scope, WikiOperation::Read, 12)
            .unwrap()
            .body,
        "Bob version"
    );
    for (id, wrong) in [
        (
            "other-case",
            WikiScope {
                case_id: "case-2".into(),
                ..scope.clone()
            },
        ),
        (
            "other-purpose",
            WikiScope {
                purpose: "export".into(),
                ..scope.clone()
            },
        ),
    ] {
        assert!(matches!(
            ledger.local_evidence(&bob, &wrong, 12),
            Err(Error::WikiDenied)
        ));
        assert!(matches!(
            ledger.ingest_wiki(&bob, &wrong, 12),
            Err(Error::WikiDenied)
        ));
        for grant in [wiki_grant(), wiki_cache_grant()] {
            ledger
                .grant_wiki_access(
                    &alice,
                    &WikiGrant {
                        id: format!("{id}-{}", grant.id),
                        scope: wrong.clone(),
                        ..grant
                    },
                )
                .unwrap();
        }
        assert!(ledger.local_evidence(&bob, &wrong, 12).unwrap().is_empty());
    }
}

#[test]
fn cached_evidence_delivery_requires_both_unexpired_unrevoked_grants() {
    for (required, other) in [
        (wiki_grant(), wiki_cache_grant()),
        (wiki_cache_grant(), wiki_grant()),
    ] {
        for revoke in [false, true] {
            let (_dir, mut ledger) = database();
            let (alice, bob) = (caller("alice"), caller("bob"));
            let scope = wiki_scope();
            ledger
                .publish_wiki_page(&alice, "handoff", 1, 9, "fixture evidence")
                .unwrap();
            ledger.grant_wiki_access(&alice, &required).unwrap();
            ledger
                .grant_wiki_access(
                    &alice,
                    &WikiGrant {
                        window: Window {
                            from: 10,
                            until: 30,
                        },
                        ..other.clone()
                    },
                )
                .unwrap();
            let snapshot = ledger.ingest_wiki(&bob, &scope, 11).unwrap();
            assert_eq!(
                ledger.local_evidence(&bob, &scope, 11).unwrap(),
                vec![snapshot]
            );
            let now = if revoke {
                ledger.revoke_wiki_access(&alice, &required.id).unwrap();
                12
            } else {
                20
            };
            assert!(matches!(
                ledger.local_evidence(&bob, &scope, now),
                Err(Error::WikiDenied)
            ));
            assert!(matches!(
                ledger.ingest_wiki(&bob, &scope, now),
                Err(Error::WikiDenied)
            ));
            assert_eq!(
                ledger
                    .read_wiki(&bob, &scope, WikiOperation::Read, now)
                    .is_ok(),
                required.operation == WikiOperation::Cache
            );
        }
    }
}

fn artifact() -> ArtifactSpec {
    ArtifactSpec {
        item: "inert".into(),
        version: 1,
        digest: ABC,
        destination: Destination {
            device: "device-a".into(),
            profile: "profile-a".into(),
        },
    }
}

fn approval() -> Approval {
    Approval {
        id: "approval-1".into(),
        artifact: artifact(),
        window: LIVE,
        epoch: 1,
    }
}

fn prepare(ledger: &mut Ledger) {
    ledger
        .set_artifact_epoch(&artifact().destination, 1)
        .unwrap();
    ledger.prepare_artifact(&artifact(), b"abc").unwrap();
    ledger.approve_artifact(&approval()).unwrap();
}

#[test]
fn artifact_gate_checks_actual_payload_and_every_binding_even_on_replay() {
    let (dir, mut ledger) = database();
    let spec = artifact();
    assert!(matches!(
        ledger.approve_artifact(&approval()),
        Err(Error::ArtifactMismatch)
    ));
    assert!(matches!(
        ledger.prepare_artifact(&spec, b"abd"),
        Err(Error::DigestMismatch)
    ));
    prepare(&mut ledger);
    let altered = [
        ArtifactSpec {
            item: "other".into(),
            ..spec.clone()
        },
        ArtifactSpec {
            version: 2,
            ..spec.clone()
        },
        ArtifactSpec {
            destination: Destination {
                device: "device-b".into(),
                ..spec.destination.clone()
            },
            ..spec.clone()
        },
        ArtifactSpec {
            destination: Destination {
                profile: "profile-b".into(),
                ..spec.destination.clone()
            },
            ..spec.clone()
        },
    ];
    let wrong_digest = ArtifactSpec {
        digest: [0; 32],
        ..spec.clone()
    };
    for after_first in [false, true] {
        for changed in &altered {
            assert!(matches!(
                ledger.apply_artifact("approval-1", changed, b"abc", 11),
                Err(Error::ArtifactMismatch),
            ));
        }
        assert!(matches!(
            ledger.apply_artifact("approval-1", &wrong_digest, b"abc", 11),
            Err(Error::DigestMismatch),
        ));
        assert!(matches!(
            ledger.apply_artifact("approval-1", &spec, b"abd", 11),
            Err(Error::DigestMismatch),
        ));
        if !after_first {
            assert_eq!(ledger.artifact_effect_count().unwrap(), 0);
            assert_eq!(
                ledger
                    .apply_artifact("approval-1", &spec, b"abc", 11)
                    .unwrap(),
                ApplyOutcome::Applied(ArtifactReceipt {
                    approval_id: "approval-1".into(),
                    applied_at: 11
                })
            );
        }
    }
    drop(ledger);
    let mut ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    assert_eq!(
        ledger
            .installed_payload("inert", 1, &spec.destination)
            .unwrap()
            .as_deref(),
        Some(b"abc".as_slice())
    );
    assert_eq!(ledger.artifact_effect_count().unwrap(), 1);
    assert_eq!(
        ledger
            .apply_artifact("approval-1", &spec, b"abc", 20)
            .unwrap(),
        ApplyOutcome::Replay(ArtifactReceipt {
            approval_id: "approval-1".into(),
            applied_at: 11
        })
    );
}

#[test]
fn artifact_first_application_rejects_early_expired_revoked_and_stale_approvals() {
    let (_dir, mut ledger) = database();
    prepare(&mut ledger);
    let spec = artifact();
    for now in [9, 20] {
        assert!(matches!(
            ledger.apply_artifact("approval-1", &spec, b"abc", now),
            Err(Error::ApprovalInactive)
        ));
    }
    ledger.revoke_artifact_approval("approval-1").unwrap();
    assert!(matches!(
        ledger.apply_artifact("approval-1", &spec, b"abc", 12),
        Err(Error::ApprovalInactive)
    ));
    ledger
        .approve_artifact(&Approval {
            id: "stale".into(),
            ..approval()
        })
        .unwrap();
    ledger.set_artifact_epoch(&spec.destination, 2).unwrap();
    assert!(matches!(
        ledger.apply_artifact("stale", &spec, b"abc", 12),
        Err(Error::ApprovalInactive)
    ));
    assert!(matches!(
        ledger.set_artifact_epoch(&spec.destination, 1),
        Err(Error::EpochRegression)
    ));
    assert_eq!(ledger.artifact_effect_count().unwrap(), 0);
    ledger
        .approve_artifact(&Approval {
            id: "current".into(),
            epoch: 2,
            ..approval()
        })
        .unwrap();
    assert!(matches!(
        ledger.apply_artifact("current", &spec, b"abc", 10),
        Ok(ApplyOutcome::Applied(_))
    ));
    ledger.revoke_artifact_approval("current").unwrap();
    ledger.set_artifact_epoch(&spec.destination, 3).unwrap();
    assert!(matches!(
        ledger.apply_artifact("current", &spec, b"abc", 21),
        Ok(ApplyOutcome::Replay(_))
    ));
}

#[test]
fn concurrent_artifact_application_inserts_exactly_one_effect() {
    let (dir, mut ledger) = database();
    prepare(&mut ledger);
    ledger
        .approve_artifact(&Approval {
            id: "other-approval".into(),
            ..approval()
        })
        .unwrap();
    drop(ledger);
    let path = dir.path().join("ledger.sqlite3");
    let apply = |mut ledger: Ledger| ledger.apply_artifact("approval-1", &artifact(), b"abc", 11);
    let results = race(&path, [apply, apply]);
    match results {
        [Ok(ApplyOutcome::Applied(a)), Ok(ApplyOutcome::Replay(b))]
        | [Ok(ApplyOutcome::Replay(b)), Ok(ApplyOutcome::Applied(a))] => assert_eq!(a, b),
        other => panic!("expected one initial effect and one replay, got {other:?}"),
    }
    let mut ledger = Ledger::open(&path).unwrap();
    assert!(matches!(
        ledger.apply_artifact("other-approval", &artifact(), b"abc", 12),
        Err(Error::ArtifactAlreadyInstalled)
    ));
    assert_eq!(ledger.artifact_effect_count().unwrap(), 1);
    assert_eq!(
        ledger
            .installed_payload("inert", 1, &artifact().destination)
            .unwrap()
            .as_deref(),
        Some(b"abc".as_slice())
    );
}

#[test]
fn the_same_artifact_version_requires_a_separate_approval_for_each_profile() {
    let (dir, mut ledger) = database();
    prepare(&mut ledger);
    let first = artifact();
    let second = ArtifactSpec {
        destination: Destination {
            profile: "profile-b".into(),
            ..first.destination.clone()
        },
        ..first.clone()
    };
    assert!(matches!(
        ledger.apply_artifact("approval-1", &first, b"abc", 11),
        Ok(ApplyOutcome::Applied(_))
    ));
    ledger.set_artifact_epoch(&second.destination, 1).unwrap();
    ledger.prepare_artifact(&second, b"abc").unwrap();
    assert!(matches!(
        ledger.apply_artifact("approval-1", &second, b"abc", 11),
        Err(Error::ArtifactMismatch)
    ));
    assert_eq!(ledger.artifact_effect_count().unwrap(), 1);
    assert_eq!(
        ledger
            .installed_payload("inert", 1, &second.destination)
            .unwrap(),
        None
    );
    ledger
        .approve_artifact(&Approval {
            id: "approval-2".into(),
            artifact: second.clone(),
            ..approval()
        })
        .unwrap();
    let ApplyOutcome::Applied(second_receipt) = ledger
        .apply_artifact("approval-2", &second, b"abc", 12)
        .unwrap()
    else {
        panic!("the second profile should receive an independent effect");
    };
    drop(ledger);
    let mut ledger = Ledger::open(dir.path().join("ledger.sqlite3")).unwrap();
    assert_eq!(
        ledger
            .apply_artifact("approval-2", &second, b"abc", 20)
            .unwrap(),
        ApplyOutcome::Replay(second_receipt)
    );
    assert!(matches!(
        ledger.apply_artifact("approval-2", &first, b"abc", 13),
        Err(Error::ArtifactMismatch)
    ));
    assert_eq!(ledger.artifact_effect_count().unwrap(), 2);
    for destination in [first.destination, second.destination] {
        assert_eq!(
            ledger
                .installed_payload("inert", 1, &destination)
                .unwrap()
                .as_deref(),
            Some(b"abc".as_slice())
        );
    }
}

#[test]
fn a_prepared_artifact_version_keeps_the_same_bytes_across_destinations() {
    let (_dir, mut ledger) = database();
    prepare(&mut ledger);
    let first = artifact();
    let second = ArtifactSpec {
        digest: sha256(b"abd"),
        destination: Destination {
            profile: "profile-b".into(),
            ..first.destination.clone()
        },
        ..first
    };
    assert!(matches!(
        ledger.prepare_artifact(&second, b"abd"),
        Err(Error::ArtifactMismatch)
    ));
}

#[test]
fn sqlite_failure_cannot_consume_approval_without_an_effect() {
    let (dir, mut ledger) = database();
    prepare(&mut ledger);
    let raw = rusqlite::Connection::open(dir.path().join("ledger.sqlite3")).unwrap();
    raw.execute_batch(
        "CREATE TRIGGER reject_effect BEFORE INSERT ON artifact_effects
         BEGIN SELECT RAISE(ABORT, 'fixture failure'); END;",
    )
    .unwrap();
    assert!(matches!(
        ledger.apply_artifact("approval-1", &artifact(), b"abc", 11),
        Err(Error::Sqlite(_))
    ));
    assert_eq!(ledger.artifact_effect_count().unwrap(), 0);
    raw.execute_batch("DROP TRIGGER reject_effect").unwrap();
    assert!(matches!(
        ledger.apply_artifact("approval-1", &artifact(), b"abc", 12),
        Ok(ApplyOutcome::Applied(_))
    ));
    assert_eq!(ledger.artifact_effect_count().unwrap(), 1);
}

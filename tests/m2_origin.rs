use agent_collaboration_baseline::*;
use ed25519_dalek::{Signer, SigningKey};
use std::{cell::Cell, path::PathBuf};
use tempfile::{TempDir, tempdir};

const CASE: &str = "fixture-case";
const EXECUTION: &str = "fixture-execution";
const BEFORE: &[u8] = b"fixture baseline";
const AFTER: &[u8] = b"fixture baseline\nnew line";
const WINDOW: Window = Window {
    from: 10,
    until: 100,
};

struct Pilot {
    _directory: TempDir,
    path: PathBuf,
    manifest: M2Anchor,
    connection: M2Connection,
    keys: [SigningKey; 4],
    public: M2RoleKeys,
    pin: [u8; 32],
}

fn actor(name: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(name)
}

fn envelope<T: serde::Serialize>(domain: &str, value: &T, key: &SigningKey) -> M2Envelope {
    let payload = serde_json::to_vec(value).unwrap();
    let signature = key
        .sign(&m2_signature_message(domain, &payload))
        .to_bytes()
        .to_vec();
    M2Envelope { payload, signature }
}

impl Pilot {
    fn new() -> Self {
        let directory = tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let path = root.join("origin.sqlite3");
        let checkout = root.join("receiver-worktree");
        let native = NativeTarget {
            device: "fixture-receiver-mac".into(),
            provider: "orca".into(),
            session: "fixture-receiver-session".into(),
            physical_id: "fixture-physical-worktree".into(),
        };
        let target_id = "fixture-readme";
        let connection = M2Connection {
            origin_device: "fixture-origin-mac".into(),
            receiver_device: native.device.clone(),
            pairing: "fixture-orca-pairing".into(),
            route_id: "fixture-native-route".into(),
            origin_conversation: "fixture-origin-conversation".into(),
        };
        let mut ledger = Ledger::open(&path).unwrap();
        let owner = actor("fixture-owner");
        let executor = actor("fixture-executor");
        let scope = WikiScope {
            owner: "fixture-source".into(),
            document: "fixture-schedule".into(),
            case_id: CASE.into(),
            purpose: "m2-readme".into(),
        };
        ledger
            .create_case(
                &owner,
                &CaseSpec {
                    scope: scope.clone(),
                    target: target_id.into(),
                    window: WINDOW,
                    max_source_age: 80,
                },
            )
            .unwrap();
        ledger
            .grant_wiki_access(
                &actor("fixture-source"),
                &WikiGrant {
                    id: "fixture-source-read".into(),
                    principal: "fixture-owner".into(),
                    scope: scope.clone(),
                    operation: WikiOperation::Read,
                    window: WINDOW,
                },
            )
            .unwrap();
        ledger
            .record_source(
                &actor("fixture-source"),
                &SourceObservation {
                    document: scope.document,
                    revision: 1,
                    observed_at: 10,
                    effective: WINDOW,
                    body: "approved note".into(),
                },
            )
            .unwrap();
        ledger
            .create_execution_budget(
                &owner,
                &ExecutionBudget {
                    id: "fixture-zero-budget".into(),
                    limit: 0,
                    accountant: "fixture-accountant".into(),
                },
            )
            .unwrap();
        ledger
            .create_role(
                &owner,
                &RoleSpec {
                    id: "fixture-role".into(),
                    purpose: "m2-readme".into(),
                    target_id: target_id.into(),
                    device: native.device.clone(),
                    physical_id: native.physical_id.clone(),
                    budget_id: "fixture-zero-budget".into(),
                },
            )
            .unwrap();
        let authority = ledger
            .appoint(
                &owner,
                &AppointmentSpec {
                    id: "fixture-appointment".into(),
                    role_id: "fixture-role".into(),
                    principal: "fixture-executor".into(),
                    connector: "fixture-connector".into(),
                    window: WINDOW,
                },
                10,
            )
            .unwrap();
        ledger
            .grant_appointment_start(
                &owner,
                &authority.appointment_id,
                &CaseStartGrant {
                    id: "fixture-grant".into(),
                    case_id: CASE.into(),
                    principal: "fixture-executor".into(),
                    window: WINDOW,
                },
                11,
            )
            .unwrap();

        ledger
            .register_route(
                &executor,
                &FixtureRoute {
                    id: connection.route_id.clone(),
                    profile: "fixture-profile".into(),
                    target: native.clone(),
                    access: RouteAccess::Execute,
                    window: WINDOW,
                },
            )
            .unwrap();
        ledger
            .approve_execution(
                &owner,
                &CaseApproval {
                    id: "fixture-approval".into(),
                    case_id: CASE.into(),
                    grant_id: "fixture-grant".into(),
                    source: SourceVersion {
                        revision: 1,
                        digest: sha256(b"approved note"),
                    },
                    target: TargetSnapshot {
                        id: target_id.into(),
                        digest: sha256(BEFORE),
                    },
                },
                &ExecutionPlan {
                    native_target: native.clone(),
                    budget_id: "fixture-zero-budget".into(),
                    max_units: 0,
                    observer: "fixture-observer".into(),
                    effect_digest: sha256(AFTER),
                },
                11,
            )
            .unwrap();

        let keys = std::array::from_fn(|_| {
            let mut bytes = [0; 32];
            getrandom::fill(&mut bytes).unwrap();
            SigningKey::from_bytes(&bytes)
        });
        let public = M2RoleKeys {
            owner: keys[0].verifying_key().to_bytes(),
            executor: keys[1].verifying_key().to_bytes(),
            observer: keys[2].verifying_key().to_bytes(),
            successor: keys[3].verifying_key().to_bytes(),
        };
        let pin = m2_role_keys_pin(&public);
        let manifest = M2Anchor {
            connection: connection.clone(),
            actors: M2Actors {
                owner: "fixture-owner".into(),
                executor: "fixture-executor".into(),
                observer: "fixture-observer".into(),
                successor: "fixture-successor".into(),
            },
            execution: ExecutionRequest {
                id: EXECUTION.into(),
                case_id: CASE.into(),
                approval_id: "fixture-approval".into(),
                native_target: native,
            },
            checkout: M2Checkout {
                canonical_worktree: checkout,
                baseline_head: "a".repeat(40),
                relative_file: "README.md".into(),
                operation: M2Operation::AppendReadme,
                target_id: target_id.into(),
                before_digest: sha256(BEFORE),
                after_digest: sha256(AFTER),
                append_digest: sha256(b"\nnew line"),
            },
            origin_journal: path.clone(),
            receiver_journal: root.join("receiver.sqlite3"),
            authority,
            lease: WINDOW,
            handoff_digest: sha256(b"approved fixture excerpt"),
        };
        Self {
            _directory: directory,
            path,
            manifest,
            connection,
            keys,
            public,
            pin,
        }
    }

    fn ledger(&self) -> Ledger {
        Ledger::open(&self.path).unwrap()
    }

    fn verify(
        &self,
        anchor: &M2Anchor,
        signatures_from: [usize; 4],
        public: &M2RoleKeys,
        pin: [u8; 32],
    ) -> Result<VerifiedM2Anchor, Error> {
        let payload = serde_json::to_vec(anchor).unwrap();
        let message = m2_signature_message(M2_ANCHOR_DOMAIN, &payload);
        let signed =
            signatures_from.map(|index| self.keys[index].sign(&message).to_bytes().to_vec());
        VerifiedM2Anchor::verify(&payload, public, pin, &signed)
    }

    fn anchor(&self) -> VerifiedM2Anchor {
        self.verify(&self.manifest, [0, 1, 2, 3], &self.public, self.pin)
            .unwrap()
    }

    fn checkout(&self) -> M2ObservedCheckout {
        M2ObservedCheckout {
            canonical_worktree: self.manifest.checkout.canonical_worktree.clone(),
            baseline_head: self.manifest.checkout.baseline_head.clone(),
            digest: sha256(BEFORE),
        }
    }

    fn signed_preparation(
        &self,
        anchor: &VerifiedM2Anchor,
        observed: M2ObservedCheckout,
    ) -> (M2Envelope, M2Envelope) {
        let preparation = envelope(
            M2_PREPARATION_DOMAIN,
            &M2Preparation {
                anchor_digest: anchor.digest(),
                receiver_nonce: [9; 32],
                receiver_journal: self.manifest.receiver_journal.clone(),
                checkout: observed,
                prepared_at: 12,
            },
            &self.keys[1],
        );
        let baseline = envelope(
            M2_BASELINE_DOMAIN,
            &M2BaselineProof {
                anchor_digest: anchor.digest(),
                preparation_digest: preparation.digest(),
                checkout: self.checkout(),
                observed_at: 13,
            },
            &self.keys[2],
        );
        (preparation, baseline)
    }

    fn prepare(&self, anchor: &VerifiedM2Anchor) -> M2Envelope {
        let (preparation, baseline) = self.signed_preparation(anchor, self.checkout());
        self.ledger()
            .prepare_m2_origin(anchor, &self.connection, &preparation, &baseline, || Ok(14))
            .unwrap();
        preparation
    }

    fn request(&self, anchor: &VerifiedM2Anchor, preparation: &M2Envelope) -> M2StartRequest {
        M2StartRequest {
            anchor_digest: anchor.digest(),
            preparation_digest: preparation.digest(),
            request_id: [3; 32],
            epoch: self.manifest.authority.epoch,
            issued_at: 15,
            expires_at: 30,
            checkout: self.checkout(),
        }
    }

    fn sign_request(&self, request: &M2StartRequest) -> M2Envelope {
        envelope(M2_REQUEST_DOMAIN, request, &self.keys[1])
    }

    fn no_start(&self) {
        assert!(
            self.ledger()
                .execution_status(&actor("fixture-owner"), EXECUTION)
                .unwrap()
                .start
                .is_none()
        );
    }
}

#[test]
fn anchor_requires_four_distinct_pinned_roles_and_a_bounded_two_mac_readme_scope() {
    let pilot = Pilot::new();
    assert!(
        pilot
            .verify(&pilot.manifest, [0, 1, 2, 3], &pilot.public, [0; 32])
            .is_err()
    );
    assert!(
        pilot
            .verify(&pilot.manifest, [0, 2, 1, 3], &pilot.public, pilot.pin)
            .is_err()
    );
    let mut duplicate = pilot.public.clone();
    duplicate.successor = duplicate.observer;
    assert!(
        pilot
            .verify(
                &pilot.manifest,
                [0, 1, 2, 2],
                &duplicate,
                m2_role_keys_pin(&duplicate)
            )
            .is_err()
    );

    let mut invalid = pilot.manifest.clone();
    invalid.actors.successor = invalid.actors.executor.clone();
    assert!(
        pilot
            .verify(&invalid, [0, 1, 2, 3], &pilot.public, pilot.pin)
            .is_err()
    );
    let mut invalid = pilot.manifest.clone();
    invalid.connection.origin_device = invalid.connection.receiver_device.clone();
    assert!(
        pilot
            .verify(&invalid, [0, 1, 2, 3], &pilot.public, pilot.pin)
            .is_err()
    );
    let mut invalid = pilot.manifest.clone();
    invalid.checkout.relative_file = "../README.md".into();
    assert!(
        pilot
            .verify(&invalid, [0, 1, 2, 3], &pilot.public, pilot.pin)
            .is_err()
    );
    let mut invalid = pilot.manifest.clone();
    invalid.lease.until = invalid.lease.from + 3601;
    assert!(
        pilot
            .verify(&invalid, [0, 1, 2, 3], &pilot.public, pilot.pin)
            .is_err()
    );
    let mut invalid = pilot.manifest.clone();
    invalid.receiver_journal = invalid.checkout.canonical_worktree.join("inside.sqlite3");
    assert!(
        pilot
            .verify(&invalid, [0, 1, 2, 3], &pilot.public, pilot.pin)
            .is_err()
    );
    pilot.anchor();
}

#[test]
fn origin_rejects_other_connections_journals_and_unconfirmed_preparations() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let (preparation, baseline) = pilot.signed_preparation(&anchor, pilot.checkout());
    let mut connection = pilot.connection.clone();
    connection.pairing = "different-pairing".into();
    assert!(
        pilot
            .ledger()
            .prepare_m2_origin(&anchor, &connection, &preparation, &baseline, || Ok(14))
            .is_err()
    );

    let mut receiver_journal = Ledger::open(&pilot.manifest.receiver_journal).unwrap();
    assert!(
        receiver_journal
            .prepare_m2_origin(&anchor, &pilot.connection, &preparation, &baseline, || Ok(
                14
            ))
            .is_err()
    );

    let mut wrong_target = pilot.checkout();
    wrong_target.baseline_head = "b".repeat(40);
    let (wrong, independently_signed) = pilot.signed_preparation(&anchor, wrong_target);
    assert!(
        pilot
            .ledger()
            .prepare_m2_origin(
                &anchor,
                &pilot.connection,
                &wrong,
                &independently_signed,
                || Ok(14)
            )
            .is_err()
    );
    let mut bad_signature = baseline.clone();
    bad_signature.signature[0] ^= 1;
    assert!(
        pilot
            .ledger()
            .prepare_m2_origin(
                &anchor,
                &pilot.connection,
                &preparation,
                &bad_signature,
                || Ok(14)
            )
            .is_err()
    );

    assert!(
        pilot
            .ledger()
            .execution_status(&actor("fixture-owner"), EXECUTION)
            .is_err()
    );
    pilot
        .ledger()
        .prepare_m2_origin(&anchor, &pilot.connection, &preparation, &baseline, || {
            Ok(14)
        })
        .unwrap();
}

#[test]
fn enrolled_preparation_rejects_unsigned_wrong_binding_stale_and_expired_starts() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let preparation = pilot.prepare(&anchor);
    let request = pilot.request(&anchor, &preparation);
    let mut ledger = pilot.ledger();
    assert!(
        ledger
            .pending_executions(&actor("fixture-executor"))
            .unwrap()
            .is_empty()
    );
    assert!(
        ledger
            .consume_execution_start(
                &actor("fixture-executor"),
                &pilot.manifest.execution,
                &TargetSnapshot {
                    id: "fixture-readme".into(),
                    digest: sha256(BEFORE)
                },
                16
            )
            .is_err()
    );
    let wrong_signer = envelope(M2_REQUEST_DOMAIN, &request, &pilot.keys[2]);
    assert!(
        ledger
            .issue_fixture_start(&pilot, &anchor, &wrong_signer, &pilot.keys[0], || Ok(16))
            .is_err()
    );
    let signed = pilot.sign_request(&request);
    assert!(
        ledger
            .issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[1], || Ok(16))
            .is_err()
    );
    for altered in [
        M2StartRequest {
            anchor_digest: [0; 32],
            ..request.clone()
        },
        M2StartRequest {
            preparation_digest: [0; 32],
            ..request.clone()
        },
        M2StartRequest {
            request_id: [0; 32],
            ..request.clone()
        },
        M2StartRequest {
            epoch: request.epoch + 1,
            ..request.clone()
        },
        M2StartRequest {
            expires_at: request.issued_at + 31,
            ..request.clone()
        },
        M2StartRequest {
            checkout: M2ObservedCheckout {
                digest: sha256(b"changed"),
                ..pilot.checkout()
            },
            ..request.clone()
        },
    ] {
        assert!(
            ledger
                .issue_fixture_start(
                    &pilot,
                    &anchor,
                    &pilot.sign_request(&altered),
                    &pilot.keys[0],
                    || Ok(16)
                )
                .is_err()
        );
    }
    assert!(
        ledger
            .issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[0], || Ok(14))
            .is_err()
    );
    assert!(
        ledger
            .issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[0], || Ok(30))
            .is_err()
    );
    pilot.no_start();
    ledger
        .fence_appointment(
            &actor("fixture-owner"),
            "fixture-appointment",
            AppointmentFence::Offboard,
            16,
        )
        .unwrap();
    assert!(matches!(
        ledger.issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[0], || Ok(17)),
        Ok(M2StartAttempt::Revoked {
            issued_start_digest: None,
            ..
        })
    ));
    pilot.no_start();
}

#[test]
fn cancelling_an_m2_preparation_cannot_reopen_its_approval_through_the_unsigned_path() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    pilot.prepare(&anchor);
    let mut ledger = pilot.ledger();
    let original = &pilot.manifest.execution;
    ledger
        .cancel_prepared_execution(&actor("fixture-owner"), &original.id, 16)
        .unwrap();
    let replacement = ExecutionRequest {
        id: "fixture-unsigned-replacement".into(),
        ..original.clone()
    };
    assert!(matches!(
        ledger.prepare_execution(
            &actor("fixture-executor"),
            &replacement,
            &TargetSnapshot {
                id: "fixture-readme".into(),
                digest: sha256(BEFORE),
            },
            &[&pilot.connection.route_id],
            17,
        ),
        Err(Error::M2SignedStartRequired)
    ));
    pilot.no_start();
}

#[test]
fn original_receipt_recovers_across_restart_and_request_id_cannot_change_intent() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let preparation = pilot.prepare(&anchor);
    let request = pilot.request(&anchor, &preparation);
    let signed = pilot.sign_request(&request);
    let M2StartAttempt::Issued(bytes) = pilot
        .ledger()
        .issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[0], || Ok(16))
        .unwrap()
    else {
        panic!("expected first start");
    };
    let envelope: M2Envelope = serde_json::from_slice(&bytes).unwrap();
    let receipt: M2StartReceipt = serde_json::from_slice(&envelope.payload).unwrap();
    assert_eq!(receipt.anchor_digest, anchor.digest());
    assert_eq!(receipt.signer_pin, pilot.pin);
    assert_eq!(receipt.preparation_digest, preparation.digest());
    assert_eq!(receipt.request_digest, signed.digest());
    assert_eq!(receipt.expires_at, 30);
    assert_eq!(receipt.execution_id, EXECUTION);

    let mut reopened = pilot.ledger();
    assert_eq!(
        reopened
            .recover_m2_start(&anchor, &pilot.connection, &signed)
            .unwrap(),
        bytes
    );
    assert!(matches!(
        reopened.issue_fixture_start(
            &pilot,
            &anchor,
            &pilot.sign_request(&M2StartRequest {
                expires_at: 31,
                ..request.clone()
            }),
            &pilot.keys[0],
            || Ok(17)
        ),
        Err(Error::M2RequestConflict)
    ));
    assert!(
        reopened
            .issue_fixture_start(
                &pilot,
                &anchor,
                &pilot.sign_request(&M2StartRequest {
                    request_id: [4; 32],
                    ..request
                }),
                &pilot.keys[0],
                || Ok(17)
            )
            .is_err()
    );
    assert_eq!(
        reopened
            .issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[0], || Ok(100))
            .unwrap(),
        M2StartAttempt::Replay(bytes)
    );
}

#[test]
fn expiry_during_issuance_and_receipt_write_failure_both_roll_back_the_start() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let preparation = pilot.prepare(&anchor);
    let req = pilot.sign_request(&pilot.request(&anchor, &preparation));
    let clock_calls = Cell::new(0);
    let mut ledger = pilot.ledger();
    assert!(
        ledger
            .issue_fixture_start(&pilot, &anchor, &req, &pilot.keys[0], || {
                let call = clock_calls.get();
                clock_calls.set(call + 1);
                Ok(if call == 0 { 16 } else { 30 })
            })
            .is_err()
    );
    pilot.no_start();

    let sql = rusqlite::Connection::open(&pilot.path).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER fail_m2_receipt BEFORE INSERT ON m2_origin_starts
         BEGIN SELECT RAISE(ABORT, 'fixture receipt failure'); END;",
    )
    .unwrap();
    assert!(matches!(
        ledger.issue_fixture_start(&pilot, &anchor, &req, &pilot.keys[0], || Ok(16)),
        Err(Error::Sqlite(_))
    ));
    pilot.no_start();
    assert!(
        ledger
            .recover_m2_start(&anchor, &pilot.connection, &req)
            .is_err()
    );
    sql.execute_batch("DROP TRIGGER fail_m2_receipt").unwrap();
    assert!(matches!(
        ledger.issue_fixture_start(&pilot, &anchor, &req, &pilot.keys[0], || Ok(16)),
        Ok(M2StartAttempt::Issued(_))
    ));
}

#[test]
fn unrelated_unsigned_outbox_cannot_be_adopted_as_an_m2_preparation() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let (prepared, baseline) = pilot.signed_preparation(&anchor, pilot.checkout());
    let mut ledger = pilot.ledger();
    ledger
        .prepare_execution(
            &actor("fixture-executor"),
            &pilot.manifest.execution,
            &TargetSnapshot {
                id: "fixture-readme".into(),
                digest: sha256(BEFORE),
            },
            &[&pilot.connection.route_id],
            13,
        )
        .unwrap();
    assert!(matches!(
        ledger.prepare_m2_origin(&anchor, &pilot.connection, &prepared, &baseline, || Ok(14)),
        Err(Error::M2PreparationMismatch)
    ));
    assert_eq!(
        ledger
            .pending_executions(&actor("fixture-executor"))
            .unwrap()
            .len(),
        1
    );
    pilot.no_start();
}

#[test]
fn concurrent_exact_m2_requests_commit_one_receipt_and_replay_its_original_bytes() {
    use std::{sync::Barrier, thread};
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let preparation = pilot.prepare(&anchor);
    let request = pilot.sign_request(&pilot.request(&anchor, &preparation));
    let ready = Barrier::new(2);
    let (a, b) = thread::scope(|scope| {
        let issue = || {
            let mut ledger = pilot.ledger();
            ready.wait();
            ledger
                .issue_fixture_start(&pilot, &anchor, &request, &pilot.keys[0], || Ok(16))
                .unwrap()
        };
        let a = scope.spawn(issue);
        let b = scope.spawn(issue);
        (a.join().unwrap(), b.join().unwrap())
    });
    match (a, b) {
        (M2StartAttempt::Issued(issued), M2StartAttempt::Replay(replayed))
        | (M2StartAttempt::Replay(replayed), M2StartAttempt::Issued(issued)) => {
            assert_eq!(issued, replayed);
        }
        _ => panic!("exactly one origin start must be issued"),
    }
}

#[test]
fn recovery_rechecks_the_owner_signature_even_if_the_stored_receipt_hash_changes_to_match() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let prepared = pilot.prepare(&anchor);
    let request = pilot.sign_request(&pilot.request(&anchor, &prepared));
    let M2StartAttempt::Issued(bytes) = pilot
        .ledger()
        .issue_fixture_start(&pilot, &anchor, &request, &pilot.keys[0], || Ok(16))
        .unwrap()
    else {
        panic!("expected a new start");
    };
    let mut receipt: M2Envelope = serde_json::from_slice(&bytes).unwrap();
    receipt.signature[0] ^= 1;
    let changed = serde_json::to_vec(&receipt).unwrap();
    let db = rusqlite::Connection::open(&pilot.path).unwrap();
    db.execute(
        "UPDATE m2_origin_starts SET receipt = ?1, receipt_digest = ?2",
        rusqlite::params![changed, sha256(&changed)],
    )
    .unwrap();
    assert!(matches!(
        pilot
            .ledger()
            .recover_m2_start(&anchor, &pilot.connection, &request),
        Err(Error::M2SignatureDenied)
    ));
    assert!(
        pilot
            .ledger()
            .execution_status(&actor("fixture-owner"), EXECUTION)
            .unwrap()
            .start
            .is_some()
    );
}

#[test]
fn issuance_rechecks_the_stored_independent_baseline_before_consuming() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let prepared = pilot.prepare(&anchor);
    let req = pilot.sign_request(&pilot.request(&anchor, &prepared));
    let db = rusqlite::Connection::open(&pilot.path).unwrap();
    let raw: Vec<u8> = db
        .query_row(
            "SELECT baseline_envelope FROM m2_origin_preparations",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let mut baseline: M2Envelope = serde_json::from_slice(&raw).unwrap();
    baseline.signature[0] ^= 1;
    db.execute(
        "UPDATE m2_origin_preparations SET baseline_envelope = ?1, baseline_digest = ?2",
        rusqlite::params![serde_json::to_vec(&baseline).unwrap(), baseline.digest()],
    )
    .unwrap();
    assert!(matches!(
        pilot
            .ledger()
            .issue_fixture_start(&pilot, &anchor, &req, &pilot.keys[0], || Ok(16)),
        Err(Error::M2SignatureDenied)
    ));
    pilot.no_start();
}

#[test]
fn upgrading_schema_six_preserves_the_existing_authority() {
    let directory = tempdir().unwrap();
    let path = directory.path().join("prior-product.sqlite3");
    {
        let db = rusqlite::Connection::open(&path).unwrap();
        for schema in [
            include_str!("../src/schema.sql"),
            include_str!("../src/decisions.sql"),
            include_str!("../src/execution.sql"),
            include_str!("../src/attention.sql"),
            include_str!("../src/appointments.sql"),
        ] {
            db.execute_batch(schema).unwrap();
        }
        db.pragma_update(None, "user_version", 6).unwrap();
        db.execute_batch(
            "INSERT INTO execution_budgets VALUES ('old-budget', 'fixture-owner', 'fixture-accountant', 0);
             INSERT INTO roles (id, owner, purpose, target_id, device, physical_id, budget_id)
             VALUES ('old-role', 'fixture-owner', 'readme', 'old-target', 'fixture-mac', 'old-worktree', 'old-budget');"
        ).unwrap();
    }
    let mut upgraded = Ledger::open(&path).unwrap();
    upgraded
        .appoint(
            &actor("fixture-owner"),
            &AppointmentSpec {
                id: "fixture-appointment".into(),
                role_id: "old-role".into(),
                principal: "fixture-executor".into(),
                connector: "fixture-connector".into(),
                window: WINDOW,
            },
            10,
        )
        .unwrap();
    let db = rusqlite::Connection::open(path).unwrap();
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let receipts: i64 = db
        .query_row("SELECT COUNT(*) FROM m2_origin_starts", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!((version, receipts), (10, 0));
}

#[test]
fn cancelled_preparation_replay_exposes_the_cancellation() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let (preparation, baseline) = pilot.signed_preparation(&anchor, pilot.checkout());
    let mut ledger = pilot.ledger();
    ledger
        .prepare_m2_origin(&anchor, &pilot.connection, &preparation, &baseline, || {
            Ok(14)
        })
        .unwrap();
    ledger
        .cancel_prepared_execution(&actor("fixture-owner"), EXECUTION, 16)
        .unwrap();
    assert!(matches!(
        ledger.prepare_m2_origin(&anchor, &pilot.connection, &preparation, &baseline, || Ok(
            17
        )),
        Err(Error::M2PreparationCancelled)
    ));
}

trait FixtureIssue {
    fn issue_fixture_start(
        &mut self,
        pilot: &Pilot,
        anchor: &VerifiedM2Anchor,
        request: &M2Envelope,
        key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<M2StartAttempt, Error>;
}

impl FixtureIssue for Ledger {
    fn issue_fixture_start(
        &mut self,
        pilot: &Pilot,
        anchor: &VerifiedM2Anchor,
        request: &M2Envelope,
        key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<M2StartAttempt, Error> {
        let proof = route_evidence(pilot, anchor, request.digest(), 16, true);
        self.issue_m2_start(anchor, &pilot.connection, request, key, &proof, clock)
    }
}

fn local_checkout(pilot: &mut Pilot) -> PathBuf {
    use std::{fs, process::Command};
    let worktree = &pilot.manifest.checkout.canonical_worktree;
    fs::create_dir(worktree).unwrap();
    let readme = worktree.join("README.md");
    fs::write(&readme, BEFORE).unwrap();
    let git = |arguments: &[&str]| {
        let output = Command::new("git")
            .current_dir(worktree)
            .args(arguments)
            .output()
            .unwrap();
        assert!(output.status.success(), "{:?}", output);
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["add", "README.md"]);
    git(&[
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@example.test",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "-qm",
        "Fixture baseline",
    ]);
    pilot.manifest.checkout.baseline_head = git(&["rev-parse", "HEAD"]);
    readme
}

fn route_evidence(
    pilot: &Pilot,
    anchor: &VerifiedM2Anchor,
    subject_digest: [u8; 32],
    observed_at: i64,
    reachable: bool,
) -> M2Envelope {
    envelope(
        M2_ROUTE_DOMAIN,
        &M2RouteObservation {
            anchor_digest: anchor.digest(),
            subject_digest,
            connection: pilot.connection.clone(),
            observed_at,
            reachable,
            offline_checkout: None,
        },
        &pilot.keys[2],
    )
}

#[test]
fn receiver_recovers_one_original_receipt_after_the_write_and_lost_ack() {
    let run = ReceiverPilot::new();
    let start = run.issue();
    let proof = run.route(sha256(&start), 17, true);
    let ReceiverPilot {
        pilot,
        readme,
        anchor,
        mut receiver,
        request,
    } = run;
    let path = &pilot.manifest.receiver_journal;
    let mut ledger = pilot.ledger();
    let delivery = M2Delivery {
        request: &request,
        start: &start,
    };

    let database = rusqlite::Connection::open(path).unwrap();
    database
        .execute_batch(
            "CREATE TRIGGER interrupt_ack BEFORE UPDATE OF state ON receiver_run
         WHEN NEW.state = 'applied' BEGIN SELECT RAISE(ABORT, 'interrupted'); END;",
        )
        .unwrap();
    assert!(
        receiver
            .apply(
                &anchor,
                &pilot.connection,
                M2Apply {
                    delivery,
                    append: b"\nnew line",
                    route_proof: &proof
                },
                &pilot.keys[1],
                || Ok(17)
            )
            .is_err()
    );
    assert_eq!(std::fs::read(&readme).unwrap(), AFTER);
    let original: Vec<u8> = database
        .query_row("SELECT terminal_receipt FROM receiver_run", [], |row| {
            row.get(0)
        })
        .unwrap();
    database
        .execute_batch("DROP TRIGGER interrupt_ack;")
        .unwrap();
    drop(database);
    drop(receiver);

    let mut receiver = M2Receiver::open(&anchor, path).unwrap();
    let recovered = receiver.recover(&anchor, delivery).unwrap();
    assert_eq!(recovered, original);
    assert_eq!(receiver.recover(&anchor, delivery).unwrap(), recovered);
    assert_eq!(std::fs::read(&readme).unwrap(), AFTER);
    let readback = observe_m2_target(
        &anchor,
        &pilot.connection,
        delivery,
        Some(&recovered),
        &pilot.keys[2],
        || Ok(18),
    )
    .unwrap();
    ledger
        .settle_m2_target(
            &anchor,
            &pilot.connection,
            delivery,
            &readback,
            Some(&recovered),
            || Ok(19),
        )
        .unwrap();
    drop(ledger);
    let ledger = pilot.ledger();
    assert_eq!(
        ledger
            .execution_status(&actor("fixture-owner"), EXECUTION)
            .unwrap()
            .target,
        TargetSettlement::Confirmed
    );
}

struct ReceiverPilot {
    pilot: Pilot,
    readme: PathBuf,
    anchor: VerifiedM2Anchor,
    receiver: M2Receiver,
    request: M2Envelope,
}

impl ReceiverPilot {
    fn new() -> Self {
        let mut pilot = Pilot::new();
        let readme = local_checkout(&mut pilot);
        let anchor = pilot.anchor();
        let receiver = M2Receiver::register(
            &anchor,
            &pilot.manifest.receiver_journal,
            &pilot.connection,
            &pilot.keys[1],
            || Ok(12),
        )
        .unwrap();
        let prepared = receiver.preparation().unwrap();
        let baseline = observe_m2_baseline(
            &anchor,
            &pilot.connection,
            &prepared,
            &pilot.keys[2],
            || Ok(13),
        )
        .unwrap();
        pilot
            .ledger()
            .prepare_m2_origin(&anchor, &pilot.connection, &prepared, &baseline, || Ok(14))
            .unwrap();
        let request = pilot.sign_request(&pilot.request(&anchor, &prepared));
        Self {
            pilot,
            readme,
            anchor,
            receiver,
            request,
        }
    }

    fn route(&self, subject: [u8; 32], now: i64, reachable: bool) -> M2Envelope {
        route_evidence(&self.pilot, &self.anchor, subject, now, reachable)
    }

    fn issue(&self) -> Vec<u8> {
        let M2StartAttempt::Issued(bytes) = self
            .pilot
            .ledger()
            .issue_fixture_start(
                &self.pilot,
                &self.anchor,
                &self.request,
                &self.pilot.keys[0],
                || Ok(16),
            )
            .unwrap()
        else {
            panic!("expected new issuance")
        };
        bytes
    }

    fn target_status(&self) -> TargetSettlement {
        self.pilot
            .ledger()
            .execution_status(&actor("fixture-owner"), EXECUTION)
            .unwrap()
            .target
    }
}

#[test]
fn offline_disposition_is_final_for_the_exact_unissued_request_after_reconnection() {
    let mut run = ReceiverPilot::new();
    let offline = observe_m2_offline(
        &run.anchor,
        &run.pilot.connection,
        &run.request,
        &run.pilot.keys[2],
        || Ok(15),
    )
    .unwrap();
    let online = run.route(run.request.digest(), 22, true);
    let mut ledger = run.pilot.ledger();
    assert!(matches!(
        ledger.issue_m2_start(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &run.pilot.keys[0],
            &offline,
            || Ok(15)
        ),
        Err(Error::M2RouteEvidenceMismatch)
    ));
    let disposition = run
        .receiver
        .refuse_offline(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &offline,
            &run.pilot.keys[1],
            || Ok(21),
        )
        .unwrap();
    run.receiver = M2Receiver::open(&run.anchor, &run.pilot.manifest.receiver_journal).unwrap();
    assert_eq!(
        run.receiver
            .refuse_offline(
                &run.anchor,
                &run.pilot.connection,
                &run.request,
                &offline,
                &run.pilot.keys[1],
                || Ok(95),
            )
            .unwrap(),
        disposition
    );
    assert!(
        ledger
            .record_m2_offline(
                &run.anchor,
                &run.pilot.connection,
                &run.request,
                &online,
                &disposition,
            )
            .is_err()
    );
    assert_eq!(
        ledger
            .record_m2_offline(
                &run.anchor,
                &run.pilot.connection,
                &run.request,
                &offline,
                &disposition,
            )
            .unwrap()
            .request_digest,
        run.request.digest()
    );

    drop(ledger);
    assert!(matches!(
        run.pilot.ledger().issue_m2_start(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &run.pilot.keys[0],
            &online,
            || Ok(22)
        ),
        Err(Error::M2OfflineFinal)
    ));
    run.pilot.no_start();
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
}

#[test]
fn issued_offline_refusal_remains_in_flight_until_expiry_and_independent_before_readback() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let offline = observe_m2_offline(
        &run.anchor,
        &run.pilot.connection,
        &run.request,
        &run.pilot.keys[2],
        || Ok(17),
    )
    .unwrap();
    let disposition = run
        .receiver
        .refuse_offline(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &offline,
            &run.pilot.keys[1],
            || Ok(17),
        )
        .unwrap();
    assert!(matches!(
        run.pilot.ledger().record_m2_offline(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &offline,
            &disposition
        ),
        Err(Error::M2RequestConflict)
    ));
    let application = M2Apply {
        delivery: M2Delivery {
            request: &run.request,
            start: &start,
        },
        append: b"\nnew line",
        route_proof: &run.route(sha256(&start), 17, true),
    };
    assert!(matches!(
        run.receiver.apply(
            &run.anchor,
            &run.pilot.connection,
            application,
            &run.pilot.keys[1],
            || Ok(17)
        ),
        Err(Error::M2OfflineFinal)
    ));
    assert_eq!(run.target_status(), TargetSettlement::InFlight);
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    assert!(matches!(
        run.receiver.seal_absence(
            &run.anchor,
            &run.pilot.connection,
            delivery,
            &run.pilot.keys[1],
            || Ok(29),
        ),
        Err(Error::M2RequestExpired)
    ));
    run.receiver = M2Receiver::open(&run.anchor, &run.pilot.manifest.receiver_journal).unwrap();
    let seal = run
        .receiver
        .seal_absence(
            &run.anchor,
            &run.pilot.connection,
            delivery,
            &run.pilot.keys[1],
            || Ok(31),
        )
        .unwrap();
    let envelope: M2Envelope = serde_json::from_slice(&seal).unwrap();
    let terminal: M2ReceiverTerminal = serde_json::from_slice(&envelope.payload).unwrap();
    assert_eq!(
        terminal.offline_refusal,
        Some(serde_json::from_slice(&disposition).unwrap())
    );
    let unbound_readback = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        None,
        &run.pilot.keys[2],
        || Ok(32),
    )
    .unwrap();
    assert!(
        run.pilot
            .ledger()
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &unbound_readback,
                Some(&seal),
                || Ok(33),
            )
            .is_err()
    );
    assert_eq!(run.target_status(), TargetSettlement::InFlight);
    let bound_readback = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        Some(&seal),
        &run.pilot.keys[2],
        || Ok(33),
    )
    .unwrap();
    assert_eq!(
        run.pilot
            .ledger()
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &bound_readback,
                Some(&seal),
                || Ok(34),
            )
            .unwrap(),
        TargetSettlement::Absent
    );
    run.receiver = M2Receiver::open(&run.anchor, &run.pilot.manifest.receiver_journal).unwrap();
    assert_eq!(run.receiver.recover(&run.anchor, delivery).unwrap(), seal);
    assert!(matches!(
        run.receiver.apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &run.route(sha256(&start), 17, true)
            },
            &run.pilot.keys[1],
            || Ok(17),
        ),
        Err(Error::M2OfflineFinal)
    ));
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
}

#[test]
fn stale_exact_request_gets_a_verifiable_refusal_and_keeps_the_original_start() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let effect_proof = run.route(sha256(&start), 17, true);
    let effect = run
        .receiver
        .apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &effect_proof,
            },
            &run.pilot.keys[1],
            || Ok(17),
        )
        .unwrap();
    let proof = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        Some(&effect),
        &run.pilot.keys[2],
        || Ok(18),
    )
    .unwrap();
    let mut ledger = run.pilot.ledger();
    ledger
        .settle_m2_target(
            &run.anchor,
            &run.pilot.connection,
            delivery,
            &proof,
            Some(&effect),
            || Ok(18),
        )
        .unwrap();
    let cutoff = ledger
        .fence_appointment(
            &actor("fixture-owner"),
            "fixture-appointment",
            AppointmentFence::Offboard,
            19,
        )
        .unwrap();
    let route = run.route(run.request.digest(), 20, true);
    let M2StartAttempt::Revoked {
        receipt: refusal,
        issued_start_digest,
    } = ledger
        .issue_m2_start(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &run.pilot.keys[0],
            &route,
            || Ok(24),
        )
        .unwrap()
    else {
        panic!("expected signed denial rather than single-use replay")
    };
    let verified =
        verify_m2_revocation(&run.anchor, &run.request, &route, &refusal, &cutoff).unwrap();
    assert_eq!(verified.current_epoch, cutoff.epoch);
    assert_eq!(issued_start_digest, Some(sha256(&start)));
    assert_eq!(verified.issued_start_digest, issued_start_digest);
    assert_eq!(verified.requested_epoch, run.pilot.manifest.authority.epoch);
    let mut changed: M2Envelope = serde_json::from_slice(&refusal).unwrap();
    changed.signature[0] ^= 1;
    assert!(
        verify_m2_revocation(
            &run.anchor,
            &run.request,
            &route,
            &serde_json::to_vec(&changed).unwrap(),
            &cutoff
        )
        .is_err()
    );
    let new_request = run.pilot.sign_request(&M2StartRequest {
        request_id: [4; 32],
        ..run
            .pilot
            .request(&run.anchor, &run.receiver.preparation().unwrap())
    });
    assert!(verify_m2_revocation(&run.anchor, &new_request, &route, &refusal, &cutoff).is_err());
    drop(ledger);
    assert_eq!(
        run.pilot
            .ledger()
            .recover_m2_start(&run.anchor, &run.pilot.connection, &run.request)
            .unwrap(),
        start
    );
    assert_eq!(
        run.pilot
            .ledger()
            .issue_m2_start(
                &run.anchor,
                &run.pilot.connection,
                &run.request,
                &run.pilot.keys[0],
                &route,
                || Ok(99),
            )
            .unwrap(),
        M2StartAttempt::Revoked {
            receipt: refusal,
            issued_start_digest: Some(sha256(&start))
        }
    );
    let final_readback = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        Some(&effect),
        &run.pilot.keys[2],
        || Ok(21),
    )
    .unwrap();
    assert_eq!(
        run.pilot
            .ledger()
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &final_readback,
                Some(&effect),
                || Ok(21),
            )
            .unwrap(),
        TargetSettlement::Confirmed
    );
    assert_eq!(std::fs::read(&run.readme).unwrap(), AFTER);
}

#[test]
fn target_hold_releases_only_with_observer_readback_and_exact_receiver_seal() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let mut ledger = run.pilot.ledger();
    let fake = ExecutionEffectReport {
        id: "fixture-unbound-absence".into(),
        execution_id: EXECUTION.into(),
        device: run.pilot.manifest.execution.native_target.device.clone(),
        physical_id: run
            .pilot
            .manifest
            .execution
            .native_target
            .physical_id
            .clone(),
        target_id: run.pilot.manifest.checkout.target_id.clone(),
        finding: EffectFinding::AuthoritativeAbsence("no proof".into()),
    };
    assert!(matches!(
        ledger.record_execution_effect_report(&actor("fixture-observer"), &fake, 17),
        Err(Error::M2SignedSettlementRequired)
    ));
    assert!(
        run.receiver
            .seal_absence(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &run.pilot.keys[1],
                || Ok(29),
            )
            .is_err()
    );
    let independent_before = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        None,
        &run.pilot.keys[2],
        || Ok(31),
    )
    .unwrap();
    assert_eq!(
        ledger
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &independent_before,
                None,
                || Ok(31),
            )
            .unwrap(),
        TargetSettlement::Held(EffectUncertainty::Unknown)
    );
    drop(ledger);
    assert_eq!(
        run.target_status(),
        TargetSettlement::Held(EffectUncertainty::Unknown)
    );

    let seal = run
        .receiver
        .seal_absence(
            &run.anchor,
            &run.pilot.connection,
            delivery,
            &run.pilot.keys[1],
            || Ok(32),
        )
        .unwrap();
    let proof = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        Some(&seal),
        &run.pilot.keys[2],
        || Ok(33),
    )
    .unwrap();
    let mut ledger = run.pilot.ledger();
    assert!(
        ledger
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &independent_before,
                Some(&seal),
                || Ok(34),
            )
            .is_err()
    );
    assert!(
        ledger
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &proof,
                None,
                || Ok(34),
            )
            .is_err()
    );
    let signed_seal: M2Envelope = serde_json::from_slice(&seal).unwrap();
    let mut changed: M2ReceiverTerminal = serde_json::from_slice(&signed_seal.payload).unwrap();
    changed.binding.target_digest = sha256(b"unrelated target");
    let unrelated_seal =
        serde_json::to_vec(&envelope(M2_TERMINAL_DOMAIN, &changed, &run.pilot.keys[1])).unwrap();
    assert!(
        ledger
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &proof,
                Some(&unrelated_seal),
                || Ok(34),
            )
            .is_err()
    );
    assert_eq!(
        run.target_status(),
        TargetSettlement::Held(EffectUncertainty::Unknown)
    );
    assert_eq!(
        ledger
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &proof,
                Some(&seal),
                || Ok(34),
            )
            .unwrap(),
        TargetSettlement::Absent
    );
    run.receiver = M2Receiver::open(&run.anchor, &run.pilot.manifest.receiver_journal).unwrap();
    let route = run.route(sha256(&start), 17, true);
    assert_eq!(
        run.receiver
            .apply(
                &run.anchor,
                &run.pilot.connection,
                M2Apply {
                    delivery,
                    append: b"\nnew line",
                    route_proof: &route
                },
                &run.pilot.keys[1],
                || Ok(17),
            )
            .unwrap(),
        seal
    );
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
    let status = ledger
        .execution_status(&actor("fixture-owner"), EXECUTION)
        .unwrap();
    assert_eq!(status.target, TargetSettlement::Absent);
    assert_eq!(status.cost, CostSettlement::Unreported);
    assert!(status.start.is_some());
}

#[test]
fn independent_route_and_clock_must_match_before_issuance_and_receiver_apply() {
    let mut run = ReceiverPilot::new();
    let mut wrong = run.pilot.connection.clone();
    wrong.pairing = "another-route".into();
    let wrong_proof = envelope(
        M2_ROUTE_DOMAIN,
        &M2RouteObservation {
            anchor_digest: run.anchor.digest(),
            subject_digest: run.request.digest(),
            connection: wrong,
            observed_at: 16,
            reachable: true,
            offline_checkout: None,
        },
        &run.pilot.keys[2],
    );
    let mut ledger = run.pilot.ledger();
    let before_request = run.route(run.request.digest(), 14, true);
    let too_far_in_future = run.route(run.request.digest(), 19, true);
    let wrong_subject = run.route([7; 32], 16, true);
    for proof in [
        &wrong_proof,
        &before_request,
        &too_far_in_future,
        &wrong_subject,
    ] {
        assert!(matches!(
            ledger.issue_m2_start(
                &run.anchor,
                &run.pilot.connection,
                &run.request,
                &run.pilot.keys[0],
                proof,
                || Ok(16),
            ),
            Err(Error::M2RouteEvidenceMismatch)
        ));
    }
    run.pilot.no_start();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let before_start = run.route(sha256(&start), 15, true);
    assert!(matches!(
        run.receiver.apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &before_start
            },
            &run.pilot.keys[1],
            || Ok(17),
        ),
        Err(Error::M2RouteEvidenceMismatch)
    ));
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
}

#[test]
fn route_proofs_survive_delivery_delay_but_cannot_extend_start_expiry() {
    let mut run = ReceiverPilot::new();
    let mut ledger = run.pilot.ledger();
    let request_proof = run.route(run.request.digest(), 15, true);
    let M2StartAttempt::Issued(start) = ledger
        .issue_m2_start(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &run.pilot.keys[0],
            &request_proof,
            || Ok(21),
        )
        .unwrap()
    else {
        panic!("expected issuance within the signed request window");
    };
    let apply_proof = run.route(sha256(&start), 22, true);
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let mut apply = |time| {
        run.receiver.apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &apply_proof,
            },
            &run.pilot.keys[1],
            || Ok(time),
        )
    };
    assert!(matches!(apply(30), Err(Error::M2RequestExpired)));
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
    let receipt = apply(29).unwrap();
    assert_eq!(std::fs::read(&run.readme).unwrap(), AFTER);

    let mut reopened = M2Receiver::open(&run.anchor, &run.pilot.manifest.receiver_journal).unwrap();
    assert_eq!(reopened.recover(&run.anchor, delivery).unwrap(), receipt);
    assert_eq!(
        run.pilot
            .ledger()
            .recover_m2_start(&run.anchor, &run.pilot.connection, &run.request)
            .unwrap(),
        start
    );
}

#[test]
fn receiver_refuses_alternate_paths_and_replacement_enrollment() {
    let mut run = ReceiverPilot::new();
    let path = run.pilot.manifest.receiver_journal.clone();
    let parent = path.parent().unwrap();
    let other = parent.join("alternate.sqlite3");
    let alias_parent = parent.join("alias-parent");
    std::os::unix::fs::symlink(parent, &alias_parent).unwrap();
    let alias = alias_parent.join(path.file_name().unwrap());
    for alternate in [&other, &run.pilot.path, &alias, &path] {
        assert!(
            M2Receiver::register(
                &run.anchor,
                alternate,
                &run.pilot.connection,
                &run.pilot.keys[1],
                || Ok(12),
            )
            .is_err()
        );
    }
    assert!(!other.exists());
    let start = run.issue();
    let saved = path.with_extension("saved");
    drop(run.receiver);
    std::fs::rename(&path, &saved).unwrap();
    assert!(M2Receiver::open(&run.anchor, &path).is_err());
    run.receiver = M2Receiver::register(
        &run.anchor,
        &path,
        &run.pilot.connection,
        &run.pilot.keys[1],
        || Ok(12),
    )
    .unwrap();
    assert!(matches!(
        run.receiver.recover(
            &run.anchor,
            M2Delivery {
                request: &run.request,
                start: &start
            },
        ),
        Err(Error::M2ReceiverJournalMismatch)
    ));
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
}

#[test]
fn interrupted_armed_write_is_never_retried_and_unknown_or_mismatch_retains_the_hold() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let route = run.route(sha256(&start), 17, true);
    let clock_samples = Cell::new(0);
    assert!(matches!(
        run.receiver.apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &route
            },
            &run.pilot.keys[1],
            || {
                let sample = clock_samples.get();
                clock_samples.set(sample + 1);
                Ok(if sample < 2 { 17 } else { 30 })
            },
        ),
        Err(Error::M2RequestExpired)
    ));
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
    run.receiver = M2Receiver::open(&run.anchor, &run.pilot.manifest.receiver_journal).unwrap();
    assert!(matches!(
        run.receiver.apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &route
            },
            &run.pilot.keys[1],
            || Ok(17),
        ),
        Err(Error::M2EffectUncertain)
    ));

    std::fs::write(&run.readme, b"unattributable edit").unwrap();
    let mismatch = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        None,
        &run.pilot.keys[2],
        || Ok(31),
    )
    .unwrap();
    assert_eq!(
        run.pilot
            .ledger()
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &mismatch,
                None,
                || Ok(31),
            )
            .unwrap(),
        TargetSettlement::Held(EffectUncertainty::Mismatch)
    );
    assert_eq!(
        run.target_status(),
        TargetSettlement::Held(EffectUncertainty::Mismatch)
    );
    std::fs::remove_file(&run.readme).unwrap();
    assert!(
        run.receiver
            .seal_absence(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &run.pilot.keys[1],
                || Ok(32),
            )
            .is_err()
    );
    let unknown = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        None,
        &run.pilot.keys[2],
        || Ok(33),
    )
    .unwrap();
    assert_eq!(
        run.pilot
            .ledger()
            .settle_m2_target(
                &run.anchor,
                &run.pilot.connection,
                delivery,
                &unknown,
                None,
                || Ok(33),
            )
            .unwrap(),
        TargetSettlement::Held(EffectUncertainty::Unknown)
    );
    assert_eq!(
        run.target_status(),
        TargetSettlement::Held(EffectUncertainty::Unknown)
    );
}

#[test]
fn a_symlinked_readme_is_neither_replaced_nor_read_as_observer_evidence() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let other = run.pilot.path.with_extension("adjacent");
    std::fs::write(&other, BEFORE).unwrap();
    std::fs::remove_file(&run.readme).unwrap();
    std::os::unix::fs::symlink(&other, &run.readme).unwrap();
    let proof = run.route(sha256(&start), 17, true);
    assert!(
        run.receiver
            .apply(
                &run.anchor,
                &run.pilot.connection,
                M2Apply {
                    delivery,
                    append: b"\nnew line",
                    route_proof: &proof
                },
                &run.pilot.keys[1],
                || Ok(17),
            )
            .is_err()
    );
    let observation = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        None,
        &run.pilot.keys[2],
        || Ok(18),
    )
    .unwrap();
    let signed: M2Readback = serde_json::from_slice(&observation.payload).unwrap();
    assert_eq!(signed.checkout, None);
    assert!(run.readme.is_symlink());
    assert_eq!(std::fs::read(other).unwrap(), BEFORE);
}

#[test]
fn schema_seven_m2_receipts_remain_historical_after_the_evidence_migration() {
    let mut run = ReceiverPilot::new();
    let issued = run.issue();
    let current: M2Envelope = serde_json::from_slice(&issued).unwrap();
    let mut receipt: M2StartReceipt = serde_json::from_slice(&current.payload).unwrap();
    receipt.route_digest = None;
    let previous = envelope(M2_RECEIPT_DOMAIN, &receipt, &run.pilot.keys[0]);
    let original = serde_json::to_vec(&previous).unwrap();
    let db = rusqlite::Connection::open(&run.pilot.path).unwrap();
    db.execute(
        "UPDATE m2_origin_starts SET receipt = ?1, receipt_digest = ?2",
        rusqlite::params![original, sha256(&original)],
    )
    .unwrap();
    db.execute_batch(
        "DROP TABLE m2_origin_enrollment;
         DROP TABLE m2_handoffs;
         DROP TABLE m2_origin_readbacks;
         DROP TABLE m2_origin_denials;
         ALTER TABLE m2_origin_starts DROP COLUMN route_evidence;
         PRAGMA user_version = 7;",
    )
    .unwrap();
    drop(db);

    assert_eq!(
        run.pilot
            .ledger()
            .recover_m2_start(&run.anchor, &run.pilot.connection, &run.request,)
            .unwrap(),
        original
    );
    assert!(matches!(
        run.receiver.recover(
            &run.anchor,
            M2Delivery {
                request: &run.request,
                start: &original
            }
        ),
        Err(Error::M2RequestConflict)
    ));
    assert_eq!(std::fs::read(&run.readme).unwrap(), BEFORE);
}

#[test]
fn successor_acceptance_transfers_scoped_authority_and_recovers_original_receipts() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let route = run.route(sha256(&start), 17, true);
    let terminal = run
        .receiver
        .apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &route,
            },
            &run.pilot.keys[1],
            || Ok(17),
        )
        .unwrap();
    let readback = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        Some(&terminal),
        &run.pilot.keys[2],
        || Ok(18),
    )
    .unwrap();
    let source = M2HandoffSource {
        delivery,
        readback: &readback,
    };
    let excerpt = b"approved fixture excerpt";
    let mut origin = run.pilot.ledger();
    assert!(
        origin
            .offer_m2_handoff(
                &run.anchor,
                &run.pilot.connection,
                source,
                excerpt,
                &run.pilot.keys[0],
                || Ok(19),
            )
            .is_err()
    );
    origin
        .settle_m2_target(
            &run.anchor,
            &run.pilot.connection,
            delivery,
            &readback,
            Some(&terminal),
            || Ok(19),
        )
        .unwrap();
    let offer = origin
        .offer_m2_handoff(
            &run.anchor,
            &run.pilot.connection,
            source,
            excerpt,
            &run.pilot.keys[0],
            || Ok(20),
        )
        .unwrap();
    let acceptance =
        accept_m2_handoff(&run.anchor, &offer, excerpt, &run.pilot.keys[3], || Ok(23)).unwrap();
    assert!(
        origin
            .recover_m2_handoff(&run.anchor, &run.pilot.connection, source)
            .is_err()
    );

    let signed: M2Envelope = serde_json::from_slice(&acceptance).unwrap();
    let acceptance = serde_json::to_vec_pretty(&signed).unwrap();

    let ongoing =
        approve_follow_on(&mut origin, &run.pilot, "fixture-grant", "in-flight", 0, 21).unwrap();
    origin
        .prepare_execution(
            &actor("fixture-executor"),
            &ongoing,
            &after_target(),
            &[&run.pilot.connection.route_id],
            21,
        )
        .unwrap();
    assert!(matches!(
        origin.consume_execution_start(&actor("fixture-executor"), &ongoing, &after_target(), 22,),
        Ok(StartAttempt::Started(_))
    ));
    let later =
        approve_follow_on(&mut origin, &run.pilot, "fixture-grant", "later", 0, 22).unwrap();

    let recorded = origin
        .record_m2_handoff(
            &run.anchor,
            &run.pilot.connection,
            source,
            &offer,
            &acceptance,
            || Ok(24),
        )
        .unwrap();
    assert_eq!(
        recorded.authority.epoch,
        run.pilot.manifest.authority.epoch + 1
    );
    let request_route = run.route(run.request.digest(), 25, true);
    let M2StartAttempt::Revoked {
        receipt,
        issued_start_digest,
    } = origin
        .issue_m2_start(
            &run.anchor,
            &run.pilot.connection,
            &run.request,
            &run.pilot.keys[0],
            &request_route,
            || Ok(25),
        )
        .unwrap()
    else {
        panic!("expected handoff cutoff")
    };
    let cutoff = origin
        .appointment_status(&actor("fixture-owner"), "fixture-appointment")
        .unwrap()
        .cutoff
        .unwrap();
    assert_eq!(issued_start_digest, Some(sha256(&start)));
    assert_eq!(
        verify_m2_revocation(&run.anchor, &run.request, &request_route, &receipt, &cutoff)
            .unwrap()
            .issued_start_digest,
        issued_start_digest
    );
    assert_eq!(recorded.offer, offer);
    assert_eq!(recorded.acceptance, acceptance);
    assert_eq!(
        origin
            .execution_status(&actor("fixture-owner"), &ongoing.id)
            .unwrap()
            .target,
        TargetSettlement::InFlight
    );
    assert!(
        origin
            .prepare_execution(
                &actor("fixture-executor"),
                &later,
                &after_target(),
                &[&run.pilot.connection.route_id],
                25,
            )
            .is_err()
    );
    let after_handoff = approve_follow_on(
        &mut origin,
        &run.pilot,
        &recorded.grant_id,
        "successor",
        0,
        25,
    )
    .unwrap();
    let successor = actor("fixture-successor");
    let route_id = "fixture-successor-route";
    origin
        .register_route(
            &successor,
            &FixtureRoute {
                id: route_id.into(),
                profile: "fixture-successor-profile".into(),
                target: after_handoff.native_target.clone(),
                access: RouteAccess::Execute,
                window: WINDOW,
            },
        )
        .unwrap();
    assert!(matches!(
        origin.prepare_execution(&successor, &after_handoff, &after_target(), &[route_id], 25,),
        Err(Error::PhysicalTargetBusy | Error::TargetBusy | Error::CaseBusy)
    ));
    origin
        .observe_execution_effect(
            &actor("fixture-observer"),
            &EffectObservation {
                execution_id: ongoing.id,
                device: ongoing.native_target.device,
                physical_id: ongoing.native_target.physical_id,
                target: TargetSnapshot {
                    digest: sha256(b"reconciled follow-on"),
                    ..after_target()
                },
            },
            26,
        )
        .unwrap();
    assert!(
        origin
            .prepare_execution(&successor, &after_handoff, &after_target(), &[route_id], 27,)
            .is_ok()
    );
    assert!(matches!(origin.consume_execution_start(
        &successor, &after_handoff, &after_target(), 28,
    ), Ok(StartAttempt::Started(StartReceipt {authority: Some(authority), ..}))
        if authority == recorded.authority));
    drop(origin);
    let origin = run.pilot.ledger();
    assert_eq!(
        origin
            .recover_m2_handoff(&run.anchor, &run.pilot.connection, source)
            .unwrap(),
        recorded
    );
    assert_eq!(std::fs::read(&run.readme).unwrap(), AFTER);
}

fn after_target() -> TargetSnapshot {
    TargetSnapshot {
        id: "fixture-readme".into(),
        digest: sha256(AFTER),
    }
}

fn approve_follow_on(
    origin: &mut Ledger,
    pilot: &Pilot,
    grant: &str,
    id: &str,
    max_units: i64,
    now: i64,
) -> Result<ExecutionRequest, Error> {
    let mut request = pilot.manifest.execution.clone();
    request.id = format!("fixture-execution-{id}");
    request.approval_id = format!("fixture-approval-{id}");
    origin.approve_execution(
        &actor("fixture-owner"),
        &CaseApproval {
            id: request.approval_id.clone(),
            case_id: CASE.into(),
            grant_id: grant.into(),
            source: SourceVersion {
                revision: 1,
                digest: sha256(b"approved note"),
            },
            target: after_target(),
        },
        &ExecutionPlan {
            native_target: request.native_target.clone(),
            budget_id: "fixture-zero-budget".into(),
            max_units,
            observer: "fixture-observer".into(),
            effect_digest: sha256(b"reconciled follow-on"),
        },
        now,
    )?;
    Ok(request)
}

#[test]
fn handoff_rejects_wrong_signer_and_scope_and_rolls_back_a_failed_acceptance() {
    let mut run = ReceiverPilot::new();
    let start = run.issue();
    let delivery = M2Delivery {
        request: &run.request,
        start: &start,
    };
    let route = run.route(sha256(&start), 17, true);
    let terminal = run
        .receiver
        .apply(
            &run.anchor,
            &run.pilot.connection,
            M2Apply {
                delivery,
                append: b"\nnew line",
                route_proof: &route,
            },
            &run.pilot.keys[1],
            || Ok(17),
        )
        .unwrap();
    let readback = observe_m2_target(
        &run.anchor,
        &run.pilot.connection,
        delivery,
        Some(&terminal),
        &run.pilot.keys[2],
        || Ok(18),
    )
    .unwrap();
    let source = M2HandoffSource {
        delivery,
        readback: &readback,
    };
    let owner = actor("fixture-owner");
    let mut origin = run.pilot.ledger();
    origin
        .settle_m2_target(
            &run.anchor,
            &run.pilot.connection,
            delivery,
            &readback,
            Some(&terminal),
            || Ok(19),
        )
        .unwrap();
    let db = rusqlite::Connection::open(&run.pilot.path).unwrap();
    db.execute("UPDATE execution_budgets SET unit_limit = 5", [])
        .unwrap();
    let excerpt = b"approved fixture excerpt";
    let offer = origin
        .offer_m2_handoff(
            &run.anchor,
            &run.pilot.connection,
            source,
            excerpt,
            &run.pilot.keys[0],
            || Ok(20),
        )
        .unwrap();
    assert!(matches!(
        accept_m2_handoff(&run.anchor, &offer, excerpt, &run.pilot.keys[1], || Ok(21)),
        Err(Error::M2SignatureDenied)
    ));
    assert!(
        accept_m2_handoff(
            &run.anchor,
            &offer,
            b"unapproved excerpt",
            &run.pilot.keys[3],
            || Ok(21)
        )
        .is_err()
    );
    assert!(
        accept_m2_handoff(&run.anchor, &offer, excerpt, &run.pilot.keys[3], || Ok(100)).is_err()
    );
    let signed: M2Envelope = serde_json::from_slice(&offer).unwrap();
    let mut expanded: M2HandoffOffer = serde_json::from_slice(&signed.payload).unwrap();
    assert_eq!(expanded.remaining_units, 0);
    expanded.target_id = "unrelated-target".into();
    let expanded =
        serde_json::to_vec(&envelope(M2_HANDOFF_DOMAIN, &expanded, &run.pilot.keys[0])).unwrap();
    assert!(
        accept_m2_handoff(&run.anchor, &expanded, excerpt, &run.pilot.keys[3], || Ok(
            21
        ))
        .is_err()
    );
    let accepted =
        accept_m2_handoff(&run.anchor, &offer, excerpt, &run.pilot.keys[3], || Ok(21)).unwrap();

    db.execute_batch(
        "CREATE TRIGGER fail_handoff BEFORE UPDATE OF acceptance ON m2_handoffs
         BEGIN SELECT RAISE(ABORT, 'interrupted acceptance'); END;",
    )
    .unwrap();
    assert!(matches!(
        origin.record_m2_handoff(
            &run.anchor,
            &run.pilot.connection,
            source,
            &offer,
            &accepted,
            || Ok(22),
        ),
        Err(Error::Sqlite(_))
    ));
    let status = origin
        .appointment_status(&owner, "fixture-appointment")
        .unwrap();
    assert_eq!(status.state, AppointmentState::Active);
    assert_eq!(status.role_epoch, run.pilot.manifest.authority.epoch);
    assert!(
        origin
            .recover_m2_handoff(&run.anchor, &run.pilot.connection, source)
            .is_err()
    );
    db.execute_batch("DROP TRIGGER fail_handoff;").unwrap();
    let recorded = origin
        .record_m2_handoff(
            &run.anchor,
            &run.pilot.connection,
            source,
            &offer,
            &accepted,
            || Ok(23),
        )
        .unwrap();
    assert_eq!(
        origin
            .record_m2_handoff(
                &run.anchor,
                &run.pilot.connection,
                source,
                &offer,
                &accepted,
                || Ok(101),
            )
            .unwrap(),
        recorded
    );

    origin
        .create_case(
            &owner,
            &CaseSpec {
                scope: WikiScope {
                    owner: "fixture-source".into(),
                    document: "fixture-schedule".into(),
                    case_id: "unrelated-case".into(),
                    purpose: "m2-readme".into(),
                },
                target: run.pilot.manifest.checkout.target_id.clone(),
                window: WINDOW,
                max_source_age: 80,
            },
        )
        .unwrap();
    assert!(matches!(
        origin.grant_appointment_start(
            &owner,
            &recorded.authority.appointment_id,
            &CaseStartGrant {
                id: "unrelated-case-grant".into(),
                case_id: "unrelated-case".into(),
                principal: "fixture-successor".into(),
                window: WINDOW
            },
            24
        ),
        Err(Error::AppointmentScopeMismatch)
    ));
    let over_budget = approve_follow_on(
        &mut origin,
        &run.pilot,
        &recorded.grant_id,
        "over-budget",
        1,
        24,
    )
    .unwrap();
    assert!(matches!(
        origin.prepare_execution(
            &actor("fixture-successor"),
            &over_budget,
            &after_target(),
            &[],
            24,
        ),
        Err(Error::BudgetExceeded)
    ));

    let mut altered: M2Envelope = serde_json::from_slice(&accepted).unwrap();
    altered.signature[0] ^= 1;
    let altered = serde_json::to_vec(&altered).unwrap();
    db.execute(
        "UPDATE m2_handoffs SET acceptance = ?1, acceptance_digest = ?2",
        rusqlite::params![altered, sha256(&altered)],
    )
    .unwrap();
    assert!(matches!(
        run.pilot
            .ledger()
            .recover_m2_handoff(&run.anchor, &run.pilot.connection, source),
        Err(Error::M2SignatureDenied)
    ));
}

#[test]
fn m2_cli_completes_one_anchor_pilot_and_recovers_the_original_envelopes() {
    use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};
    let mut pilot = Pilot::new();
    let readme = local_checkout(&mut pilot);
    let initial = unix_seconds();
    let window = Window {
        from: initial - 60,
        until: initial + 600,
    };
    pilot.manifest.lease = window;
    pilot.path = pilot.path.with_file_name("enrolled-origin.sqlite3");
    pilot.manifest.origin_journal = pilot.path.clone();
    let private = pilot.path.parent().unwrap().join("private");
    fs::create_dir(&private).unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    let keys = ["owner", "executor", "observer", "successor"].map(|name| private.join(name));
    for (path, key) in keys.iter().zip(&pilot.keys) {
        fs::write(path, key.to_bytes()).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let payload = serde_json::to_vec(&pilot.manifest).unwrap();
    let signatures = pilot.keys.each_ref().map(|key| {
        key.sign(&m2_signature_message(M2_ANCHOR_DOMAIN, &payload))
            .to_bytes()
            .to_vec()
    });
    let bundle = private.join("anchor.json");
    fs::write(
        &bundle,
        serde_json::to_vec(&serde_json::json!({
            "payload": payload, "keys": pilot.public, "signatures": signatures,
        }))
        .unwrap(),
    )
    .unwrap();
    let pin = private.join("pin");
    fs::write(
        &pin,
        pilot
            .pin
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
    )
    .unwrap();
    let connection = private.join("connection.json");
    let route = &pilot.connection;
    let built = Command::new(env!("CARGO_BIN_EXE_agent-collaboration-baseline"))
        .args(["m2", "connection-json"])
        .arg(&connection)
        .args([
            &route.origin_device,
            &route.receiver_device,
            &route.pairing,
            &route.route_id,
            &route.origin_conversation,
        ])
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    assert_eq!(
        serde_json::from_slice::<M2Connection>(&fs::read(&connection).unwrap()).unwrap(),
        *route
    );
    let spec = private.join("enrollment.json");
    fs::write(
        &spec,
        serde_json::to_vec(&serde_json::json!({
            "role_id": "fixture-role",
            "grant_id": "fixture-grant",
            "budget_id": "fixture-zero-budget",
            "purpose": "m2-readme",
            "source_document": "fixture-schedule",
            "source_revision": 1,
            "source_observed_at": initial - 1,
            "max_source_age": 660,
            "source_body": "approved note",
        }))
        .unwrap(),
    )
    .unwrap();
    let append = private.join("append");
    fs::write(&append, b"\nnew line").unwrap();
    let excerpt = private.join("excerpt");
    fs::write(&excerpt, b"approved fixture excerpt").unwrap();
    let cli = |name: &str, output: &str, arguments: &[&Path], code: i32| -> PathBuf {
        let output_path = private.join(output);
        let output = Command::new(env!("CARGO_BIN_EXE_agent-collaboration-baseline"))
            .args(["m2", name])
            .args([&bundle, &pin, &output_path])
            .args(arguments)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(code),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(output.stdout.is_empty(), "{name} unexpectedly used stdout");
        if code == 2 || code == 3 {
            assert!(!output_path.exists(), "{name} wrote an invalid result");
        } else {
            assert_eq!(
                fs::metadata(&output_path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        output_path
    };
    let [owner, executor, observer, successor] = keys.each_ref();
    let conn = connection.as_path();
    cli("verify-anchor", "verified.json", &[], 0);
    let enrollment = cli(
        "sign-enrollment",
        "signed-enrollment.json",
        &[owner, &spec],
        0,
    );
    let mut tampered: M2Envelope = serde_json::from_slice(&fs::read(&enrollment).unwrap()).unwrap();
    tampered.signature[0] ^= 1;
    let forged = private.join("forged-enrollment.json");
    fs::write(&forged, serde_json::to_vec(&tampered).unwrap()).unwrap();
    cli(
        "origin-enroll",
        "forged-enrollment-result.json",
        &[conn, owner, &forged],
        2,
    );
    assert!(!pilot.path.exists());
    let enrolled = cli(
        "origin-enroll",
        "enrolled.json",
        &[conn, owner, &enrollment],
        0,
    );
    let repeated = cli(
        "origin-enroll",
        "enrolled-again.json",
        &[conn, owner, &enrollment],
        0,
    );
    assert_eq!(fs::read(enrolled).unwrap(), fs::read(repeated).unwrap());
    let db = rusqlite::Connection::open(&pilot.path).unwrap();
    let budget: (i64, i64) = db.query_row(
        "SELECT b.unit_limit, p.max_units FROM execution_plans p JOIN execution_budgets b ON b.id = p.budget_id",
        [], |row| Ok((row.get(0)?, row.get(1)?)),
    ).unwrap();
    assert_eq!(budget, (0, 0));
    drop(db);
    assert!(matches!(
        pilot.ledger().prepare_execution(
            &actor("fixture-executor"),
            &pilot.manifest.execution,
            &TargetSnapshot {
                id: pilot.manifest.checkout.target_id.clone(),
                digest: sha256(BEFORE)
            },
            &[&pilot.connection.route_id],
            unix_seconds(),
        ),
        Err(Error::M2SignedStartRequired)
    ));
    fs::set_permissions(executor, fs::Permissions::from_mode(0o640)).unwrap();
    cli(
        "receiver-register",
        "group-readable-key.json",
        &[conn, executor],
        2,
    );
    fs::set_permissions(executor, fs::Permissions::from_mode(0o600)).unwrap();
    fs::set_permissions(&private, fs::Permissions::from_mode(0o750)).unwrap();
    cli(
        "receiver-register",
        "group-readable-parent.json",
        &[conn, executor],
        2,
    );
    fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
    let linked_key = private.join("linked-key");
    std::os::unix::fs::symlink(executor, &linked_key).unwrap();
    cli(
        "receiver-register",
        "linked-key-rejected.json",
        &[conn, &linked_key],
        2,
    );
    let key_folder_in_checkout = readme.parent().unwrap().join("private");
    fs::create_dir(&key_folder_in_checkout).unwrap();
    fs::set_permissions(&key_folder_in_checkout, fs::Permissions::from_mode(0o700)).unwrap();
    let key_in_checkout = key_folder_in_checkout.join("executor");
    fs::write(&key_in_checkout, pilot.keys[1].to_bytes()).unwrap();
    fs::set_permissions(&key_in_checkout, fs::Permissions::from_mode(0o600)).unwrap();
    cli(
        "receiver-register",
        "in-repository-key.json",
        &[conn, &key_in_checkout],
        2,
    );
    fs::remove_dir_all(&key_folder_in_checkout).unwrap();
    cli(
        "receiver-register",
        "wrong-role-key.json",
        &[conn, owner],
        2,
    );
    assert!(!pilot.manifest.receiver_journal.exists());
    let not_a_directory = private.join("not-a-directory");
    fs::write(&not_a_directory, b"unchanged").unwrap();
    cli("verify-anchor", "not-a-directory/result.json", &[], 3);
    assert_eq!(fs::read(not_a_directory).unwrap(), b"unchanged");
    if rustix::process::geteuid().as_raw() != 0 {
        let blocked = private.join("unwritable-output");
        fs::create_dir(&blocked).unwrap();
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o500)).unwrap();
        cli("verify-anchor", "unwritable-output/result.json", &[], 3);
        fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();
    }
    let preparation = cli(
        "receiver-register",
        "preparation.json",
        &[conn, executor],
        0,
    );
    cli(
        "receiver-register",
        "receiver-register-file-failure.json",
        &[conn, executor],
        3,
    );
    let baseline = cli(
        "observer-baseline",
        "baseline.json",
        &[conn, observer, &preparation],
        0,
    );
    let blocker = rusqlite::Connection::open(&pilot.path).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE;").unwrap();
    cli(
        "origin-prepare",
        "locked-ledger-result.json",
        &[conn, owner, &preparation, &baseline],
        3,
    );
    blocker.execute_batch("ROLLBACK;").unwrap();
    drop(blocker);
    cli(
        "origin-prepare",
        "prepared.json",
        &[conn, owner, &preparation, &baseline],
        0,
    );
    let offline_request = cli(
        "sign-start",
        "offline-request.json",
        &[executor, &preparation],
        0,
    );
    let offline_observation = cli(
        "observer-offline",
        "offline-observation.json",
        &[conn, observer, &offline_request],
        0,
    );
    let offline_refusal = cli(
        "receiver-refuse-offline",
        "offline-refusal.json",
        &[conn, executor, &offline_request, &offline_observation],
        1,
    );
    let recorded_offline = cli(
        "origin-record-offline",
        "recorded-offline.json",
        &[
            conn,
            owner,
            &offline_request,
            &offline_observation,
            &offline_refusal,
        ],
        1,
    );
    assert_eq!(
        fs::read(recorded_offline).unwrap(),
        fs::read(offline_refusal).unwrap()
    );

    let request = cli("sign-start", "request.json", &[executor, &preparation], 0);
    let parsed_request = |path: &Path| {
        let signed: M2Envelope = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        serde_json::from_slice::<M2StartRequest>(&signed.payload).unwrap()
    };
    let normal = parsed_request(&request);
    let offline = parsed_request(&offline_request);
    assert_ne!(normal.request_id, offline.request_id);
    assert!(normal.issued_at >= initial && normal.issued_at <= unix_seconds());
    assert_eq!(normal.expires_at - normal.issued_at, 30);
    let route = cli(
        "observer-route-request",
        "request-route.json",
        &[conn, observer, &request],
        0,
    );
    let start = cli(
        "origin-issue",
        "start.json",
        &[conn, owner, &request, &route],
        0,
    );
    if rustix::process::geteuid().as_raw() != 0 {
        let readonly_path = &pilot.manifest.receiver_journal;
        let proof = cli(
            "observer-route-start",
            "readonly-journal-route.json",
            &[conn, observer, &request, &start],
            0,
        );
        fs::set_permissions(readonly_path, fs::Permissions::from_mode(0o400)).unwrap();
        let journal_before = fs::read(readonly_path).unwrap();
        cli(
            "receiver-apply",
            "readonly-journal-result.json",
            &[conn, executor, &request, &start, &append, &proof],
            3,
        );
        assert_eq!(fs::read(readonly_path).unwrap(), journal_before);
        assert_eq!(fs::read(&readme).unwrap(), BEFORE);
        fs::set_permissions(readonly_path, fs::Permissions::from_mode(0o600)).unwrap();
    }
    let application_route = cli(
        "observer-route-start",
        "apply-route.json",
        &[conn, observer, &request, &start],
        0,
    );
    let ack = cli(
        "receiver-apply",
        "receiver-ack.json",
        &[
            conn,
            executor,
            &request,
            &start,
            &append,
            &application_route,
        ],
        0,
    );
    let applied_inode = std::os::unix::fs::MetadataExt::ino(&fs::metadata(&readme).unwrap());
    assert_eq!(fs::read(&readme).unwrap(), AFTER);
    assert_eq!(
        pilot
            .ledger()
            .execution_status(&actor("fixture-owner"), EXECUTION)
            .unwrap()
            .target,
        TargetSettlement::InFlight
    );
    let recovered = cli(
        "receiver-recover",
        "recovered-ack.json",
        &[executor, &request, &start],
        0,
    );
    assert_eq!(fs::read(&recovered).unwrap(), fs::read(ack).unwrap());
    let replay = cli(
        "receiver-apply",
        "replayed-ack.json",
        &[
            conn,
            executor,
            &request,
            &start,
            &append,
            &application_route,
        ],
        0,
    );
    assert_eq!(fs::read(replay).unwrap(), fs::read(&recovered).unwrap());
    let mut forged: M2Envelope = serde_json::from_slice(&fs::read(&route).unwrap()).unwrap();
    forged.signature[0] ^= 1;
    let forged_route = private.join("forged-route.json");
    fs::write(&forged_route, serde_json::to_vec(&forged).unwrap()).unwrap();
    cli(
        "origin-issue",
        "rejected-forged-route.json",
        &[conn, owner, &request, &forged_route],
        2,
    );
    let early_seal = cli(
        "receiver-seal",
        "held-early-seal.json",
        &[conn, executor, &request, &start],
        1,
    );
    let hold: serde_json::Value = serde_json::from_slice(&fs::read(early_seal).unwrap()).unwrap();
    assert_eq!(hold["status"], "held");
    let reopened_preparation = cli(
        "receiver-preparation",
        "recovered-preparation.json",
        &[executor],
        0,
    );
    assert_eq!(
        fs::read(reopened_preparation).unwrap(),
        fs::read(&preparation).unwrap()
    );
    let reopened_start = cli(
        "origin-recover",
        "recovered-start.json",
        &[conn, owner, &request],
        0,
    );
    assert_eq!(fs::read(reopened_start).unwrap(), fs::read(&start).unwrap());
    let readback = cli(
        "observer-readback",
        "readback.json",
        &[conn, observer, &request, &start, &recovered],
        0,
    );
    cli(
        "origin-settle",
        "settled.json",
        &[conn, owner, &request, &start, &readback, &recovered],
        0,
    );
    assert_eq!(
        pilot
            .ledger()
            .execution_status(&actor("fixture-owner"), EXECUTION)
            .unwrap()
            .target,
        TargetSettlement::Confirmed
    );

    let offline_replayed = cli(
        "receiver-refuse-offline",
        "offline-replayed.json",
        &[conn, executor, &offline_request, &offline_observation],
        1,
    );
    let original_offline = private.join("offline-refusal.json");
    assert_eq!(
        fs::read(offline_replayed).unwrap(),
        fs::read(original_offline).unwrap()
    );
    let settled_replayed = cli(
        "origin-settle",
        "settled-replayed.json",
        &[conn, owner, &request, &start, &readback, &recovered],
        0,
    );
    assert_eq!(
        fs::read(settled_replayed).unwrap(),
        fs::read(private.join("settled.json")).unwrap()
    );
    let offer = cli(
        "origin-offer-handoff",
        "offer.json",
        &[conn, owner, &request, &start, &readback, &excerpt],
        0,
    );
    let acceptance = cli(
        "successor-accept",
        "acceptance.json",
        &[successor, &offer, &excerpt],
        0,
    );
    let recorded = cli(
        "origin-record-handoff",
        "recorded.json",
        &[
            conn,
            owner,
            &request,
            &start,
            &readback,
            &offer,
            &acceptance,
        ],
        0,
    );
    let recovered_handoff = cli(
        "origin-recover-handoff",
        "recovered-handoff.json",
        &[conn, owner, &request, &start, &readback],
        0,
    );
    let receipts: serde_json::Value =
        serde_json::from_slice(&fs::read(&recorded).unwrap()).unwrap();
    assert_eq!(
        receipts["offer"],
        serde_json::json!(fs::read(offer).unwrap())
    );
    assert_eq!(
        receipts["acceptance"],
        serde_json::json!(fs::read(acceptance).unwrap())
    );
    assert_eq!(
        fs::read(recorded).unwrap(),
        fs::read(recovered_handoff).unwrap()
    );

    let stale = cli(
        "sign-start",
        "stale-request.json",
        &[executor, &preparation],
        0,
    );
    let stale_route = cli(
        "observer-route-request",
        "stale-route.json",
        &[conn, observer, &stale],
        0,
    );
    let denial = cli(
        "origin-issue",
        "stale-denied.json",
        &[conn, owner, &stale, &stale_route],
        1,
    );
    let verified = cli(
        "origin-verify-revocation",
        "verified-denial.json",
        &[conn, owner, &stale, &stale_route, &denial],
        0,
    );
    let proof: M2RevocationDenial = serde_json::from_slice(&fs::read(verified).unwrap()).unwrap();
    assert!(proof.current_epoch > proof.requested_epoch);
    assert_eq!(proof.requested_epoch, pilot.manifest.authority.epoch);
    let replay_denial = cli(
        "origin-issue",
        "replayed-denial.json",
        &[conn, owner, &stale, &stale_route],
        1,
    );
    assert_eq!(fs::read(denial).unwrap(), fs::read(replay_denial).unwrap());
    assert_eq!(fs::read(&readme).unwrap(), AFTER);
    assert_eq!(
        std::os::unix::fs::MetadataExt::ino(&fs::metadata(&readme).unwrap()),
        applied_inode
    );
}

fn unix_seconds() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .try_into()
        .unwrap()
}

#[test]
fn enrollment_stages_a_fresh_zero_budget_ledger_without_early_or_unsigned_start() {
    let mut pilot = Pilot::new();
    pilot.path = pilot.path.with_file_name("staged-origin.sqlite3");
    pilot.manifest.origin_journal = pilot.path.clone();
    let anchor = pilot.anchor();
    let mut spec = M2EnrollmentSpec {
        role_id: "staged-role".into(),
        grant_id: "staged-grant".into(),
        budget_id: "staged-zero-budget".into(),
        purpose: "m2-readme".into(),
        source_document: "approved-source".into(),
        source_revision: 1,
        source_observed_at: 4,
        max_source_age: 0,
        source_body: "approved governing value".into(),
    };
    let stale = sign_m2_enrollment(&anchor, spec.clone(), &pilot.keys[0]).unwrap();
    assert!(matches!(
        enroll_m2_origin(&anchor, &pilot.connection, &stale, &pilot.keys[0], || Ok(5)),
        Err(Error::DecisionHeld(HoldReason::StaleSource))
    ));
    assert!(!pilot.path.exists());

    spec.max_source_age = 50;
    let signed = sign_m2_enrollment(&anchor, spec.clone(), &pilot.keys[0]).unwrap();
    let receipt = enroll_m2_origin(&anchor, &pilot.connection, &signed, &pilot.keys[0], || {
        Ok(5)
    })
    .unwrap();
    assert_eq!(
        (receipt.enrolled_at, receipt.effective_at, receipt.max_units),
        (5, 10, 0)
    );
    spec.source_body.push_str(" changed");
    let other = sign_m2_enrollment(&anchor, spec, &pilot.keys[0]).unwrap();
    let bytes = std::fs::read(&pilot.path).unwrap();
    assert!(matches!(
        enroll_m2_origin(&anchor, &pilot.connection, &other, &pilot.keys[0], || Ok(5)),
        Err(Error::M2EnrollmentConflict)
    ));
    assert_eq!(std::fs::read(&pilot.path).unwrap(), bytes);
    let mut ledger = pilot.ledger();
    let (preparation, baseline) = pilot.signed_preparation(&anchor, pilot.checkout());
    assert!(matches!(
        ledger.prepare_m2_origin(&anchor, &pilot.connection, &preparation, &baseline, || Ok(
            9
        )),
        Err(Error::M2RequestExpired)
    ));

    let mut altered = pilot.manifest.clone();
    altered.handoff_digest = sha256(b"another excerpt");
    let altered = pilot
        .verify(&altered, [0, 1, 2, 3], &pilot.public, pilot.pin)
        .unwrap();
    let (different_preparation, different_baseline) =
        pilot.signed_preparation(&altered, pilot.checkout());
    assert!(matches!(
        ledger.prepare_m2_origin(
            &altered,
            &pilot.connection,
            &different_preparation,
            &different_baseline,
            || Ok(14)
        ),
        Err(Error::M2EnrollmentConflict)
    ));

    let mut unsigned_alias = pilot.manifest.execution.clone();
    unsigned_alias.id = "unsigned-alias".into();
    assert!(matches!(
        ledger.prepare_execution(
            &actor("fixture-executor"),
            &unsigned_alias,
            &TargetSnapshot {
                id: pilot.manifest.checkout.target_id.clone(),
                digest: sha256(BEFORE)
            },
            &[&pilot.connection.route_id],
            14,
        ),
        Err(Error::M2SignedStartRequired)
    ));
    unsigned_alias.approval_id = "another-approval-using-the-registered-grant".into();
    let target = TargetSnapshot {
        id: pilot.manifest.checkout.target_id.clone(),
        digest: sha256(BEFORE),
    };
    ledger
        .approve_execution(
            &actor("fixture-owner"),
            &CaseApproval {
                id: unsigned_alias.approval_id.clone(),
                case_id: unsigned_alias.case_id.clone(),
                grant_id: receipt.grant_id.clone(),
                source: SourceVersion {
                    revision: receipt.source_revision,
                    digest: receipt.source_digest,
                },
                target: target.clone(),
            },
            &ExecutionPlan {
                native_target: unsigned_alias.native_target.clone(),
                budget_id: receipt.budget_id.clone(),
                max_units: 0,
                observer: "fixture-observer".into(),
                effect_digest: sha256(AFTER),
            },
            14,
        )
        .unwrap();
    assert!(matches!(
        ledger.prepare_execution(
            &actor("fixture-executor"),
            &unsigned_alias,
            &target,
            &[&pilot.connection.route_id],
            14,
        ),
        Err(Error::M2SignedStartRequired)
    ));
    ledger
        .prepare_m2_origin(&anchor, &pilot.connection, &preparation, &baseline, || {
            Ok(14)
        })
        .unwrap();
    pilot.no_start();
}

#[test]
fn revoked_source_blocks_signed_prepare_replay_without_losing_the_start() {
    let pilot = Pilot::new();
    let anchor = pilot.anchor();
    let (prepared, baseline) = pilot.signed_preparation(&anchor, pilot.checkout());
    pilot
        .ledger()
        .prepare_m2_origin(&anchor, &pilot.connection, &prepared, &baseline, || Ok(14))
        .unwrap();
    let signed = pilot.sign_request(&pilot.request(&anchor, &prepared));
    let M2StartAttempt::Issued(bytes) = pilot
        .ledger()
        .issue_fixture_start(&pilot, &anchor, &signed, &pilot.keys[0], || Ok(16))
        .unwrap()
    else {
        panic!("expected first start")
    };
    pilot
        .ledger()
        .revoke_wiki_access(&actor("fixture-source"), "fixture-source-read")
        .unwrap();
    let mut reopened = pilot.ledger();
    assert!(matches!(
        reopened.prepare_m2_origin(&anchor, &pilot.connection, &prepared, &baseline, || Ok(17)),
        Err(Error::WikiDenied)
    ));
    assert_eq!(
        reopened
            .recover_m2_start(&anchor, &pilot.connection, &signed)
            .unwrap(),
        bytes
    );
}

#[test]
fn signed_enrollment_accepts_legacy_role_ids_without_team_privileges() {
    for role in ["executor", "observer", "reviewer", "researcher"] {
        let mut pilot = Pilot::new();
        pilot.path = pilot.path.with_file_name("reserved-origin.sqlite3");
        pilot.manifest.origin_journal = pilot.path.clone();
        let anchor = pilot.anchor();
        let spec = M2EnrollmentSpec {
            role_id: role.into(),
            grant_id: "legacy-grant".into(),
            budget_id: "legacy-budget".into(),
            purpose: "m2-readme".into(),
            source_document: "approved-source".into(),
            source_revision: 1,
            source_observed_at: 4,
            max_source_age: 50,
            source_body: "approved governing value".into(),
        };
        let signed = sign_m2_enrollment(&anchor, spec, &pilot.keys[0]).unwrap();
        let receipt = enroll_m2_origin(&anchor, &pilot.connection, &signed, &pilot.keys[0], || {
            Ok(5)
        })
        .unwrap();
        assert!(
            pilot
                .ledger()
                .check_team_action(&actor("fixture-executor"), &receipt.authority, "save", 12)
                .is_err()
        );
        let preparation = pilot.prepare(&anchor);
        let request = pilot.sign_request(&pilot.request(&anchor, &preparation));
        assert!(matches!(
            pilot
                .ledger()
                .issue_fixture_start(&pilot, &anchor, &request, &pilot.keys[0], || Ok(16)),
            Ok(M2StartAttempt::Issued(_))
        ));
    }
}

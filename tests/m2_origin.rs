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
            .issue_m2_start(
                &anchor,
                &pilot.connection,
                &wrong_signer,
                &pilot.keys[0],
                || Ok(16)
            )
            .is_err()
    );
    let signed = pilot.sign_request(&request);
    assert!(
        ledger
            .issue_m2_start(&anchor, &pilot.connection, &signed, &pilot.keys[1], || Ok(
                16
            ))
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
                .issue_m2_start(
                    &anchor,
                    &pilot.connection,
                    &pilot.sign_request(&altered),
                    &pilot.keys[0],
                    || Ok(16)
                )
                .is_err()
        );
    }
    assert!(
        ledger
            .issue_m2_start(&anchor, &pilot.connection, &signed, &pilot.keys[0], || Ok(
                14
            ))
            .is_err()
    );
    assert!(
        ledger
            .issue_m2_start(&anchor, &pilot.connection, &signed, &pilot.keys[0], || Ok(
                30
            ))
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
        ledger.issue_m2_start(&anchor, &pilot.connection, &signed, &pilot.keys[0], || Ok(
            17
        )),
        Err(Error::AppointmentInactive)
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
        .issue_m2_start(&anchor, &pilot.connection, &signed, &pilot.keys[0], || {
            Ok(16)
        })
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
        reopened.issue_m2_start(
            &anchor,
            &pilot.connection,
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
            .issue_m2_start(
                &anchor,
                &pilot.connection,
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
            .issue_m2_start(&anchor, &pilot.connection, &signed, &pilot.keys[0], || Ok(
                100
            ))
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
            .issue_m2_start(&anchor, &pilot.connection, &req, &pilot.keys[0], || {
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
        ledger.issue_m2_start(&anchor, &pilot.connection, &req, &pilot.keys[0], || Ok(16)),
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
        ledger.issue_m2_start(&anchor, &pilot.connection, &req, &pilot.keys[0], || Ok(16)),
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
                .issue_m2_start(&anchor, &pilot.connection, &request, &pilot.keys[0], || {
                    Ok(16)
                })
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
        .issue_m2_start(&anchor, &pilot.connection, &request, &pilot.keys[0], || {
            Ok(16)
        })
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
            .issue_m2_start(&anchor, &pilot.connection, &req, &pilot.keys[0], || Ok(16)),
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
    assert_eq!((version, receipts), (7, 0));
}

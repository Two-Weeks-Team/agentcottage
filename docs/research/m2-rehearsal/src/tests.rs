use super::*;

const BASELINE: &[u8] = b"# Local rehearsal fixture\n";
const HANDOFF_FIXTURE: &[u8] = b"Fixture result and one next obligation.";

struct Fixture {
    directory: tempfile::TempDir,
    intent: Intent,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("target");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("README.md"), BASELINE).unwrap();
        let intent = Intent {
            id: "local-fixture-case".into(),
            target: root.canonicalize().unwrap().join("README.md"),
            before: digest(BASELINE),
            after: digest(&[BASELINE, APPENDIX].concat()),
            executor: "fixture-executor".into(),
            observer: "fixture-observer".into(),
            epoch: 4,
        };
        Self { directory, intent }
    }

    fn origin(&self) -> Origin {
        Origin::open(&self.directory.path().join("origin.sqlite")).unwrap()
    }

    fn receiver(&self) -> Receiver {
        Receiver::open(&self.directory.path().join("receiver.sqlite")).unwrap()
    }
}

#[test]
fn lost_ack_restart_and_independent_reconciliation_do_not_reapply() {
    let f = Fixture::new();
    let mut origin = f.origin();
    let mut receiver = f.receiver();
    let prepared = receiver.prepare(&f.intent).unwrap();
    origin.reserve(&f.intent, &prepared).unwrap();
    let start = request_start(Some(&mut origin), &f.intent).unwrap();
    let pre_effect = fs::read(&f.intent.target).unwrap();
    assert_eq!(pre_effect, BASELINE);

    assert_eq!(
        receiver.apply(&f.intent, &start).unwrap(),
        Application::Applied
    );
    drop(receiver);
    drop(origin);
    let first_bytes = fs::read(&f.intent.target).unwrap();
    assert_eq!(first_bytes, [BASELINE, APPENDIX].concat());

    let mut receiver = f.receiver();
    let mut origin = f.origin();
    assert_eq!(origin.state(&f.intent).unwrap(), AuthorityState::Held);
    assert_eq!(
        receiver.apply(&f.intent, &start).unwrap(),
        Application::Replay
    );
    let proof = observe(&f.intent.target, "fixture-observer").unwrap();
    origin.reconcile(&f.intent, &proof).unwrap();
    assert_eq!(origin.state(&f.intent).unwrap(), AuthorityState::Settled);
    assert_eq!(fs::read(&f.intent.target).unwrap(), first_bytes);
}

#[test]
fn offline_and_post_revocation_requests_cannot_produce_a_start() {
    let f = Fixture::new();
    let prepared = f.receiver().prepare(&f.intent).unwrap();
    let mut origin = f.origin();
    origin.reserve(&f.intent, &prepared).unwrap();
    assert!(matches!(
        request_start(None, &f.intent),
        Err(PilotError::Offline)
    ));
    origin.revoke(&f.intent).unwrap();
    assert!(matches!(
        request_start(Some(&mut origin), &f.intent),
        Err(PilotError::Denied)
    ));
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
}

#[test]
fn changed_intent_or_wrong_actor_does_not_settle_the_held_target() {
    let f = Fixture::new();
    let mut origin = f.origin();
    let mut receiver = f.receiver();
    let prepared = receiver.prepare(&f.intent).unwrap();
    origin.reserve(&f.intent, &prepared).unwrap();
    let start = request_start(Some(&mut origin), &f.intent).unwrap();
    let mut amended = f.intent.clone();
    amended.observer = "another-fixture-observer".into();
    assert!(matches!(
        receiver.apply(&amended, &start),
        Err(PilotError::Denied)
    ));
    receiver.apply(&f.intent, &start).unwrap();
    let self_report = observe(&f.intent.target, "fixture-executor").unwrap();
    assert!(matches!(
        origin.reconcile(&f.intent, &self_report),
        Err(PilotError::Denied)
    ));
    assert_eq!(origin.state(&f.intent).unwrap(), AuthorityState::Held);
}

#[test]
fn crash_after_write_leaves_invocation_uncertain_and_replay_cannot_write() {
    let f = Fixture::new();
    let mut origin = f.origin();
    let mut receiver = f.receiver();
    let prepared = receiver.prepare(&f.intent).unwrap();
    origin.reserve(&f.intent, &prepared).unwrap();
    let start = request_start(Some(&mut origin), &f.intent).unwrap();
    assert!(receiver.begin(Run::Fixture(&f.intent), &start).unwrap());
    replace_exact(Run::Fixture(&f.intent), None).unwrap();
    drop(receiver);
    let mut receiver = f.receiver();
    assert!(matches!(
        receiver.apply(&f.intent, &start),
        Err(PilotError::Uncertain)
    ));
    origin
        .reconcile(
            &f.intent,
            &observe(&f.intent.target, "fixture-observer").unwrap(),
        )
        .unwrap();
    assert_eq!(origin.state(&f.intent).unwrap(), AuthorityState::Settled);
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
}

#[test]
fn modified_precondition_is_never_overwritten() {
    let f = Fixture::new();
    let mut origin = f.origin();
    let mut receiver = f.receiver();
    let prepared = receiver.prepare(&f.intent).unwrap();
    origin.reserve(&f.intent, &prepared).unwrap();
    let start = request_start(Some(&mut origin), &f.intent).unwrap();
    fs::write(&f.intent.target, b"unexpected content").unwrap();
    assert!(matches!(
        receiver.apply(&f.intent, &start),
        Err(PilotError::Denied)
    ));
    assert_eq!(fs::read(&f.intent.target).unwrap(), b"unexpected content");
}

fn signed_fixture(f: &Fixture, lifetime: u64, manifest: &[u8]) -> VerifiedAnchor {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    VerifiedAnchor {
        intent: f.intent.clone(),
        manifest_digest: digest(manifest),
        signers_digest: digest(b"fixture keys"),
        signers: Vec::new(),
        handoff_digest: digest(HANDOFF_FIXTURE),
        valid_from: now - 1,
        expires_at: now + lifetime,
        start_request_required: false,
        journals: None,
    }
}

fn wire_fixture(f: &Fixture, lifetime: u64) -> VerifiedAnchor {
    let mut anchor = signed_fixture(f, lifetime, b"wire fixture lease");
    let mut signers = String::new();
    for role in ["owner", "executor", "observer", "successor"] {
        let path = f.directory.path().join(role);
        assert!(
            std::process::Command::new("/usr/bin/ssh-keygen")
                .args(["-q", "-t", "ed25519", "-N", "", "-f"])
                .arg(&path)
                .status()
                .unwrap()
                .success()
        );
        let public = fs::read_to_string(path.with_extension("pub")).unwrap();
        let key = public
            .split_ascii_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        signers.push_str(&format!("{role} {key}\n"));
    }
    anchor.signers = signers.into_bytes();
    anchor.signers_digest = digest(&anchor.signers);
    anchor
}

#[test]
fn wire_start_round_trips_with_one_effect_and_rejects_tampering_and_other_journals() {
    let f = Fixture::new();
    let anchor = wire_fixture(&f, 60);
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    assert!(wire::issue(None, &anchor, &prepared, &owner).is_err());
    assert!(wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).is_err());
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    wire::reserve(&mut f.origin(), &anchor, &prepared, &baseline).unwrap();
    assert!(wire::issue(Some(&mut f.origin()), &anchor, &prepared, &executor).is_err());
    let mut altered = prepared.clone();
    altered.payload.push(' ');
    assert!(wire::issue(Some(&mut f.origin()), &anchor, &altered, &owner).is_err());
    let wrong_role = wire::sign(&prepared.payload, &owner).unwrap();
    assert!(wire::issue(Some(&mut f.origin()), &anchor, &wrong_role, &owner).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);

    let start = wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).unwrap();
    let decoded = serde_json::from_slice(&start).unwrap();
    let mut other = Receiver::open(&f.directory.path().join("other-receiver.sqlite")).unwrap();
    wire::prepare(&mut other, &anchor, &executor).unwrap();
    assert!(wire::apply(&mut other, &anchor, &decoded).is_err());
    assert!(wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).is_err());
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &decoded).unwrap(),
        Application::Applied
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &decoded).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
}

#[test]
fn request_required_anchor_refuses_nonwire_issuance_and_application() {
    let f = Fixture::new();
    let mut anchor = signed_fixture(&f, 60, b"request-required anchor");
    anchor.start_request_required = true;
    let mut receiver = f.receiver();
    let mut origin = f.origin();
    let prepared = receiver.prepare_anchored(&anchor).unwrap();
    origin.reserve_anchored(&anchor, &prepared).unwrap();
    let nonwire_token = Start(Run::Anchored(&anchor).fingerprint(), None);

    assert!(matches!(
        request_anchored_start(Some(&mut origin), &anchor),
        Err(PilotError::Denied)
    ));
    assert!(matches!(
        receiver.apply_anchored(&anchor, &nonwire_token),
        Err(PilotError::Denied)
    ));
    assert_eq!(
        receiver.phase(Run::Anchored(&anchor)).unwrap().as_deref(),
        Some("prepared")
    );
    assert_eq!(
        Origin::query_state(&origin.0, Run::Anchored(&anchor)).unwrap(),
        AuthorityState::Reserved
    );
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
}

#[test]
fn expired_signed_start_request_leaves_reservation_available() {
    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    anchor.valid_from -= 10;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let mut prepared_payload: serde_json::Value = serde_json::from_str(&prepared.payload).unwrap();
    prepared_payload["issued_at"] = anchor.valid_from.into();
    let prepared = wire::sign(&prepared_payload.to_string(), &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();

    let fresh = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    let mut stale_payload: serde_json::Value = serde_json::from_str(&fresh.payload).unwrap();
    stale_payload["issued_at"] = (anchor.valid_from + 1).into();
    stale_payload["expires_at"] = (anchor.valid_from + 2).into();
    let stale = wire::sign(&stale_payload.to_string(), &executor).unwrap();
    let wrong_signer = wire::sign(&fresh.payload, &observer).unwrap();
    let mut foreign_payload: serde_json::Value = serde_json::from_str(&fresh.payload).unwrap();
    foreign_payload["prepared_digest"] = serde_json::json!(vec![77; 32]);
    let foreign = wire::sign(&foreign_payload.to_string(), &executor).unwrap();

    assert!(wire::issue(Some(&mut origin), &anchor, &prepared, &owner).is_err());
    assert!(
        wire::issue_request(Some(&mut origin), &anchor, &prepared, &wrong_signer, &owner).is_err()
    );
    assert!(wire::issue_request(Some(&mut origin), &anchor, &prepared, &foreign, &owner).is_err());
    let expired =
        wire::issue_request(Some(&mut origin), &anchor, &prepared, &stale, &owner).unwrap_err();
    assert!(matches!(
        expired.downcast_ref::<PilotError>(),
        Some(PilotError::ExpiredStartRequest)
    ));
    assert_eq!(
        wire::state(&origin, &anchor, &prepared).unwrap(),
        AuthorityState::Reserved
    );
    assert!(wire::recover_start(&origin, &anchor, &prepared).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);

    let issued =
        wire::issue_request(Some(&mut origin), &anchor, &prepared, &fresh, &owner).unwrap();
    let start: wire::Envelope = serde_json::from_slice(&issued).unwrap();
    let payload: serde_json::Value = serde_json::from_str(&start.payload).unwrap();
    let requested: serde_json::Value = serde_json::from_str(&fresh.payload).unwrap();
    assert_eq!(
        payload["request_digest"],
        serde_json::json!(digest(fresh.payload.as_bytes()))
    );
    assert_eq!(payload["expires_at"], requested["expires_at"]);
    assert!(wire::issue_request(Some(&mut origin), &anchor, &prepared, &fresh, &owner).is_err());
    assert_eq!(
        wire::recover_start(&origin, &anchor, &prepared).unwrap(),
        issued
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Applied
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
}

#[test]
fn old_wire_start_is_historical_and_cannot_begin_an_effect() {
    let f = Fixture::new();
    let anchor = wire_fixture(&f, 60);
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    wire::reserve(&mut f.origin(), &anchor, &prepared, &baseline).unwrap();
    let start = wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).unwrap();
    let start: wire::Envelope = serde_json::from_slice(&start).unwrap();
    let mut expired: serde_json::Value = serde_json::from_str(&start.payload).unwrap();
    expired["issued_at"] = anchor.valid_from.into();
    expired["expires_at"] = (anchor.valid_from + 1).into();
    let expired_signed = wire::sign(&expired.to_string(), &owner).unwrap();
    assert!(wire::apply(&mut f.receiver(), &anchor, &expired_signed).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
}

#[test]
fn wire_origin_settles_only_the_independent_readback_of_its_own_start() {
    let f = Fixture::new();
    let anchor = wire_fixture(&f, 60);
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    assert!(wire::observe_before(&anchor, &prepared, &executor).is_err());
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    wire::reserve(&mut f.origin(), &anchor, &prepared, &baseline).unwrap();
    let offline = wire::issue(None, &anchor, &prepared, &owner).unwrap_err();
    assert!(matches!(
        offline.downcast_ref::<PilotError>(),
        Some(PilotError::Offline)
    ));
    assert_eq!(
        wire::state(&f.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Reserved
    );
    assert!(wire::recover_start(&f.origin(), &anchor, &prepared).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);

    let issued_bytes = wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).unwrap();
    let start = serde_json::from_slice(&issued_bytes).unwrap();
    assert!(wire::observe_after(&anchor, &start, &observer).is_err());
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Applied
    );
    // Drop the executor's acknowledgement. The observer reads the actual target independently.
    assert_eq!(
        wire::state(&f.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Held
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Replay
    );
    assert!(wire::observe_after(&anchor, &start, &executor).is_err());
    let readback = wire::observe_after(&anchor, &start, &observer).unwrap();
    assert!(wire::authorize_handoff(&f.origin(), &anchor, &readback, &owner).is_err());
    let mut variant: serde_json::Value = serde_json::from_str(&start.payload).unwrap();
    let expires_at = variant["expires_at"].as_u64().unwrap();
    variant["expires_at"] = (expires_at - 1).into();
    let other_start = wire::sign(&variant.to_string(), &owner).unwrap();
    let other_readback = wire::observe_after(&anchor, &other_start, &observer).unwrap();
    assert!(wire::settle(&mut f.origin(), &anchor, &other_start, &other_readback).is_err());
    wire::settle(&mut f.origin(), &anchor, &start, &readback).unwrap();
    assert_eq!(
        wire::state(&f.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Settled
    );
    let handoff = wire::authorize_handoff(&f.origin(), &anchor, &readback, &owner).unwrap();
    let successor_key = f.directory.path().join("successor");
    assert!(
        wire::accept_handoff(&anchor, &handoff, b"unapproved excerpt", &successor_key).is_err()
    );
    assert!(wire::accept_handoff(&anchor, &handoff, HANDOFF_FIXTURE, &executor).is_err());
    let accepted =
        wire::accept_handoff(&anchor, &handoff, HANDOFF_FIXTURE, &successor_key).unwrap();
    assert!(wire::recover_handoff(&f.origin(), &anchor, &readback).is_err());
    wire::record_handoff(&mut f.origin(), &anchor, &handoff, &accepted).unwrap();
    wire::record_handoff(&mut f.origin(), &anchor, &handoff, &accepted).unwrap();
    let recorded = wire::recover_handoff(&f.origin(), &anchor, &readback).unwrap();
    let pair: serde_json::Value = serde_json::from_slice(&recorded).unwrap();
    assert_eq!(pair["handoff"], serde_json::to_value(&handoff).unwrap());
    assert_eq!(pair["accepted"], serde_json::to_value(&accepted).unwrap());
    assert!(wire::recover_handoff(&f.origin(), &anchor, &other_readback).is_err());
    let mut alternate: serde_json::Value = serde_json::from_str(&accepted.payload).unwrap();
    alternate["issued_at"] = (alternate["issued_at"].as_u64().unwrap() + 1).into();
    let alternate = wire::sign(&alternate.to_string(), &successor_key).unwrap();
    assert!(wire::record_handoff(&mut f.origin(), &anchor, &handoff, &alternate).is_err());
    assert_eq!(
        wire::recover_handoff(&f.origin(), &anchor, &readback).unwrap(),
        recorded
    );

    // A legacy journal retains the original payload digests. The same
    // independently signed pair can fill the newly added evidence record.
    f.origin()
        .0
        .execute("DELETE FROM authority_wire_handoff", [])
        .unwrap();
    assert!(wire::recover_handoff(&f.origin(), &anchor, &readback).is_err());
    wire::record_handoff(&mut f.origin(), &anchor, &handoff, &accepted).unwrap();
    assert_eq!(
        wire::recover_handoff(&f.origin(), &anchor, &readback).unwrap(),
        recorded
    );

    let already_consumed =
        wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).unwrap_err();
    assert!(matches!(
        already_consumed.downcast_ref::<PilotError>(),
        Some(PilotError::Denied)
    ));
    let revoked_epoch = wire::revoke(&mut f.origin(), &anchor, &prepared).unwrap();
    let refusal = wire::issue(Some(&mut f.origin()), &anchor, &prepared, &owner).unwrap_err();
    let refusal = refusal.downcast_ref::<wire::RevokedStart>().unwrap();
    let refusal = wire::verify_revocation_denial(&anchor, &prepared, refusal.envelope()).unwrap();
    assert_eq!(refusal.requested_epoch, anchor.intent.epoch);
    assert_eq!(refusal.current_epoch, revoked_epoch);
    assert_eq!(
        wire::recover_start(&f.origin(), &anchor, &prepared).unwrap(),
        issued_bytes
    );
    assert!(wire::authorize_handoff(&f.origin(), &anchor, &readback, &owner).is_err());
    let path = f.directory.path().join("origin.sqlite");
    let database_bytes = fs::read(&path).unwrap();
    assert_eq!(
        wire::recover_handoff(&Origin::open_read_only(&path).unwrap(), &anchor, &readback).unwrap(),
        recorded
    );
    assert_eq!(fs::read(&path).unwrap(), database_bytes);
    f.origin()
        .0
        .execute("UPDATE authority_wire_handoff SET receipt_pair = X'00'", [])
        .unwrap();
    assert!(wire::recover_handoff(&f.origin(), &anchor, &readback).is_err());
    assert!(wire::record_handoff(&mut f.origin(), &anchor, &handoff, &accepted).is_err());
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
}

#[test]
fn revoked_wire_reservation_cannot_issue_a_start() {
    let f = Fixture::new();
    let anchor = wire_fixture(&f, 60);
    let prepared = wire::prepare(
        &mut f.receiver(),
        &anchor,
        &f.directory.path().join("executor"),
    )
    .unwrap();
    let baseline =
        wire::observe_before(&anchor, &prepared, &f.directory.path().join("observer")).unwrap();
    wire::reserve(&mut f.origin(), &anchor, &prepared, &baseline).unwrap();
    let current_epoch = wire::revoke(&mut f.origin(), &anchor, &prepared).unwrap();
    assert_eq!(current_epoch, i64::from(anchor.intent.epoch) + 1);
    let denial = wire::issue(
        Some(&mut f.origin()),
        &anchor,
        &prepared,
        &f.directory.path().join("owner"),
    )
    .unwrap_err();
    let envelope = denial
        .downcast_ref::<wire::RevokedStart>()
        .unwrap()
        .envelope();
    let verified = wire::verify_revocation_denial(&anchor, &prepared, envelope).unwrap();
    assert_eq!(verified.requested_epoch, anchor.intent.epoch);
    assert_eq!(verified.current_epoch, current_epoch);
    let mut tampered = envelope.clone();
    tampered.payload.push(' ');
    assert!(wire::verify_revocation_denial(&anchor, &prepared, &tampered).is_err());
    let wrong_signer = wire::sign(&envelope.payload, &f.directory.path().join("executor")).unwrap();
    assert!(wire::verify_revocation_denial(&anchor, &prepared, &wrong_signer).is_err());
    let mut invalid_claim: serde_json::Value = serde_json::from_str(&envelope.payload).unwrap();
    invalid_claim["current_epoch"] = serde_json::json!(anchor.intent.epoch);
    let signed_invalid = wire::sign(
        &invalid_claim.to_string(),
        &f.directory.path().join("owner"),
    )
    .unwrap();
    assert!(wire::verify_revocation_denial(&anchor, &prepared, &signed_invalid).is_err());
    let mut other = Receiver::open(&f.directory.path().join("other.sqlite")).unwrap();
    let other_prepared =
        wire::prepare(&mut other, &anchor, &f.directory.path().join("executor")).unwrap();
    assert!(wire::verify_revocation_denial(&anchor, &other_prepared, envelope).is_err());
    assert!(
        wire::issue(
            Some(&mut f.origin()),
            &anchor,
            &other_prepared,
            &f.directory.path().join("owner")
        )
        .unwrap_err()
        .downcast_ref::<wire::RevokedStart>()
        .is_none()
    );
    assert!(wire::recover_start(&f.origin(), &anchor, &prepared).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
}

#[test]
fn post_revocation_attribution_is_distinct_from_single_use_denial() {
    let f = Fixture::new();
    let anchor = wire_fixture(&f, 60);
    let owner = f.directory.path().join("owner");
    let prepared = wire::prepare(
        &mut f.receiver(),
        &anchor,
        &f.directory.path().join("executor"),
    )
    .unwrap();
    let baseline =
        wire::observe_before(&anchor, &prepared, &f.directory.path().join("observer")).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
    let original = wire::issue(Some(&mut origin), &anchor, &prepared, &owner).unwrap();
    let consumed = wire::issue(Some(&mut origin), &anchor, &prepared, &owner).unwrap_err();
    assert!(matches!(
        consumed.downcast_ref::<PilotError>(),
        Some(PilotError::Denied)
    ));
    wire::revoke(&mut origin, &anchor, &prepared).unwrap();
    let revoked = wire::issue(Some(&mut origin), &anchor, &prepared, &owner).unwrap_err();
    let envelope = revoked
        .downcast_ref::<wire::RevokedStart>()
        .unwrap()
        .envelope();
    wire::verify_revocation_denial(&anchor, &prepared, envelope).unwrap();
    assert_eq!(
        wire::recover_start(&origin, &anchor, &prepared).unwrap(),
        original
    );
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
}

#[test]
fn origin_recovers_the_exact_committed_start_after_losing_the_issue_output() {
    let f = Fixture::new();
    let anchor = wire_fixture(&f, 4);
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
    assert!(wire::recover_start(&origin, &anchor, &prepared).is_err());
    let original = wire::issue(Some(&mut origin), &anchor, &prepared, &owner).unwrap();
    drop(origin);

    let mut reopened = f.origin();
    let recovered = wire::recover_start(&reopened, &anchor, &prepared).unwrap();
    assert_eq!(original, recovered);
    assert!(wire::issue(Some(&mut reopened), &anchor, &prepared, &owner).is_err());
    let receipt = serde_json::from_slice(&recovered).unwrap();
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &receipt).unwrap(),
        Application::Applied
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &receipt).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
    let remaining = std::time::Duration::from_secs(anchor.expires_at)
        .saturating_sub(std::time::UNIX_EPOCH.elapsed().unwrap());
    std::thread::sleep(remaining);
    assert_eq!(
        wire::recover_start(&reopened, &anchor, &prepared).unwrap(),
        original
    );
    let mut altered_bytes = original;
    altered_bytes.push(b' ');
    reopened
        .0
        .execute(
            "UPDATE authority_wire_start SET envelope = ?1 WHERE id = ?2",
            params![altered_bytes, anchor.intent.id],
        )
        .unwrap();
    assert!(wire::recover_start(&reopened, &anchor, &prepared).is_err());
}

#[test]
fn anchored_reservation_requires_the_same_digest_and_cannot_use_fixture_starts() {
    let f = Fixture::new();
    let anchor = signed_fixture(&f, 60, b"lease 1");
    let mut different_anchor = signed_fixture(&f, 60, b"lease 2");
    different_anchor.valid_from = anchor.valid_from;
    different_anchor.expires_at = anchor.expires_at;
    let prepared = f.receiver().prepare_anchored(&anchor).unwrap();
    let other_prepared = Receiver::open(&f.directory.path().join("other-receiver.sqlite"))
        .unwrap()
        .prepare_anchored(&different_anchor)
        .unwrap();
    let mut origin = f.origin();
    assert!(matches!(
        origin.reserve_anchored(&anchor, &other_prepared),
        Err(PilotError::Denied)
    ));
    origin.reserve_anchored(&anchor, &prepared).unwrap();
    assert!(matches!(
        origin.reserve_anchored(&different_anchor, &other_prepared),
        Err(PilotError::Denied)
    ));
    assert!(matches!(
        request_anchored_start(Some(&mut origin), &different_anchor),
        Err(PilotError::Denied)
    ));
    different_anchor.manifest_digest = anchor.manifest_digest;
    different_anchor.signers_digest = digest(b"other fixture keys");
    assert!(matches!(
        request_anchored_start(Some(&mut origin), &different_anchor),
        Err(PilotError::Denied)
    ));
    different_anchor.signers_digest = anchor.signers_digest;
    different_anchor.expires_at += 60;
    assert!(matches!(
        request_anchored_start(Some(&mut origin), &different_anchor),
        Err(PilotError::Denied)
    ));
    assert!(matches!(
        request_start(Some(&mut origin), &f.intent),
        Err(PilotError::Denied)
    ));
    assert_eq!(
        origin.anchored_state(&anchor).unwrap(),
        AuthorityState::Reserved
    );
}

#[test]
fn anchored_start_persists_across_reconnection_and_the_receiver_writes_once() {
    let f = Fixture::new();
    let anchor = signed_fixture(&f, 60, b"lease");
    let other = signed_fixture(&f, 60, b"modified lease");
    let mut receiver = f.receiver();
    let prepared = receiver.prepare_anchored(&anchor).unwrap();
    let mut origin = f.origin();
    origin.reserve_anchored(&anchor, &prepared).unwrap();
    drop(origin);
    let mut origin = f.origin();
    let start = request_anchored_start(Some(&mut origin), &anchor).unwrap();
    assert!(matches!(
        receiver.apply_anchored(&other, &start),
        Err(PilotError::Denied)
    ));
    assert!(matches!(
        receiver.apply(&f.intent, &start),
        Err(PilotError::Denied)
    ));
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
    assert_eq!(
        receiver.apply_anchored(&anchor, &start).unwrap(),
        Application::Applied
    );
    drop(receiver);
    assert_eq!(
        f.receiver().apply_anchored(&anchor, &start).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
    assert_eq!(
        f.origin().anchored_state(&anchor).unwrap(),
        AuthorityState::Held
    );
    let fixture_readback = observe(&f.intent.target, &f.intent.observer).unwrap();
    assert!(matches!(
        f.origin().reconcile(&f.intent, &fixture_readback),
        Err(PilotError::Denied)
    ));
    assert!(matches!(
        request_anchored_start(Some(&mut f.origin()), &anchor),
        Err(PilotError::Denied)
    ));
}

#[test]
fn anchored_start_denies_offline_and_revoked_authority_without_writing() {
    let f = Fixture::new();
    let anchor = signed_fixture(&f, 60, b"lease");
    let prepared = f.receiver().prepare_anchored(&anchor).unwrap();
    let mut origin = f.origin();
    origin.reserve_anchored(&anchor, &prepared).unwrap();
    assert!(matches!(
        request_anchored_start(None, &anchor),
        Err(PilotError::Offline)
    ));
    origin.revoke_anchored(&anchor).unwrap();
    assert!(matches!(
        request_anchored_start(Some(&mut origin), &anchor),
        Err(PilotError::Denied)
    ));
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
}

#[test]
fn competing_connections_consume_only_one_anchored_start() {
    let f = Fixture::new();
    let anchor = signed_fixture(&f, 60, b"contended lease");
    let prepared = f.receiver().prepare_anchored(&anchor).unwrap();
    let mut first = f.origin();
    first.reserve_anchored(&anchor, &prepared).unwrap();
    let mut second = f.origin();
    let barrier = std::sync::Barrier::new(2);
    let (left, right) = std::thread::scope(|scope| {
        let left = scope.spawn(|| {
            barrier.wait();
            request_anchored_start(Some(&mut first), &anchor)
        });
        let right = scope.spawn(|| {
            barrier.wait();
            request_anchored_start(Some(&mut second), &anchor)
        });
        (left.join().unwrap(), right.join().unwrap())
    });
    assert!(matches!(
        (left, right),
        (Ok(_), Err(PilotError::Denied)) | (Err(PilotError::Denied), Ok(_))
    ));
    assert_eq!(
        f.origin().anchored_state(&anchor).unwrap(),
        AuthorityState::Held
    );
}

#[test]
fn anchored_lease_is_rechecked_both_at_start_and_at_effect() {
    let pending = Fixture::new();
    let launched = Fixture::new();
    let pending_anchor = signed_fixture(&pending, 3, b"pending lease");
    let started_anchor = signed_fixture(&launched, 3, b"started lease");
    let mut pending_origin = pending.origin();
    let mut origin = launched.origin();
    let mut receiver = launched.receiver();
    pending_origin
        .reserve_anchored(
            &pending_anchor,
            &pending
                .receiver()
                .prepare_anchored(&pending_anchor)
                .unwrap(),
        )
        .unwrap();
    origin
        .reserve_anchored(
            &started_anchor,
            &receiver.prepare_anchored(&started_anchor).unwrap(),
        )
        .unwrap();
    let start = request_anchored_start(Some(&mut origin), &started_anchor).unwrap();
    let expires_at = pending_anchor.expires_at.max(started_anchor.expires_at);
    let remaining = std::time::Duration::from_secs(expires_at)
        .saturating_sub(std::time::UNIX_EPOCH.elapsed().unwrap());
    std::thread::sleep(remaining);
    assert!(matches!(
        request_anchored_start(Some(&mut pending_origin), &pending_anchor),
        Err(PilotError::Denied)
    ));
    assert!(matches!(
        receiver.apply_anchored(&started_anchor, &start),
        Err(PilotError::Denied)
    ));
    assert_eq!(fs::read(&pending.intent.target).unwrap(), BASELINE);
    assert_eq!(fs::read(&launched.intent.target).unwrap(), BASELINE);
}

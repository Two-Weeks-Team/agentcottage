use super::*;

const BASELINE: &[u8] = b"# Local rehearsal fixture\n";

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
    replace_exact(Run::Fixture(&f.intent)).unwrap();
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
        valid_from: now - 1,
        expires_at: now + lifetime,
    }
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

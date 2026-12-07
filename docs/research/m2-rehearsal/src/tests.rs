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
    assert!(receiver.begin(&f.intent, &start).unwrap());
    replace_exact(&f.intent).unwrap();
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

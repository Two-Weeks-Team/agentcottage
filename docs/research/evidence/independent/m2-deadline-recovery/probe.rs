#[test]
fn review_request_deadline_preserves_historical_replay_and_current_readback() {
    struct ScratchRun {
        fixture: Fixture,
        anchor: VerifiedAnchor,
        prepared: wire::Envelope,
        start: wire::Envelope,
        start_bytes: Vec<u8>,
        deadline: u64,
    }

    impl ScratchRun {
        fn issue() -> Self {
            let fixture = Fixture::new();
            let mut anchor = wire_fixture(&fixture, 20);
            anchor.start_request_required = true;
            let owner = fixture.directory.path().join("owner");
            let executor = fixture.directory.path().join("executor");
            let observer = fixture.directory.path().join("observer");
            let prepared = wire::prepare(&mut fixture.receiver(), &anchor, &executor).unwrap();
            let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
            let mut origin = fixture.origin();
            wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
            let request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
            let mut request_payload: serde_json::Value =
                serde_json::from_str(&request.payload).unwrap();
            let deadline = request_payload["issued_at"].as_u64().unwrap() + 5;
            assert!(deadline < anchor.expires_at);
            request_payload["expires_at"] = deadline.into();
            let request = wire::sign(&request_payload.to_string(), &executor).unwrap();
            let start_bytes =
                wire::issue_request(Some(&mut origin), &anchor, &prepared, &request, &owner)
                    .unwrap();
            let start: wire::Envelope = serde_json::from_slice(&start_bytes).unwrap();
            let payload: serde_json::Value = serde_json::from_str(&start.payload).unwrap();
            assert_eq!(payload["expires_at"].as_u64(), Some(deadline));
            Self {
                fixture,
                anchor,
                prepared,
                start,
                start_bytes,
                deadline,
            }
        }

        fn assert_original_start(&self) {
            assert_eq!(
                wire::recover_start(&self.fixture.origin(), &self.anchor, &self.prepared).unwrap(),
                self.start_bytes
            );
        }
    }

    fn wait_until(epoch_second: u64) {
        let target = std::time::Duration::from_secs(epoch_second);
        while let Some(remaining) = target.checked_sub(std::time::UNIX_EPOCH.elapsed().unwrap()) {
            if remaining.is_zero() {
                break;
            }
            std::thread::sleep(remaining);
        }
    }

    let early = ScratchRun::issue();
    let applied = wire::apply(&mut early.fixture.receiver(), &early.anchor, &early.start).unwrap();
    assert_eq!(applied, Application::Applied);
    let late = ScratchRun::issue();
    wait_until(early.deadline.max(late.deadline));
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    assert!(now >= early.deadline.max(late.deadline));
    assert!(now < early.anchor.expires_at.min(late.anchor.expires_at));

    let mut unopened = late.fixture.receiver();
    let failure = wire::apply(&mut unopened, &late.anchor, &late.start).unwrap_err();
    assert!(matches!(
        failure.downcast_ref::<PilotError>(),
        Some(PilotError::Denied)
    ));
    let late_phase: String = unopened
        .0
        .query_row(
            "SELECT phase FROM receiver WHERE id = ?1",
            [&late.fixture.intent.id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(late_phase, "prepared");
    assert_eq!(fs::read(&late.fixture.intent.target).unwrap(), BASELINE);
    assert_eq!(
        wire::state(&late.fixture.origin(), &late.anchor, &late.prepared).unwrap(),
        AuthorityState::Held
    );
    late.assert_original_start();
    println!(
        "{}",
        serde_json::json!({"case":"unapplied_after_request_deadline","origin":"held",
        "receiver_phase":late_phase,"target_effects":0,"original_start_recovered":true,
        "first_application_refused":true,"anchor_still_active":true})
    );

    let mut origin = early.fixture.origin();
    assert_eq!(
        wire::state(&origin, &early.anchor, &early.prepared).unwrap(),
        AuthorityState::Held
    );
    assert_eq!(
        wire::apply(&mut early.fixture.receiver(), &early.anchor, &early.start).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&early.fixture.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
    let owner = early.fixture.directory.path().join("owner");
    let observer = early.fixture.directory.path().join("observer");
    let successor = early.fixture.directory.path().join("successor");
    let observed = wire::observe_after(&early.anchor, &early.start, &observer).unwrap();
    let observation: serde_json::Value = serde_json::from_str(&observed.payload).unwrap();
    assert!(observation["issued_at"].as_u64().unwrap() >= early.deadline);
    wire::settle(&mut origin, &early.anchor, &early.start, &observed).unwrap();
    let handoff = wire::authorize_handoff(&origin, &early.anchor, &observed, &owner).unwrap();
    let accepted =
        wire::accept_handoff(&early.anchor, &handoff, HANDOFF_FIXTURE, &successor).unwrap();
    wire::record_handoff(&mut origin, &early.anchor, &handoff, &accepted).unwrap();
    let pair = wire::recover_handoff(&origin, &early.anchor, &observed).unwrap();
    println!(
        "{}",
        serde_json::json!({"case":"applied_after_request_deadline","replay":true,
        "target_effects":u8::from(applied == Application::Applied),"after_read_settled":true,
        "successor_accepted_while_anchor_active":true})
    );

    wait_until(early.anchor.expires_at);
    early.assert_original_start();
    assert_eq!(
        wire::recover_handoff(&origin, &early.anchor, &observed).unwrap(),
        pair
    );
    assert!(wire::authorize_handoff(&origin, &early.anchor, &observed, &owner).is_err());
    let drift = b"# Unrelated scratch fixture content\n";
    fs::write(&early.fixture.intent.target, drift).unwrap();
    assert_eq!(
        wire::apply(&mut early.fixture.receiver(), &early.anchor, &early.start).unwrap(),
        Application::Replay
    );
    assert_eq!(fs::read(&early.fixture.intent.target).unwrap(), drift);
    assert!(wire::observe_after(&early.anchor, &early.start, &observer).is_err());
    assert_eq!(
        wire::state(&origin, &early.anchor, &early.prepared).unwrap(),
        AuthorityState::Settled
    );
    println!(
        "{}",
        serde_json::json!({"case":"expired_anchor_with_fixture_drift","replay":true,
        "additional_target_effects":0,"fixture_drift_preserved":true,"fresh_observation_refused":true,
        "historical_settlement":"settled","historical_start_and_handoff_recovered":true,
        "fresh_handoff_refused":true})
    );
}

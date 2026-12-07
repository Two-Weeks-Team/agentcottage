#[test]
fn review_request_required_anchor_completes_one_effect_and_handoff() {
    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let successor = f.directory.path().join("successor");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    wire::reserve(&mut f.origin(), &anchor, &prepared, &baseline).unwrap();

    let offline_request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    let offline =
        wire::issue_request(None, &anchor, &prepared, &offline_request, &owner).unwrap_err();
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

    let request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    assert_ne!(
        digest(request.payload.as_bytes()),
        digest(offline_request.payload.as_bytes())
    );
    let bytes =
        wire::issue_request(Some(&mut f.origin()), &anchor, &prepared, &request, &owner).unwrap();
    let start: wire::Envelope = serde_json::from_slice(&bytes).unwrap();
    let payload: serde_json::Value = serde_json::from_str(&start.payload).unwrap();
    assert_eq!(
        payload["request_digest"],
        serde_json::json!(digest(request.payload.as_bytes()))
    );
    assert_eq!(
        wire::recover_start(&f.origin(), &anchor, &prepared).unwrap(),
        bytes
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Applied
    );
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
    wire::settle(&mut f.origin(), &anchor, &start, &readback).unwrap();
    assert_eq!(
        wire::state(&f.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Settled
    );

    let handoff = wire::authorize_handoff(&f.origin(), &anchor, &readback, &owner).unwrap();
    let accepted = wire::accept_handoff(&anchor, &handoff, HANDOFF_FIXTURE, &successor).unwrap();
    wire::record_handoff(&mut f.origin(), &anchor, &handoff, &accepted).unwrap();
    let pair = wire::recover_handoff(&f.origin(), &anchor, &readback).unwrap();
    let epoch = wire::revoke(&mut f.origin(), &anchor, &prepared).unwrap();
    let stale_request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    let refusal = wire::issue_request(
        Some(&mut f.origin()),
        &anchor,
        &prepared,
        &stale_request,
        &owner,
    )
    .unwrap_err();
    let signed = refusal
        .downcast_ref::<wire::RevokedStart>()
        .unwrap()
        .envelope();
    assert_eq!(
        wire::verify_revocation_denial(&anchor, &prepared, signed)
            .unwrap()
            .current_epoch,
        epoch
    );
    assert_eq!(
        wire::recover_start(&f.origin(), &anchor, &prepared).unwrap(),
        bytes
    );
    assert_eq!(
        wire::recover_handoff(&f.origin(), &anchor, &readback).unwrap(),
        pair
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );
    println!(
        "{{\"case\":\"request_required_sequence\",\"supplied_offline\":true,\"local_effects\":1,\"receiver_replays\":2,\"observer_settled\":true,\"successor_pair_recovered\":true,\"signed_epoch_denied\":true,\"start_recovered\":true}}"
    );
}

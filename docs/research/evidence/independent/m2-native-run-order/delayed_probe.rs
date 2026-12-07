#[test]
fn review_reconnection_requires_a_fresh_unused_reservation_check() {
    let fixture = Fixture::new();
    let anchor = wire_fixture(&fixture, 60);
    let owner = fixture.directory.path().join("owner");
    let executor = fixture.directory.path().join("executor");
    let observer = fixture.directory.path().join("observer");
    let prepared = wire::prepare(&mut fixture.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    wire::reserve(&mut fixture.origin(), &anchor, &prepared, &baseline).unwrap();

    let before = fs::read(&fixture.intent.target).unwrap();
    assert_eq!(before, BASELINE);
    let unavailable = wire::issue(None, &anchor, &prepared, &owner).unwrap_err();
    assert!(matches!(
        unavailable.downcast_ref::<PilotError>(),
        Some(PilotError::Offline)
    ));
    assert_eq!(
        wire::state(&fixture.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Reserved
    );
    assert!(wire::recover_start(&fixture.origin(), &anchor, &prepared).is_err());

    // Model delayed delivery by explicitly submitting the original preparation once access returns.
    // This uses the local authority and signs no claim about an actual transport queue.
    let delayed = wire::issue(Some(&mut fixture.origin()), &anchor, &prepared, &owner).unwrap();
    assert_eq!(
        wire::state(&fixture.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Held
    );
    let recovered = wire::recover_start(&fixture.origin(), &anchor, &prepared).unwrap();
    assert_eq!(recovered, delayed);
    let subsequent_issue =
        wire::issue(Some(&mut fixture.origin()), &anchor, &prepared, &owner).unwrap_err();
    assert!(matches!(
        subsequent_issue.downcast_ref::<PilotError>(),
        Some(PilotError::Denied)
    ));
    assert_eq!(
        wire::state(&fixture.origin(), &anchor, &prepared).unwrap(),
        AuthorityState::Held
    );
    assert_eq!(fs::read(&fixture.intent.target).unwrap(), before);
    assert_eq!(
        wire::recover_start(&fixture.origin(), &anchor, &prepared).unwrap(),
        delayed
    );

    let start_sha256: String = digest(&delayed)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    println!(
        "M2_DELAYED_START\t{}",
        serde_json::json!({
            "scope": "local_synthetic_delayed_processing",
            "initial_unavailable_origin": "offline",
            "before_reconnection": {"origin_state": "reserved", "recoverable_start": false},
            "after_delayed_processing": {"origin_state": "held", "recoverable_start": true},
            "later_issue": "denied",
            "committed_start_sha256": start_sha256,
            "exact_historical_recovery": true,
            "target_changed": false,
            "actual_transport_queue_observed": false,
        })
    );
}

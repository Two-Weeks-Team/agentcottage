#[test]
fn review_clock_ahead_request_leaves_reserved_authority_untouched() {
    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let preparation = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &preparation, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &preparation, &baseline).unwrap();

    let current = wire::sign_start_request(&anchor, &preparation, &executor).unwrap();
    let mut future_body: serde_json::Value = serde_json::from_str(&current.payload).unwrap();
    let issue_at = future_body["issued_at"].as_u64().unwrap() + 10;
    future_body["issued_at"] = issue_at.into();
    future_body["expires_at"] = (issue_at + 15).into();
    let future = wire::sign(&future_body.to_string(), &executor).unwrap();
    assert!(std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() < issue_at);

    let failure =
        wire::issue_request(Some(&mut origin), &anchor, &preparation, &future, &owner).unwrap_err();
    assert!(matches!(
        failure.downcast_ref::<PilotError>(),
        Some(PilotError::Denied)
    ));
    assert_eq!(
        wire::state(&origin, &anchor, &preparation).unwrap(),
        AuthorityState::Reserved
    );
    assert!(wire::recover_start(&origin, &anchor, &preparation).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);

    let fresh = wire::sign_start_request(&anchor, &preparation, &executor).unwrap();
    let start =
        wire::issue_request(Some(&mut origin), &anchor, &preparation, &fresh, &owner).unwrap();
    assert_eq!(
        wire::recover_start(&origin, &anchor, &preparation).unwrap(),
        start
    );
    assert_eq!(
        wire::state(&origin, &anchor, &preparation).unwrap(),
        AuthorityState::Held
    );
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);

    println!(
        "{{\"case\":\"future_signed_start_request\",\"future_issue_refused\":true,\"state_after_refusal\":\"reserved\",\"start_recoverable_after_refusal\":false,\"later_current_request_issued\":true,\"target_effect_count\":0}}"
    );
}

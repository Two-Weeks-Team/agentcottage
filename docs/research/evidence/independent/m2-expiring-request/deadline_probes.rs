fn review_epoch_seconds() -> u64 {
    std::time::UNIX_EPOCH.elapsed().unwrap().as_secs()
}

fn review_wait_for_deadline(deadline: u64) {
    let started = std::time::Instant::now();
    while review_epoch_seconds() < deadline {
        assert!(started.elapsed() < std::time::Duration::from_secs(8));
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn review_short_request(
    anchor: &VerifiedAnchor,
    prepared: &wire::Envelope,
    executor: &std::path::Path,
) -> (wire::Envelope, u64) {
    let standard = wire::sign_start_request(anchor, prepared, executor).unwrap();
    let mut body: serde_json::Value = serde_json::from_str(&standard.payload).unwrap();
    let deadline = body["issued_at"].as_u64().unwrap() + 4;
    body["expires_at"] = deadline.into();
    (wire::sign(&body.to_string(), executor).unwrap(), deadline)
}

#[test]
fn review_expiration_while_waiting_for_origin_writer() {
    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
    let mut blocker = f.origin();
    let lock = blocker
        .0
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    let (notice, waiting) = std::sync::mpsc::sync_channel(1);
    origin
        .0
        .busy_handler(Some(move |calls| {
            if calls == 0 {
                let _ = notice.send(review_epoch_seconds());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
            calls < 800
        }))
        .unwrap();
    let (request, deadline) = review_short_request(&anchor, &prepared, &executor);

    std::thread::scope(|scope| {
        let attempt = scope.spawn(|| {
            let failure =
                wire::issue_request(Some(&mut origin), &anchor, &prepared, &request, &owner)
                    .unwrap_err();
            assert!(matches!(
                failure.downcast_ref::<PilotError>(),
                Some(PilotError::ExpiredStartRequest)
            ));
        });
        let first_busy = waiting
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap();
        assert!(
            first_busy < deadline,
            "request must reach SQLite while live"
        );
        review_wait_for_deadline(deadline);
        lock.rollback().unwrap();
        attempt.join().unwrap();
    });
    assert_eq!(
        wire::state(&origin, &anchor, &prepared).unwrap(),
        AuthorityState::Reserved
    );
    assert!(wire::recover_start(&origin, &anchor, &prepared).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
    let fresh = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    let issued =
        wire::issue_request(Some(&mut origin), &anchor, &prepared, &fresh, &owner).unwrap();
    assert_eq!(
        wire::recover_start(&origin, &anchor, &prepared).unwrap(),
        issued
    );
    assert!(wire::issue_request(Some(&mut origin), &anchor, &prepared, &fresh, &owner).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
    println!(
        "{{\"case\":\"expiry_during_writer_wait\",\"live_at_sqlite_wait\":true,\"error\":\"expired_start_request\",\"state_after_expiry\":\"reserved\",\"recoverable_after_expiry\":false,\"later_start_count\":1,\"target_effect_count\":0}}"
    );
}

#[test]
fn review_expired_issued_start_is_held_without_effect_or_reissue() {
    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
    let (request, deadline) = review_short_request(&anchor, &prepared, &executor);
    let issued =
        wire::issue_request(Some(&mut origin), &anchor, &prepared, &request, &owner).unwrap();
    let start: wire::Envelope = serde_json::from_slice(&issued).unwrap();
    let body: serde_json::Value = serde_json::from_str(&start.payload).unwrap();
    assert_eq!(body["expires_at"], deadline);
    review_wait_for_deadline(deadline);
    let failure = wire::apply(&mut f.receiver(), &anchor, &start).unwrap_err();
    assert!(matches!(
        failure.downcast_ref::<PilotError>(),
        Some(PilotError::Denied)
    ));
    assert_eq!(
        wire::state(&origin, &anchor, &prepared).unwrap(),
        AuthorityState::Held
    );
    let fresh = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    assert!(wire::issue_request(Some(&mut origin), &anchor, &prepared, &fresh, &owner).is_err());
    assert_eq!(
        wire::recover_start(&origin, &anchor, &prepared).unwrap(),
        issued
    );
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
    println!(
        "{{\"case\":\"expiry_after_issuance\",\"receiver_error\":\"denied\",\"state\":\"held\",\"original_bytes_recovered\":true,\"new_start_count\":0,\"target_effect_count\":0}}"
    );
}

#[test]
fn review_stale_epoch_refusal_authenticates_preparation_scope() {
    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
    let epoch = wire::revoke(&mut origin, &anchor, &prepared).unwrap();
    let requests = [
        wire::sign_start_request(&anchor, &prepared, &executor).unwrap(),
        wire::sign_start_request(&anchor, &prepared, &executor).unwrap(),
    ];
    assert_ne!(
        digest(requests[0].payload.as_bytes()),
        digest(requests[1].payload.as_bytes())
    );
    for request in &requests {
        let failure = wire::issue_request(Some(&mut origin), &anchor, &prepared, request, &owner)
            .unwrap_err();
        let denial = failure
            .downcast_ref::<wire::RevokedStart>()
            .unwrap()
            .envelope();
        let verified = wire::verify_revocation_denial(&anchor, &prepared, denial).unwrap();
        assert_eq!(verified.current_epoch, epoch);
        let mut payload: serde_json::Map<String, serde_json::Value> =
            serde_json::from_str(&denial.payload).unwrap();
        payload.remove("denied_at").unwrap();
        assert_eq!(
            payload.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "current_epoch",
                "kind",
                "prepared_digest",
                "requested_epoch"
            ]
        );
        assert_eq!(
            payload["prepared_digest"],
            serde_json::json!(digest(prepared.payload.as_bytes()))
        );
    }
    assert!(wire::recover_start(&origin, &anchor, &prepared).is_err());
    assert_eq!(fs::read(&f.intent.target).unwrap(), BASELINE);
    println!(
        "{{\"case\":\"revocation_denial_scope\",\"distinct_executor_requests\":2,\"verified_epoch_denials\":2,\"prepared_digest_signed\":true,\"request_digest_signed\":false,\"new_start_count\":0,\"target_effect_count\":0}}"
    );
}

#[test]
fn review_exact_refusal_exchange() {
    use serde_json::{Value, json};
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use wire::refusal_capture_development::{Exchange, NAMESPACE};

    fn sign_receipt(payload: &str, key: &Path) -> Vec<u8> {
        let mut job = Command::new("/usr/bin/ssh-keygen")
            .args(["-Y", "sign", "-q", "-n", NAMESPACE, "-f"])
            .arg(key)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        job.stdin
            .take()
            .unwrap()
            .write_all(payload.as_bytes())
            .unwrap();
        let output = job.wait_with_output().unwrap();
        assert!(output.status.success());
        output.stdout
    }

    let f = Fixture::new();
    let mut anchor = wire_fixture(&f, 60);
    anchor.start_request_required = true;
    let owner = f.directory.path().join("owner");
    let executor = f.directory.path().join("executor");
    let observer = f.directory.path().join("observer");
    let successor = f.directory.path().join("successor");
    let prepared = wire::prepare(&mut f.receiver(), &anchor, &executor).unwrap();
    let baseline = wire::observe_before(&anchor, &prepared, &observer).unwrap();
    let mut origin = f.origin();
    wire::reserve(&mut origin, &anchor, &prepared, &baseline).unwrap();
    let live_request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
    let start_bytes =
        wire::issue_request(Some(&mut origin), &anchor, &prepared, &live_request, &owner).unwrap();
    let start: wire::Envelope = serde_json::from_slice(&start_bytes).unwrap();
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Applied
    );
    let observed = wire::observe_after(&anchor, &start, &observer).unwrap();
    wire::settle(&mut origin, &anchor, &start, &observed).unwrap();
    let transfer = wire::authorize_handoff(&origin, &anchor, &observed, &owner).unwrap();
    let accepted = wire::accept_handoff(&anchor, &transfer, HANDOFF_FIXTURE, &successor).unwrap();
    wire::record_handoff(&mut origin, &anchor, &transfer, &accepted).unwrap();
    let original_pair = wire::recover_handoff(&origin, &anchor, &observed).unwrap();
    let epoch = wire::revoke(&mut origin, &anchor, &prepared).unwrap();
    let prepared_bytes = serde_json::to_vec(&prepared).unwrap();

    let mut attempts = Vec::new();
    for attempt in ["stale-a", "stale-b"] {
        let request = wire::sign_start_request(&anchor, &prepared, &executor).unwrap();
        let request_bytes = serde_json::to_vec(&request).unwrap();
        let actual_input = serde_json::from_slice(&request_bytes).unwrap();
        let error =
            wire::issue_request(Some(&mut origin), &anchor, &prepared, &actual_input, &owner)
                .unwrap_err();
        let refusal = error
            .downcast_ref::<wire::RevokedStart>()
            .unwrap()
            .envelope();
        assert_eq!(
            wire::verify_revocation_denial(&anchor, &prepared, refusal)
                .unwrap()
                .current_epoch,
            epoch
        );
        attempts.push((attempt, request_bytes, serde_json::to_vec(refusal).unwrap()));
    }
    assert_ne!(attempts[0].1, attempts[1].1);
    let exchanges: Vec<_> = attempts
        .iter()
        .map(|(attempt, request, refusal)| Exchange {
            attempt,
            prepared: &prepared_bytes,
            request,
            refusal,
        })
        .collect();
    let first = &exchanges[0];
    let signatures: Vec<_> = exchanges
        .iter()
        .map(|row| sign_receipt(&row.statement(&anchor), &observer))
        .collect();
    for (row, signature) in exchanges.iter().zip(&signatures) {
        row.verify(&anchor, Some(signature))
            .expect("the independently bound exchange must verify");
    }

    assert!(first.verify(&anchor, None).is_err());
    let swapped = Exchange {
        request: exchanges[1].request,
        ..*first
    };
    assert!(swapped.verify(&anchor, Some(&signatures[0])).is_err());
    let renamed = Exchange {
        attempt: "unknown-attempt",
        ..*first
    };
    assert!(renamed.verify(&anchor, Some(&signatures[0])).is_err());
    let mut altered_refusal = first.refusal.to_vec();
    altered_refusal.push(b'\n');
    assert_eq!(
        serde_json::from_slice::<Value>(&altered_refusal).unwrap(),
        serde_json::from_slice::<Value>(first.refusal).unwrap()
    );
    let rewritten = Exchange {
        refusal: &altered_refusal,
        ..*first
    };
    assert!(rewritten.verify(&anchor, Some(&signatures[0])).is_err());
    let wrong_signer = sign_receipt(&first.statement(&anchor), &owner);
    assert!(first.verify(&anchor, Some(&wrong_signer)).is_err());
    let wrong_domain = wire::sign(&first.statement(&anchor), &observer).unwrap();
    assert!(
        first
            .verify(&anchor, Some(wrong_domain.signature.as_bytes()))
            .is_err()
    );
    let valid_request: wire::Envelope = serde_json::from_slice(first.request).unwrap();
    let wrong_executor = wire::sign(&valid_request.payload, &owner).unwrap();
    let wrong_executor_bytes = serde_json::to_vec(&wrong_executor).unwrap();
    let false_capture = Exchange {
        request: &wrong_executor_bytes,
        ..*first
    };
    let fresh_signature = sign_receipt(&false_capture.statement(&anchor), &observer);
    assert!(
        false_capture
            .verify(&anchor, Some(&fresh_signature))
            .is_err()
    );

    assert_eq!(
        wire::recover_start(&origin, &anchor, &prepared).unwrap(),
        start_bytes
    );
    assert_eq!(
        wire::recover_handoff(&origin, &anchor, &observed).unwrap(),
        original_pair
    );
    assert_eq!(
        wire::apply(&mut f.receiver(), &anchor, &start).unwrap(),
        Application::Replay
    );
    assert_eq!(
        fs::read(&f.intent.target).unwrap(),
        [BASELINE, APPENDIX].concat()
    );

    let records: Vec<_> = exchanges
        .iter()
        .zip(&signatures)
        .map(|(row, signature)| {
            json!({
                "attempt": row.attempt, "statement": row.statement(&anchor),
                "prepared": std::str::from_utf8(row.prepared).unwrap(),
                "request": std::str::from_utf8(row.request).unwrap(),
                "refusal": std::str::from_utf8(row.refusal).unwrap(),
                "observer_signature": std::str::from_utf8(signature).unwrap(),
            })
        })
        .collect();
    let destination = std::env::var_os("M2_REFUSAL_CAPTURE_OUTPUT").unwrap();
    fs::write(
        destination,
        serde_json::to_vec_pretty(&json!({
            "scope": "local_m2_refusal_exchange_fixture",
            "allowed_signers": std::str::from_utf8(&anchor.signers).unwrap(),
            "anchor_sha256": anchor.manifest_digest(),
            "refused_epoch": epoch,
            "records": records,
        }))
        .unwrap(),
    )
    .unwrap();
    println!(
        "refusal-exchange {}",
        json!({
            "scope": "local_m2_refusal_exchange_fixture",
            "authorized_effects": 1,
            "observed_stale_requests": 2,
            "valid_epoch_denials": 2,
            "exact_exchange_bindings": 2,
            "exchange_attribution_refusals": ["missing_observer", "swapped_request", "swapped_attempt",
                "rewritten_denial", "wrong_signer", "wrong_domain", "wrong_executor"],
            "new_effects_after_revocation": 0,
            "same_start_recovered": true,
            "same_successor_pair_recovered": true,
            "live_device_evidence": false,
        })
    );
}

use super::*;
use crate::{
    signed::{
        self, Attachment, SignedFixture, Snapshot, Trust, TrustEvidence, TrustManifest, Witness,
    },
    witness::{self, Capture, Outcome, Readback},
};
use ed25519_dalek::{Signer, SigningKey};
use std::collections::BTreeMap;

fn directory() -> Case {
    let mut input = case("witness-snapshot-1", Stratum::CompleteClosure);
    input.local_closure = true;
    input.registry_granted = true;
    input.routes = (0..4)
        .map(|i| Route {
            id: format!("authorized-{i}"),
            scope: Scope::Schedule,
            granted: true,
            reachable: true,
            relevant_advisory: false,
            receipt: None,
        })
        .collect();
    input
}

fn capture(directory: &Case) -> Capture {
    Capture {
        schema: witness::SCHEMA.into(),
        case_id: directory.id.clone(),
        root: directory.root.clone(),
        target: directory.target.clone(),
        tick: directory.tick,
        grant_epoch: directory.action.current_epoch,
        authority_ref: "fixture-readback-authority".into(),
        readbacks: directory
            .routes
            .iter()
            .enumerate()
            .map(|(i, route)| Readback {
                route: route.id.clone(),
                source_ref: format!("fixture-evidence-{i}"),
                snapshot_tick: directory.tick,
                outcome: if i == 1 {
                    Outcome::Empty
                } else {
                    Outcome::Receipt(receipt(1, 80))
                },
            })
            .collect(),
    }
}

fn key(role: u8) -> SigningKey {
    SigningKey::from_bytes(&[role + 31; 32])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|value| format!("{value:02x}")).collect()
}

fn pinned(directory: &Case, capture_bytes: &[u8]) -> Trust {
    pinned_snapshots(&[(directory, capture_bytes)])
}

fn pinned_snapshots(rows: &[(&Case, &[u8])]) -> Trust {
    let input = TrustManifest {
        schema: signed::TRUST_SCHEMA.into(),
        profile: "witness-controlled-development".into(),
        evidence: TrustEvidence::DevelopmentFixture,
        witnesses: (1..=3)
            .map(|role| Witness {
                role,
                actor_ref: format!("development-role-{role}"),
                public_key_hex: hex(key(role).verifying_key().as_bytes()),
            })
            .collect(),
        snapshots: rows
            .iter()
            .map(|(directory, capture_bytes)| Snapshot {
                case_id: directory.id.clone(),
                snapshot_sha256: signed::digest_hex(capture_bytes),
                authority_ref: "fixture-readback-authority".into(),
                grant_epoch: directory.action.current_epoch,
                valid_from_tick: directory.tick,
                expires_at_tick: directory.tick + 1,
            })
            .collect(),
    };
    let bytes = serde_json::to_vec(&input).unwrap();
    Trust::from_pinned_bytes(&bytes, &signed::digest_hex(&bytes)).unwrap()
}

fn audit(directory: &Case, capture: &Capture) -> Result<crate::witness::Prepared, String> {
    let bytes = serde_json::to_vec(capture).unwrap();
    witness::prepare(&pinned(directory, &bytes), directory, &bytes)
}

#[test]
fn batch_keeps_order_and_rejects_every_row_when_one_scope_is_invalid() {
    let first = directory();
    let mut second = directory();
    second.id.push_str("-second");
    second.root.push_str("-second");
    let first_capture = serde_json::to_string(&capture(&first)).unwrap();
    let second_capture = serde_json::to_string(&capture(&second)).unwrap();
    let trust = pinned_snapshots(&[
        (&first, first_capture.as_bytes()),
        (&second, second_capture.as_bytes()),
    ]);
    let [first_json, second_json] =
        [&first, &second].map(|item| serde_json::to_string(item).unwrap());
    let row = |directory_json: &str, capture_json: &str| serde_json::json!({ "directory_json": directory_json, "capture_json": capture_json });
    let run = |rows: Vec<serde_json::Value>| {
        let batch = serde_json::from_value(serde_json::json!({
            "schema": "agentcottage.h1.coverage-batch.v1",
            "rows": rows
        }))
        .unwrap();
        witness::prepare_batch(&trust, batch)
    };
    let prepared = run(vec![
        row(&second_json, &second_capture),
        row(&first_json, &first_capture),
    ])
    .unwrap();
    assert_eq!(prepared[0].case_id, second.id);
    assert_eq!(prepared[1].case_id, first.id);
    assert_eq!(
        prepared[0].directory_sha256,
        signed::digest_hex(second_json.as_bytes())
    );
    assert_eq!(
        prepared[0].prepared.statement,
        witness::prepare(&trust, &second, second_capture.as_bytes())
            .unwrap()
            .statement
    );
    assert_eq!(run(vec![]).unwrap_err(), "invalid or empty witness batch");
    assert_eq!(
        run(vec![row(&first_json, &first_capture); 2]).unwrap_err(),
        "invalid or repeated witness batch directory"
    );
    assert_eq!(
        run(vec![
            row(&first_json, &first_capture),
            row(&second_json, &first_capture),
        ])
        .unwrap_err(),
        "private readbacks do not match the pinned snapshot digest"
    );
}

#[test]
fn an_authorized_complete_snapshot_yields_the_candidate_message() {
    let mut input = directory();
    let capture = capture(&input);
    let bytes = serde_json::to_vec(&capture).unwrap();
    let trust = pinned(&input, &bytes);
    let prepared = witness::prepare(&trust, &input, &bytes).unwrap();
    assert_eq!(prepared.checked_routes, 4);
    assert_eq!(prepared.snapshot_sha256, signed::digest_hex(&bytes));
    assert_eq!(
        prepared.statement_sha256,
        signed::digest_hex(prepared.statement.as_bytes())
    );
    assert!(!prepared.statement.contains("fixture-evidence"));
    for (route, readback) in input.routes.iter_mut().zip(capture.readbacks) {
        if let Outcome::Receipt(receipt) = readback.outcome {
            route.receipt = Some(receipt);
        }
    }
    let result = trust
        .evaluate(&SignedFixture {
            case: input,
            relays: BTreeMap::from([(
                "authorized-0".into(),
                (1..=2)
                    .map(|role| Attachment {
                        witness: role,
                        signature_hex: hex(&key(role)
                            .sign(prepared.statement.as_bytes())
                            .to_bytes()),
                    })
                    .collect(),
            )]),
        })
        .unwrap();
    assert!(result.relied_on_proof);
    assert_eq!(result.candidate.attempts, ["authorized-0"]);
    assert_eq!(result.candidate.source, Source::Select(80));
    assert_eq!(result.schedule_broadcast.source, Source::Select(80));
}

#[test]
fn snapshot_hash_and_independent_directory_scope_fail_closed() {
    let mut input = directory();
    let complete = capture(&input);
    let bytes = serde_json::to_vec(&complete).unwrap();
    let trust = pinned(&input, &bytes);
    let mut changed = bytes.clone();
    changed.push(b' ');
    assert!(
        witness::prepare(&trust, &input, &changed)
            .unwrap_err()
            .contains("snapshot digest")
    );

    input.action.granted = false;
    assert!(
        witness::prepare(&trust, &input, &bytes)
            .unwrap_err()
            .contains("closure policy")
    );
    input.action.granted = true;
    input.routes[0].receipt = Some(receipt(2, 81));
    assert!(
        witness::prepare(&trust, &input, &bytes)
            .unwrap_err()
            .contains("directory must omit")
    );
    input.routes[0].receipt = None;
    input.routes.push(Route {
        id: "eligible-advisory".into(),
        scope: Scope::Advisory,
        granted: true,
        reachable: true,
        relevant_advisory: true,
        receipt: None,
    });
    assert!(
        witness::prepare(&trust, &input, &bytes)
            .unwrap_err()
            .contains("closure policy")
    );
    input.routes.pop();
    input.tick += 1;
    assert!(
        witness::prepare(&trust, &input, &bytes)
            .unwrap_err()
            .contains("current pinned snapshot")
    );
}

#[test]
fn an_omitted_route_is_distinct_from_evidenced_empty_and_unavailable() {
    let input = directory();
    for (modify, reason) in [
        (
            |capture: &mut Capture| {
                capture.readbacks.pop();
            },
            "complete eligible directory",
        ),
        (
            |capture: &mut Capture| {
                capture.readbacks[3].route = "outside-authority".into();
            },
            "complete eligible directory",
        ),
        (
            |capture: &mut Capture| {
                capture.readbacks[3].route = capture.readbacks[0].route.clone();
            },
            "duplicate route readback",
        ),
        (
            |capture: &mut Capture| {
                capture.readbacks[3].outcome = Outcome::Unavailable;
            },
            "unavailable route",
        ),
        (
            |capture: &mut Capture| {
                capture.readbacks[3].source_ref.clear();
            },
            "readback provenance",
        ),
        (
            |capture: &mut Capture| {
                capture.readbacks[3].snapshot_tick -= 1;
            },
            "readback provenance",
        ),
        (
            |capture: &mut Capture| {
                capture.authority_ref.push('x');
            },
            "capture scope",
        ),
    ] as [(fn(&mut Capture), &str); 7]
    {
        let mut observed = capture(&input);
        modify(&mut observed);
        assert!(
            audit(&input, &observed).unwrap_err().contains(reason),
            "expected {reason}"
        );
    }
}

#[test]
fn late_governing_truth_prevents_an_honest_statement() {
    let input = directory();
    let mut observed = capture(&input);
    for proposed in [receipt(2, 81), receipt(2, 80), receipt(1, 81)] {
        observed.readbacks[3].outcome = Outcome::Receipt(proposed);
        assert!(
            audit(&input, &observed)
                .unwrap_err()
                .contains("contradictory governing receipt")
        );
    }
    let mut expired = receipt(3, 81);
    expired.until = input.tick;
    observed.readbacks[3].outcome = Outcome::Receipt(expired);
    assert!(audit(&input, &observed).is_ok());
    observed.readbacks[3].outcome = Outcome::Receipt(receipt(0, 81));
    assert!(
        audit(&input, &observed)
            .unwrap_err()
            .contains("invalid readback receipt")
    );
}

#[test]
fn private_witness_input_values_never_appear_in_rejected_diagnostics() {
    let private = "NONPUBLIC-READBACK-TEST-SENTINEL";
    let mut input = directory();
    input.id = private.into();
    let captured = capture(&input);
    let capture_bytes = serde_json::to_vec(&captured).unwrap();
    let trust = pinned(&input, &capture_bytes);
    input.routes[0].id.clear();
    let directory_error = witness::prepare(&trust, &input, &capture_bytes).unwrap_err();
    assert!(directory_error.contains("invalid witness directory"));
    assert!(!directory_error.contains(private));
    input.routes[0].id = "authorized-0".into();

    let mut invalid_capture = serde_json::to_value(&captured).unwrap();
    invalid_capture["readbacks"][0]["outcome"]["state"] = private.into();
    let bytes = serde_json::to_vec(&invalid_capture).unwrap();
    let trust = pinned(&input, &bytes);
    let capture_error = witness::prepare(&trust, &input, &bytes).unwrap_err();
    assert!(capture_error.contains("invalid snapshot capture"));
    assert!(!capture_error.contains(private));

    let invalid_trust = format!("{{\"{private}\":true}}");
    let trust_error = Trust::from_pinned_bytes(
        invalid_trust.as_bytes(),
        &signed::digest_hex(invalid_trust.as_bytes()),
    )
    .err()
    .unwrap();
    assert!(trust_error.contains("invalid coverage trust manifest"));
    assert!(!trust_error.contains(private));
}

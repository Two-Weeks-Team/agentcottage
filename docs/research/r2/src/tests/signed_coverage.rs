use super::*;
use crate::signed::{
    self, Attachment, SignedFixture, Snapshot, Trust, TrustEvidence, TrustManifest, Witness,
};
use ed25519_dalek::{Signer, SigningKey};
use std::collections::BTreeMap;

fn profile() -> TrustManifest {
    TrustManifest {
        schema: signed::TRUST_SCHEMA.into(),
        profile: "public-signed-coverage".into(),
        evidence: TrustEvidence::DevelopmentFixture,
        witnesses: (1..=3)
            .map(|role| Witness {
                role,
                actor_ref: format!("isolated-test-witness-{role}"),
                public_key_hex: hex(key(role).verifying_key().as_bytes()),
            })
            .collect(),
        snapshots: Vec::new(),
    }
}

fn key(role: u8) -> SigningKey {
    // Public and predictable test seed. It is never an enrolled actor key.
    SigningKey::from_bytes(&[role; 32])
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|value| format!("{value:02x}")).collect()
}

fn frozen(manifest: &TrustManifest) -> (Trust, String) {
    let bytes = serde_json::to_vec(manifest).unwrap();
    let pin = signed::digest_hex(&bytes);
    (Trust::from_pinned_bytes(&bytes, &pin).unwrap(), pin)
}

#[derive(serde::Serialize)]
struct OracleMessage<'a> {
    domain: &'static str,
    profile: &'a str,
    trust_sha256: &'a str,
    case_id: &'a str,
    root: &'a str,
    target: &'a str,
    snapshot_sha256: &'a str,
    tick: u32,
    valid_from_tick: u32,
    expires_at_tick: u32,
    grant_epoch: u32,
    revision: u32,
    day: u16,
    schedule_routes: Vec<&'a str>,
}

fn sign(
    input: &Case,
    manifest: &TrustManifest,
    snapshot: &Snapshot,
    pin: &str,
    role: u8,
) -> Attachment {
    let local = input.local.as_ref().unwrap();
    let bytes = serde_json::to_vec(&OracleMessage {
        domain: "agentcottage.h1.complete-coverage.v1",
        profile: &manifest.profile,
        trust_sha256: pin,
        case_id: &input.id,
        root: &input.root,
        target: &input.target,
        snapshot_sha256: &snapshot.snapshot_sha256,
        tick: input.tick,
        valid_from_tick: snapshot.valid_from_tick,
        expires_at_tick: snapshot.expires_at_tick,
        grant_epoch: snapshot.grant_epoch,
        revision: local.revision,
        day: local.day,
        schedule_routes: input
            .routes
            .iter()
            .filter(|route| route.granted && route.reachable && route.scope == Scope::Schedule)
            .map(|route| route.id.as_str())
            .collect(),
    })
    .unwrap();
    Attachment {
        witness: role,
        signature_hex: hex(&key(role).sign(&bytes).to_bytes()),
    }
}

fn world(index: usize, width: usize, late_revision: Option<u32>) -> SignedFixture {
    let mut input = case(&format!("signed-root-{index}"), Stratum::CompleteClosure);
    input.local_closure = true;
    input.registry_granted = true;
    input.routes = (0..width)
        .map(|i| Route {
            id: format!("route-{i}"),
            scope: Scope::Schedule,
            granted: true,
            reachable: true,
            relevant_advisory: false,
            receipt: Some(match (i == width - 1, late_revision) {
                (true, Some(revision)) => receipt(revision, 81),
                _ => receipt(1, 80),
            }),
        })
        .collect();
    SignedFixture {
        case: input,
        relays: BTreeMap::new(),
    }
}

fn snapshot(input: &Case) -> Snapshot {
    Snapshot {
        case_id: input.id.clone(),
        snapshot_sha256: signed::digest_hex(
            format!("sealed development snapshot for {}", input.id).as_bytes(),
        ),
        authority_ref: format!("fixture-snapshot-record-{}", input.id),
        grant_epoch: input.action.current_epoch,
        valid_from_tick: input.tick,
        expires_at_tick: input.tick + 1,
    }
}

#[test]
fn signed_witnesses_reproduce_each_frozen_relay_erasure_profile() {
    let mut worlds: Vec<_> = [1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4]
        .into_iter()
        .enumerate()
        .map(|(i, width)| world(i, width, None))
        .collect();
    for (index, input) in worlds.iter_mut().take(8).enumerate() {
        input.case.local_closure = false;
        input.case.routes[0].receipt = Some(receipt(if index < 4 { 2 } else { 1 }, 81));
    }
    let mut manifest = profile();
    manifest.snapshots = worlds
        .iter()
        .skip(8)
        .map(|input| snapshot(&input.case))
        .collect();
    let (trust, pin) = frozen(&manifest);
    for absent in 1..=3 {
        let signed_sets: Vec<_> = worlds
            .iter()
            .skip(8)
            .zip(&manifest.snapshots)
            .map(|(input, anchor)| {
                (1..=3)
                    .filter(|&role| role != absent)
                    .map(|role| sign(&input.case, &manifest, anchor, &pin, role))
                    .collect::<Vec<_>>()
            })
            .collect();
        for mask in 0_u8..16 {
            let mut candidate_contacts = 0;
            let mut baseline_contacts = 0;
            for (index, input) in worlds.iter_mut().enumerate() {
                input.relays.clear();
                if index >= 8 {
                    let relay = usize::from(mask & (1 << (index - 8)) != 0);
                    input.relays.insert(
                        input.case.routes[relay].id.clone(),
                        signed_sets[index - 8].clone(),
                    );
                }
                let result = trust.evaluate(input).unwrap();
                let expected = match index {
                    0..=3 => Source::Select(81),
                    4..=7 => Source::HoldConflict,
                    _ => Source::Select(80),
                };
                assert_eq!(result.candidate.source, expected, "root {index}");
                assert_eq!(
                    result.schedule_broadcast.source, expected,
                    "control root {index}"
                );
                assert_eq!(result.relied_on_proof, index >= 8);
                assert_eq!(result.checks.len(), if index >= 8 { 2 } else { 0 });
                assert!(result.checks.iter().all(|check| check.verified));
                candidate_contacts += result.candidate.attempts.len();
                baseline_contacts += result.schedule_broadcast.attempts.len();
            }
            assert_eq!(baseline_contacts, 26);
            assert_eq!(candidate_contacts, 16 + mask.count_ones() as usize);
            if absent == 1 {
                println!("H1_SIGNED\t{mask:04b}\t{candidate_contacts}\t{baseline_contacts}");
            }
        }
    }
}

#[test]
fn a_reused_role_or_another_snapshot_cannot_make_a_valid_pair() {
    let mut input = world(2, 4, Some(2));
    let mut manifest = profile();
    manifest.snapshots.push(snapshot(&input.case));
    let (trust, pin) = frozen(&manifest);
    let anchor = &manifest.snapshots[0];
    let one = sign(&input.case, &manifest, anchor, &pin, 1);
    let mut other_snapshot = anchor.clone();
    other_snapshot.snapshot_sha256 = "aa".repeat(32);
    let wrong = sign(&input.case, &manifest, &other_snapshot, &pin, 2);
    let mut alias = one.clone();
    alias.witness = 3;
    input
        .relays
        .insert("route-0".into(), vec![one.clone(), wrong]);
    input.relays.insert("route-1".into(), vec![one, alias]);
    let trace = trust.evaluate(&input).unwrap();
    assert_eq!(trace.candidate.source, Source::Select(81));
    assert_eq!(trace.candidate.attempts.len(), 4);
    assert_eq!(
        trace.checks.iter().filter(|check| check.verified).count(),
        2
    );
    assert!(!trace.relied_on_proof);

    // Two signatures over a false but correctly scoped statement still work.
    input.relays.clear();
    input.relays.insert(
        "route-0".into(),
        vec![
            sign(&input.case, &manifest, anchor, &pin, 1),
            sign(&input.case, &manifest, anchor, &pin, 2),
        ],
    );
    let trace = trust.evaluate(&input).unwrap();
    assert!(trace.relied_on_proof);
    assert_eq!(trace.candidate.source, Source::Select(80));
    assert_eq!(trace.candidate.confirmation.as_ref().unwrap().day, 80);
    assert_eq!(trace.schedule_broadcast.source, Source::Select(81));
}

#[test]
fn grant_and_directory_changes_and_expired_snapshots_force_safe_fallback() {
    let mut input = world(3, 4, None);
    let mut manifest = profile();
    manifest.snapshots.push(snapshot(&input.case));
    let (trust, pin) = frozen(&manifest);
    let sign_pair = [1, 2]
        .map(|role| sign(&input.case, &manifest, &manifest.snapshots[0], &pin, role))
        .to_vec();
    input.relays.insert("route-0".into(), sign_pair);
    assert_eq!(trust.evaluate(&input).unwrap().candidate.attempts.len(), 1);

    input.case.routes.swap(1, 2);
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.attempts.len(), 4);
    assert!(result.checks.iter().all(|check| !check.verified));
    input.case.routes.swap(1, 2);

    input.case.target.push_str("/another-target");
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.attempts.len(), 4);
    assert_eq!(
        result.checks.iter().filter(|check| check.verified).count(),
        0
    );
    input.case.target = "development-target".into();

    input.case.tick += 1;
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.attempts.len(), 4);
    assert!(result.checks.is_empty());

    input.case.tick -= 1;
    input.case.action.epoch += 1;
    input.case.action.current_epoch += 1;
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.attempts.len(), 4);
    assert!(result.checks.is_empty());
    input.case.action.epoch -= 1;
    input.case.action.current_epoch -= 1;

    input.case.routes[0].receipt = Some(receipt(2, 81));
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.source, Source::Select(81));
    assert_eq!(result.candidate.attempts.len(), 4);
    assert!(result.checks.iter().all(|check| check.verified));
    input.case.routes[0].receipt = Some(receipt(1, 80));

    let good = input.relays["route-0"][1].signature_hex.clone();
    input.relays.get_mut("route-0").unwrap()[1].signature_hex = "ff".repeat(64);
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.attempts.len(), 4);
    assert_eq!(
        result.checks.iter().filter(|check| check.verified).count(),
        1
    );
    input.relays.get_mut("route-0").unwrap()[1].signature_hex = good;

    input.case.action.granted = false;
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.grant, Grant::Refused);
    assert!(result.candidate.attempts.is_empty() && result.checks.is_empty());
    input.case.action.granted = true;

    input.case.routes[0].granted = false;
    let result = trust.evaluate(&input).unwrap();
    assert_eq!(result.candidate.attempts.len(), 3);
    assert!(result.checks.is_empty());
}

#[test]
fn pinned_roster_rejects_key_alias_and_weak_key_and_duplicate_actor() {
    let consistent = profile();
    let mut duplicate = consistent.clone();
    duplicate.witnesses[1].public_key_hex = duplicate.witnesses[0].public_key_hex.clone();
    let mut same_actor = consistent.clone();
    same_actor.witnesses[1].actor_ref = same_actor.witnesses[0].actor_ref.clone();
    let mut weak = consistent.clone();
    weak.witnesses[0].public_key_hex = format!("01{}", "00".repeat(31));
    for bad in [duplicate, same_actor, weak] {
        let bytes = serde_json::to_vec(&bad).unwrap();
        assert!(Trust::from_pinned_bytes(&bytes, &signed::digest_hex(&bytes)).is_err());
    }
    let approved = serde_json::to_vec(&consistent).unwrap();
    assert!(Trust::from_pinned_bytes(&approved, &"00".repeat(32)).is_err());
}

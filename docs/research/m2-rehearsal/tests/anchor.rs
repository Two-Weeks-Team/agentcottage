use agentcottage_m2_rehearsal::{APPENDIX, anchor, digest};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

const ROLES: [&str; 4] = ["owner", "executor", "observer", "successor"];
const NAMESPACE: &str = "agentcottage-m2-anchor-v1";

fn verify(directory: &Path, pin: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_m2-verify-anchor"))
        .arg(directory.join("anchor.json"))
        .arg(directory.join("allowed_signers"))
        .arg(pin)
        .arg(directory)
        .output()
        .unwrap()
}

fn pin_for(bytes: &[u8]) -> String {
    digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn assert_denied(directory: &Path, pin: &str, reason: &str) {
    let result = verify(directory, pin);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(reason),
        "expected {reason:?}, received {stderr}"
    );
    assert!(result.stdout.is_empty());
}

fn sign(directory: &Path, anchor: &Value) {
    let manifest = directory.join("anchor.json");
    fs::write(&manifest, serde_json::to_vec(anchor).unwrap()).unwrap();
    for role in ROLES {
        let result = Command::new("/usr/bin/ssh-keygen")
            .args(["-Y", "sign", "-q", "-n", NAMESPACE, "-f"])
            .arg(directory.join(role))
            .arg(&manifest)
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result);
        fs::rename(
            directory.join("anchor.json.sig"),
            directory.join(format!("{role}.sig")),
        )
        .unwrap();
    }
}

fn assert_wire_denied(
    directory: &Path,
    pin: &str,
    operation: &str,
    database: &Path,
    inputs: &[&Path],
    reason: &str,
) {
    let mut arguments = vec![database];
    arguments.extend_from_slice(inputs);
    let result = run_wire(directory, pin, operation, &arguments);
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(reason),
        "expected {reason:?}, received {stderr}"
    );
    assert!(result.stdout.is_empty());
}

fn run_wire(directory: &Path, pin: &str, operation: &str, inputs: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_m2-wire"))
        .arg(operation)
        .arg(directory)
        .arg(pin)
        .args(inputs)
        .output()
        .unwrap()
}

fn wire_stdout(directory: &Path, pin: &str, operation: &str, inputs: &[&Path]) -> Vec<u8> {
    let result = run_wire(directory, pin, operation, inputs);
    assert!(result.status.success(), "{operation}: {result:?}");
    assert!(result.stderr.is_empty());
    result.stdout
}

fn check_signed_journal_pair(root: &Path, pin: &str, legacy: &Value) {
    let root = root.canonicalize().unwrap();
    let origin = root.join("origin.sqlite");
    let receiver = root.join("receiver.sqlite");
    let alternate = root.join("alternate.sqlite");
    let envelope = root.join("dummy-envelope.json");
    fs::write(&envelope, br#"{"payload":"","signature":""}"#).unwrap();
    assert_wire_denied(
        &root,
        pin,
        "reserve",
        &origin,
        &[&envelope, &envelope],
        "no signed journal pair",
    );
    assert!(!origin.exists());

    let mut bound = legacy.clone();
    bound["journals"] = json!({"origin": origin, "receiver": receiver});
    sign(&root, &bound);
    assert!(verify(&root, pin).status.success());
    for wrong in [&alternate, &receiver] {
        assert_wire_denied(
            &root,
            pin,
            "reserve",
            wrong,
            &[&envelope, &envelope],
            "differs from the signed role path",
        );
        assert!(!wrong.exists());
    }
    assert_wire_denied(
        &root,
        pin,
        "apply",
        &origin,
        &[&envelope],
        "differs from the signed role path",
    );
    assert_wire_denied(
        &root,
        pin,
        "recover-handoff",
        &receiver,
        &[&envelope],
        "differs from the signed role path",
    );
    assert!(!origin.exists());
    assert!(!receiver.exists());

    let elsewhere = root.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let alias = root.join("alias");
    std::os::unix::fs::symlink(&elsewhere, &alias).unwrap();
    bound["journals"]["origin"] = json!(alias.join("origin.sqlite"));
    sign(&root, &bound);
    assert_wire_denied(
        &root,
        pin,
        "reserve",
        &alias.join("origin.sqlite"),
        &[&envelope, &envelope],
        "signed journal path is not canonical on this host",
    );
    assert!(!elsewhere.join("origin.sqlite").exists());

    for invalid in [
        json!("relative.sqlite"),
        json!(root.join("../origin.sqlite")),
        json!(receiver),
        json!(format!(
            "{}/origin.sqlite",
            legacy["canonical_worktree"].as_str().unwrap()
        )),
    ] {
        bound["journals"]["origin"] = invalid;
        sign(&root, &bound);
        assert_denied(
            &root,
            pin,
            "distinct absolute canonical journal paths outside the target checkout",
        );
    }
    sign(&root, legacy);
}

fn fixture(root: &Path, now: u64) -> (String, Value) {
    let mut signers = String::new();
    for role in ROLES {
        let result = Command::new("/usr/bin/ssh-keygen")
            .args(["-q", "-t", "ed25519", "-N", "", "-f"])
            .arg(root.join(role))
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result);
        let key = fs::read_to_string(root.join(format!("{role}.pub"))).unwrap();
        let key = key
            .split_ascii_whitespace()
            .take(2)
            .collect::<Vec<_>>()
            .join(" ");
        signers.push_str(&format!("{role} {key}\n"));
    }
    let allowed = root.join("allowed_signers");
    fs::write(&allowed, &signers).unwrap();
    let pin = pin_for(signers.as_bytes());
    let anchor = json!({
        "schema": NAMESPACE,
        "case_id": "agentcottage-native-m2-v1",
        "environment": "MacMiniHome",
        "host_binding": "5aa91194-1ef1-484d-9cee-f493ee09cfa3",
        "worktree_id": "identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0",
        "canonical_worktree": "/Users/centisgood/orca/workspaces/agentcottage-native-pilot/native-validation-pilot",
        "baseline_head": "1460755873575c1ef73734065f27cad6402078ad",
        "relative_path": "README.md",
        "before_sha256": "5d960fe610b32ecfccd03304b97b6b7c178c3d7abb7db968a1d321d77f82f824",
        "after_sha256": "5b3d69a3348ef63a6ca8b8c7a7f2de32a26cfeb7d0a71c9cfb762a2e577f47a3",
        "operation": "append_m2_v1_comment",
        "grant_epoch": 9,
        "valid_from": now - 1,
        "expires_at": now + 120,
        "origin_conversation": "test-origin-conversation",
        "actors": {"owner":"test-owner","executor":"test-executor","observer":"test-observer","successor":"test-successor"},
        "handoff_excerpt_sha256": "00".repeat(32)
    });
    sign(root, &anchor);
    (pin, anchor)
}

fn fixture_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

// This origin-only fixture supplies signed inputs without reading the enrolled target.
fn write_wire_input(root: &Path, name: &str, role: &str, payload: &Value) {
    let path = root.join(name);
    let payload = serde_json::to_string(payload).unwrap();
    fs::write(&path, payload.as_bytes()).unwrap();
    let result = Command::new("/usr/bin/ssh-keygen")
        .args([
            "-Y",
            "sign",
            "-q",
            "-n",
            "agentcottage-m2-start-wire-v1",
            "-f",
        ])
        .arg(root.join(role))
        .arg(&path)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");
    let signature = fs::read_to_string(root.join(format!("{name}.sig"))).unwrap();
    fs::write(
        path,
        serde_json::to_vec(&json!({"payload": payload, "signature": signature})).unwrap(),
    )
    .unwrap();
}

#[test]
fn origin_cli_persists_one_start_and_emits_a_verifiable_refusal_on_stderr() {
    check_origin_cli(false);
}

#[test]
fn origin_cli_enforces_expiring_executor_request_on_enrolled_anchor() {
    check_origin_cli(true);
}

fn check_origin_cli(start_request_required: bool) {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    let now = fixture_time();
    let (pin, mut manifest) = fixture(&root, now);
    let database = root.join("origin.sqlite");
    let receiver = root.join("receiver.sqlite");
    manifest["journals"] = json!({"origin": database, "receiver": receiver});
    if start_request_required {
        manifest["start_request_required"] = json!(true);
        manifest["valid_from"] = json!(now - 10);
    }
    sign(&root, &manifest);
    let verified = anchor::verify(
        &root.join("anchor.json"),
        &root.join("allowed_signers"),
        &pin,
        &root,
    )
    .unwrap();
    let intent = verified.intent();
    let mut hash = Sha256::new();
    for field in [
        intent.id.as_bytes(),
        intent.target.as_os_str().as_encoded_bytes(),
        &intent.before,
        &intent.after,
        intent.executor.as_bytes(),
        intent.observer.as_bytes(),
        &intent.epoch.to_be_bytes(),
        APPENDIX,
    ] {
        hash.update((field.len() as u64).to_be_bytes());
        hash.update(field);
    }
    let anchored = Sha256::new()
        .chain_update(b"agentcottage-m2-anchored-start-v1\0")
        .chain_update(hash.finalize())
        .chain_update(verified.manifest_digest())
        .chain_update(verified.signers_digest())
        .finalize();
    let nonce = [17_u8; 32];
    let run: [u8; 32] = Sha256::new()
        .chain_update(b"agentcottage-m2-wire-start-v1\0")
        .chain_update(anchored)
        .chain_update(nonce)
        .finalize()
        .into();
    let mut payload = json!({
        "kind": "prepared", "manifest_digest": verified.manifest_digest(),
        "signer_pin": verified.signers_digest(), "run_digest": run, "nonce": nonce,
        "grant_epoch": intent.epoch, "issued_at": if start_request_required { now - 10 } else { now },
        "expires_at": verified.expires_at(),
        "evidence": null,
    });
    let prepared_digest = digest(serde_json::to_string(&payload).unwrap().as_bytes());
    write_wire_input(&root, "prepared.json", "executor", &payload);
    payload["kind"] = json!("baseline");
    payload["evidence"] =
        json!({"source_digest": prepared_digest, "content_digest": intent.before});
    write_wire_input(&root, "baseline.json", "observer", &payload);

    let prepared = root.join("prepared.json");
    let baseline = root.join("baseline.json");
    let owner = root.join("owner");
    wire_stdout(&root, &pin, "reserve", &[&database, &prepared, &baseline]);
    let request_path = root.join("request.json");
    let executor = root.join("executor");
    let (operation, request) = if start_request_required {
        assert_wire_denied(
            &root,
            &pin,
            "issue",
            &database,
            &[&prepared, &owner],
            "request denied:",
        );
        let request = wire_stdout(&root, &pin, "sign-start-request", &[&prepared, &executor]);
        fs::write(&request_path, &request).unwrap();
        let request: Value = serde_json::from_slice(&request).unwrap();
        let mut expired: Value =
            serde_json::from_str(request["payload"].as_str().unwrap()).unwrap();
        expired["issued_at"] = json!(now - 9);
        expired["expires_at"] = json!(now - 8);
        write_wire_input(&root, "expired.json", "executor", &expired);
        assert_wire_denied(
            &root,
            &pin,
            "issue-request",
            &database,
            &[&prepared, &root.join("expired.json"), &owner],
            "signed start request expired",
        );
        let state = wire_stdout(&root, &pin, "state", &[&database, &prepared]);
        assert_eq!(
            serde_json::from_slice::<Value>(&state).unwrap(),
            json!({"kind": "reserved"})
        );
        (
            "issue-request",
            vec![database.as_path(), &prepared, &request_path, &owner],
        )
    } else {
        ("issue", vec![database.as_path(), &prepared, &owner])
    };
    let original_start = wire_stdout(&root, &pin, operation, &request);
    assert_wire_denied(
        &root,
        &pin,
        operation,
        &database,
        &request[1..],
        "request denied:",
    );

    let revoke = wire_stdout(&root, &pin, "revoke", &[&database, &prepared]);
    let revoked_epoch = intent.epoch + 1;
    assert_eq!(
        serde_json::from_slice::<Value>(&revoke).unwrap(),
        json!({"kind": "revoked", "epoch": revoked_epoch})
    );
    if start_request_required {
        let new_request = wire_stdout(&root, &pin, "sign-start-request", &[&prepared, &executor]);
        fs::write(&request_path, new_request).unwrap();
    }
    let denial = run_wire(&root, &pin, operation, &request);
    assert_eq!(denial.status.code(), Some(2), "{denial:?}");
    assert!(denial.stdout.is_empty(), "{denial:?}");
    assert_eq!(
        denial.stderr.iter().filter(|&&byte| byte == b'\n').count(),
        1
    );
    let denial_path = root.join("denied.json");
    fs::write(&denial_path, &denial.stderr).unwrap();
    let reported = wire_stdout(
        &root,
        &pin,
        "verify-revocation-denial",
        &[&prepared, &denial_path],
    );
    let reported: Value = serde_json::from_slice(&reported).unwrap();
    assert_eq!(reported["kind"], "start_denied_by_revocation");
    assert_eq!(reported["requested_epoch"], intent.epoch);
    assert_eq!(reported["current_epoch"], revoked_epoch);
    assert_eq!(reported["prepared_digest"], json!(prepared_digest));
    let recovered = wire_stdout(&root, &pin, "recover-start", &[&database, &prepared]);
    assert_eq!(recovered, original_start);
    assert!(!receiver.exists());
}

#[test]
fn verifies_pinned_role_signatures_and_rejects_unauthorized_anchors() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let now = fixture_time();
    let (pin, anchor) = fixture(root, now);
    let allowed = root.join("allowed_signers");
    let signers = fs::read_to_string(&allowed).unwrap();
    let result = verify(root, &pin);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let receipt: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(
        receipt["anchor_sha256"],
        pin_for(&fs::read(root.join("anchor.json")).unwrap())
    );
    assert_eq!(receipt["signers_sha256"], pin);
    assert_denied(root, &"00".repeat(32), "external digest pin");
    check_signed_journal_pair(root, &pin, &anchor);

    let mut bytes = fs::read(root.join("anchor.json")).unwrap();
    bytes.push(b'\n');
    fs::write(root.join("anchor.json"), bytes).unwrap();
    assert_denied(root, &pin, "signature verification failed for owner");

    sign(root, &anchor);
    fs::copy(root.join("owner.sig"), root.join("observer.sig")).unwrap();
    assert_denied(root, &pin, "signature verification failed for observer");
    sign(root, &anchor);
    fs::remove_file(root.join("observer.sig")).unwrap();
    assert_denied(root, &pin, "cannot open input");
    std::os::unix::fs::symlink("owner.sig", root.join("observer.sig")).unwrap();
    assert_denied(root, &pin, "cannot open input");
    fs::remove_file(root.join("observer.sig")).unwrap();

    let mut changed = anchor.clone();
    changed["actors"]["observer"] = changed["actors"]["executor"].clone();
    sign(root, &changed);
    assert_denied(root, &pin, "distinct actor IDs");
    for field in [
        "environment",
        "host_binding",
        "worktree_id",
        "canonical_worktree",
        "baseline_head",
        "relative_path",
        "before_sha256",
        "after_sha256",
        "operation",
    ] {
        changed = anchor.clone();
        changed[field] = "different".into();
        sign(root, &changed);
        assert_denied(root, &pin, "registered M2 route, target or operation");
    }
    changed = anchor.clone();
    changed["valid_from"] = (now - 120).into();
    changed["expires_at"] = (now - 1).into();
    sign(root, &changed);
    assert_denied(root, &pin, "one-hour lease is invalid");
    for (field, value) in [
        ("grant_epoch", 0),
        ("valid_from", now + 60),
        ("expires_at", now + 3_600),
    ] {
        changed = anchor.clone();
        changed[field] = value.into();
        sign(root, &changed);
        assert_denied(root, &pin, "one-hour lease is invalid");
    }

    sign(root, &anchor);
    let swapped = signers
        .replace("owner ", "temporary ")
        .replace("executor ", "owner ")
        .replace("temporary ", "executor ");
    fs::write(&allowed, &swapped).unwrap();
    assert_denied(
        root,
        &pin_for(swapped.as_bytes()),
        "signature verification failed for owner",
    );
    let incomplete = signers.lines().take(3).collect::<Vec<_>>().join("\n");
    fs::write(&allowed, &incomplete).unwrap();
    assert_denied(
        root,
        &pin_for(incomplete.as_bytes()),
        "pinned key for every role",
    );
    let same_key = signers.lines().next().unwrap().split_once(' ').unwrap().1;
    let duplicate = ROLES.map(|role| format!("{role} {same_key}\n")).concat();
    fs::write(&allowed, &duplicate).unwrap();
    assert_denied(
        root,
        &pin_for(duplicate.as_bytes()),
        "expected four distinct pinned role keys",
    );
}

use agentcottage_m2_rehearsal::digest;
use serde_json::{Value, json};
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
    let result = Command::new(env!("CARGO_BIN_EXE_m2-wire"))
        .arg(operation)
        .arg(directory)
        .arg(pin)
        .arg(database)
        .args(inputs)
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert_eq!(result.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.contains(reason),
        "expected {reason:?}, received {stderr}"
    );
    assert!(result.stdout.is_empty());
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
    assert!(!origin.exists());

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

#[test]
fn verifies_pinned_role_signatures_and_rejects_unauthorized_anchors() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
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
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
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

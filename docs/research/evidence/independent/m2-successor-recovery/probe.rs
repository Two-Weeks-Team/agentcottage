    let start_envelope: Value = serde_json::from_slice(&original_start).unwrap();
    let start_payload = start_envelope["payload"].as_str().unwrap();
    let mut observed_payload: Value = serde_json::from_str(start_payload).unwrap();
    observed_payload["kind"] = json!("observed");
    observed_payload["issued_at"] = json!(fixture_time());
    observed_payload["evidence"] = json!({
        "source_digest": digest(start_payload.as_bytes()), "content_digest": intent.after,
    });
    write_wire_input(&root, "synthetic-observed.json", "observer", &observed_payload);
    let observed = root.join("synthetic-observed.json");
    let start = root.join("start.json");
    fs::write(&start, &original_start).unwrap();
    wire_stdout(&root, &pin, "settle", &[&database, &start, &observed]);
    assert_wire_denied(&root, &pin, "recover-handoff", &database, &[&observed], "request denied:");

    let excerpt_path = root.join("excerpt.txt");
    fs::write(&excerpt_path, excerpt).unwrap();
    let handoff_path = root.join("handoff.json");
    let transfer = wire_stdout(&root, &pin, "handoff", &[&database, &observed, &excerpt_path, &owner]);
    fs::write(&handoff_path, &transfer).unwrap();
    let successor = root.join("successor");
    let accepted_path = root.join("accepted.json");
    let accepted = wire_stdout(&root, &pin, "accept-handoff", &[&handoff_path, &successor]);
    fs::write(&accepted_path, &accepted).unwrap();
    assert_wire_denied(&root, &pin, "recover-handoff", &database, &[&observed], "request denied:");
    let before_record = fs::read(&database).unwrap();
    wire_stdout(&root, &pin, "record-handoff", &[&database, &handoff_path, &accepted_path]);
    let original_pair = wire_stdout(&root, &pin, "recover-handoff", &[&database, &observed]);
    let pair: Value = serde_json::from_slice(&original_pair).unwrap();
    let submitted_transfer: Value = serde_json::from_slice(&transfer).unwrap();
    let submitted_ack: Value = serde_json::from_slice(&accepted).unwrap();
    assert_eq!(pair, json!({"handoff": submitted_transfer["handoff"], "accepted": submitted_ack}));
    assert_eq!(submitted_transfer["excerpt"], excerpt);
    assert!(!String::from_utf8_lossy(&original_pair).contains(excerpt));
    wire_stdout(&root, &pin, "record-handoff", &[&database, &handoff_path, &accepted_path]);
    assert_eq!(wire_stdout(&root, &pin, "recover-handoff", &[&database, &observed]), original_pair);

    let mut alternate: Value = serde_json::from_str(submitted_ack["payload"].as_str().unwrap()).unwrap();
    let alternate_time = alternate["issued_at"].as_u64().unwrap() + 1;
    assert!(alternate_time < verified.expires_at());
    std::thread::sleep(std::time::Duration::from_millis(1100));
    assert!(alternate_time <= fixture_time());
    alternate["issued_at"] = json!(alternate_time);
    write_wire_input(&root, "alternate-accepted.json", "successor", &alternate);
    let alternate_path = root.join("alternate-accepted.json");
    let committed_database = fs::read(&database).unwrap();
    assert_wire_denied(&root, &pin, "record-handoff", &database, &[&handoff_path, &alternate_path], "request denied:");
    assert_eq!(fs::read(&database).unwrap(), committed_database);

    // The alternate acknowledgement is valid as a first receipt on a fresh copy of the same disposable pre-record state.
    fs::write(&database, &before_record).unwrap();
    wire_stdout(&root, &pin, "record-handoff", &[&database, &handoff_path, &alternate_path]);
    assert_ne!(wire_stdout(&root, &pin, "recover-handoff", &[&database, &observed]), original_pair);
    fs::write(&database, committed_database).unwrap();

// --- AFTER REVOCATION ---

    assert_wire_denied(&root, &pin, "handoff", &database, &[&observed, &excerpt_path, &owner], "request denied:");
    for path in [&handoff_path, &accepted_path, &alternate_path, &excerpt_path] {
        fs::remove_file(path).unwrap();
    }
    for role in ROLES {
        fs::remove_file(root.join(role)).unwrap();
    }
    assert_wire_denied(&root, &pin, "recover-handoff", &receiver, &[&observed], "differs from the signed role path");
    assert!(!receiver.exists());
    let offline_copy = root.join("origin-offline.sqlite");
    fs::rename(&database, &offline_copy).unwrap();
    assert_wire_denied(&root, &pin, "recover-handoff", &database, &[&observed], "journal must be a regular file");
    assert!(!database.exists());
    fs::rename(&offline_copy, &database).unwrap();

    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(&database, fs::Permissions::from_mode(0o444)).unwrap();
    let before_recovery = fs::read(&database).unwrap();
    let modified = fs::metadata(&database).unwrap().modified().unwrap();
    let historical = wire_stdout(&root, &pin, "recover-handoff", &[&database, &observed]);
    assert_eq!(historical, original_pair);
    assert_eq!(fs::read(&database).unwrap(), before_recovery);
    assert_eq!(fs::metadata(&database).unwrap().modified().unwrap(), modified);
    assert!(!root.join("origin.sqlite-journal").exists());
    assert!(!root.join("origin.sqlite-wal").exists());
    println!("M2_SUCCESSOR_REVIEW\t{}", json!({
        "scope": "local_protocol_fixture_synthetic_observer_statement",
        "recover_before_record_exit": 2, "record_exit": 0, "original_recover_exit": 0,
        "alternate_first_record_exit": 0, "alternate_second_record_exit": 2,
        "new_release_after_revocation_exit": 2, "wrong_role_exit": 2, "missing_journal_exit": 2,
        "historical_recover_exit": 0, "revoked_epoch": revoked_epoch,
        "no_stdout_on_refusal": true, "private_fixture_keys_removed": true,
        "transfer_and_excerpt_removed": true, "identical_pair_after_revocation": true,
        "unchanged_database_bytes_and_mtime": true, "remote_or_target_io": false,
        "original_pair_sha256": pin_for(&original_pair), "historical_pair_sha256": pin_for(&historical),
        "before_and_after_recovery_database_sha256": pin_for(&before_recovery),
        "fixture_signers_sha256": pin,
    }));

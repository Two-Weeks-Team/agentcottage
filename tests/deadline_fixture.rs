use agent_collaboration_baseline::sha256;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{fs, process::Command};

#[test]
fn deadline_fixture() {
    let dir = tempfile::tempdir_in(".").unwrap();
    let path = dir.path().join("new.sqlite3");
    let demo = Command::new(env!("CARGO_BIN_EXE_agent-collaboration-baseline"))
        .args(["demo", "--state"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        demo.status.success(),
        "{}",
        String::from_utf8_lossy(&demo.stderr)
    );
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let profiles: Vec<String> = db
        .prepare("SELECT profile FROM artifact_effects ORDER BY profile")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(profiles, ["profile-a", "profile-b"]);

    let raw = fs::read_to_string("fixtures/deadline-v1.json").unwrap_or_default();
    let fixture: Option<Value> = serde_json::from_str(&raw).ok();
    assert_eq!(
        fixture,
        Some(json!({
            "case_id": "due-01",
            "revisions": [
                {"revision": 1, "deadline": "2026-12-22"},
                {"revision": 2, "deadline": "2026-12-27"}
            ],
            "expected": {
                "current_revision": 2,
                "deadline": "2026-12-27",
                "state": "awaiting_decision",
                "effects": 0
            }
        }))
    );

    let checksum = fs::read_to_string("tests/fixtures/deadline-v1.sha256").unwrap();
    let matches = |text: &str| {
        let hex: String = sha256(text.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        format!("{hex}  fixtures/deadline-v1.json\n") == checksum
    };
    assert!(matches(&raw));
    for date in ["2026-12-22", "2026-12-27"] {
        assert!(!matches(&raw.replacen(date, "2026-12-28", 1)));
    }
}

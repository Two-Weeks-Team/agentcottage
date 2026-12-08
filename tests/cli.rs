use std::process::Command;
use tempfile::tempdir_in;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_agent-collaboration-baseline"))
}

#[test]
fn help_describes_the_fresh_state_argument() {
    let output = cli().arg("--help").output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    assert!(help.contains("demo --state"));
    assert!(help.contains("fresh"));
}

#[test]
fn demo_creates_only_the_requested_new_database_and_rejects_reuse() {
    let dir = tempdir_in(".").unwrap();
    let path = dir.path().join("fresh ledger.sqlite3");
    let missing_state = cli().arg("demo").output().unwrap();
    assert!(!missing_state.status.success());
    let first = cli().args(["demo", "--state"]).arg(&path).output().unwrap();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let output = String::from_utf8(first.stdout).unwrap();
    for expected in [
        "wiki evidence",
        "expired grants denied cached delivery",
        "unknown",
        "physical workspace",
        "artifact replay",
        "effects=2",
    ] {
        assert!(output.contains(expected), "{output}");
    }
    assert!(
        std::fs::read(&path)
            .unwrap()
            .starts_with(b"SQLite format 3\0")
    );
    let before = std::fs::read(&path).unwrap();
    let reuse = cli().args(["demo", "--state"]).arg(&path).output().unwrap();
    assert!(!reuse.status.success());
    assert_eq!(std::fs::read(path).unwrap(), before);
}

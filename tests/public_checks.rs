use std::{collections::BTreeSet, fs};

const CHECKS: [&str; 4] = [
    "cargo fmt --all -- --check",
    "cargo clippy --locked --all-targets -- -D warnings",
    "cargo test --locked",
    "cargo test --locked --features v16-negative-controls --test v16_negative_controls",
];

// Accept only the small, unconditional workflow used here. Preserving indentation
// keeps commented, nested or disabled commands from counting as active checks.
fn verifies_pr(workflow: &str) -> bool {
    let mut lines = workflow
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty() && !line.trim_start().starts_with('#'));
    for expected in [
        "name: Verify",
        "on:",
        "  pull_request:",
        "  push:",
        "    branches: [main]",
        "permissions:",
        "  contents: read",
        "jobs:",
        "  verify:",
        "    runs-on: macos-15",
        "    timeout-minutes: 30",
        "    env:",
        "      RUSTUP_TOOLCHAIN: 1.95.0",
        "    steps:",
    ] {
        if lines.next() != Some(expected) {
            return false;
        }
    }
    let Some(rev) = lines
        .next()
        .and_then(|l| l.strip_prefix("      - uses: actions/checkout@"))
    else {
        return false;
    };
    if rev.len() != 40
        || !rev.bytes().all(|b| b.is_ascii_hexdigit())
        || lines.next() != Some("        with:")
        || lines.next() != Some("          persist-credentials: false")
        || lines.next()
            != Some(
                "      - run: rustup toolchain install 1.95.0 --profile minimal --component rustfmt,clippy",
            )
    {
        return false;
    }
    let mut required = BTreeSet::from(CHECKS);
    for step in lines {
        let Some(command) = step.strip_prefix("      - run: ") else {
            return false;
        };
        if !required.remove(command) {
            return false;
        }
    }
    required.is_empty()
}

#[test]
fn public_checks() {
    let workflow = fs::read_to_string(".github/workflows/verify.yml").unwrap_or_default();
    assert!(
        verifies_pr(&workflow),
        "missing unconditional PR verification"
    );
    for check in CHECKS {
        let removed = workflow
            .lines()
            .filter(|line| line.trim_end() != format!("      - run: {check}"))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(!verifies_pr(&removed), "accepted missing {check}");
    }
    for (from, to) in [
        ("pull_request:", "pull_request_target:"),
        ("contents: read", "contents: write"),
        ("persist-credentials: false", "persist-credentials: true"),
        ("cargo test --locked", "cargo test"),
        ("    steps:", "    if: false\n    steps:"),
    ] {
        assert!(!verifies_pr(&workflow.replace(from, to)));
    }

    let form = fs::read_to_string(".github/ISSUE_TEMPLATE/reproduction.yml").unwrap();
    for field in ["version", "reproduction", "expected", "actual"] {
        assert!(form.lines().any(|line| line == format!("    id: {field}")));
    }
}

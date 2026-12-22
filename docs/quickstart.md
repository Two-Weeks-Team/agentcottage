# Reproduce the deadline example

Use the repository root and a Rust 2024 toolchain with Cargo, rustfmt, Clippy and a C compiler. We used Rust 1.95.0 on macOS. Fetch the locked dependencies once while online.

```sh
cargo fetch --locked
```

## Check the local demo offline

```sh
demo_dir="$(mktemp -d)" &&
cargo run --offline --locked --quiet -- demo --state "$demo_dir/demo.sqlite3"
```

Look for `effects=2`. The demo saves one synthetic note in each of two profiles. Replay returns the same receipts. The CLI requires a new database path, so run both lines again for a fresh trial. To inspect the saved rows with SQLite, run this in the same shell.

```sh
sqlite3 -readonly "$demo_dir/demo.sqlite3" \
  'SELECT profile, count(*) FROM artifact_effects GROUP BY profile ORDER BY profile;'
```

Expect `profile-a|1` and `profile-b|1`. Keep the database local.

## Check the separate deadline fixture

```sh
shasum -a 256 -c tests/fixtures/deadline-v1.sha256
cargo test --offline --locked --test deadline_fixture deadline_fixture -- --exact
```

Expect `fixtures/deadline-v1.json: OK` and one passing test. The test also changes each input date in memory and verifies that each change breaks the checksum. If the check fails, compare the fixture and checksum against the same reviewed commit before trying again.

In [due-01](../fixtures/deadline-v1.json), revision 1 gives December 22, 2026. Revision 2 moves the deadline to December 27, 2026. The proposed change awaits a decision (`awaiting_decision`), with **zero** document writes. These are expected values for a later integration. The demo only exercises the two local note effects above.

## Run the pull request checks

The [verify job](../.github/workflows/verify.yml) runs on pull requests and pushes to main with Rust 1.95.0 and read-only repository access. With that toolchain installed and the dependencies fetched, run the checks offline in a subshell.

```sh
(
  set -e
  export CARGO_NET_OFFLINE=true
  cargo fmt --all -- --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo test --locked
  cargo test --locked --features v16-negative-controls --test v16_negative_controls
)
```

All four commands should exit successfully. The last command enables the controls that exercise rejection cases. Check that the runner selected tests and reported zero failures. If a check fails, [report a synthetic reproduction](../CONTRIBUTING.md).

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

## Upgrade a ledger and recover an interrupted execution

Close every older client before upgrading. A ledger moves from version 10 to **version 11** on the first verified team appointment. Wiki revocation records use additional tables on either version. Revoking a document grant leaves a version 10 ledger at version 10, so unrelated writers can keep working. This upgrade is one-way. Keep the ledger and its receipts together. Older clients refuse to reopen version 11. Connections left open across the upgrade can still read data, even though their writes fail.

The role IDs `researcher`, `reviewer`, `executor` and `observer` require verified appointments for new work. Review older appointments that used those names. Cancel unstarted legacy requests before replacing them. For work already started, the original independent observer can still reconcile the result. Signed M2 enrollment preserves the signed name and maps these four names to local roles such as `m2:executor` without granting team privileges.

### Prepare the first C5 publication on an existing enrollment

The paired planning owner uses the local bridge's `prepare_source` action for the first publication of one case. It supports enrolled ledgers on schema versions 11 through 14. The trusted parent supplies the current registration, case-specific consent, original appointments and read grants, and the separately authenticated publisher and source.

Before the first publication, the paired parent can send `check_inputs` with the same `context`, `plan`, and `preparation` on the private control pipe. An `ok` reply checks the named inputs in a read-only snapshot. It creates no case or publication, and `prepare_source` checks those authorities again in its write transaction. An existing case returns `unavailable` to this first-publication check.

The first successful preparation installs the C5 tables and write fences on a pre-C5 ledger in the same transaction as the case and its publication. Version 11 advances to version 12 when the first project case is bound. Versions 12 through 14 keep their version. A denied request or failed publication leaves the original ledger intact. A partial C5 schema holds both ordinary ledger opening and preparation before either path can install missing tables. An earlier ledger with no C5 state can still install the complete schema. A conflicting case holds preparation. Keep a held file and its receipts together for inspection.

If the parent only retained the original reservation and cannot tell whether the first preparation ran, use `prepare_receipt` with the original plan and preparation on the private control pipe. A `recorded` reply returns the original publication ID and version while that exact publication and the original authorities are still current. An `unavailable` reply leaves the reservation on hold. This action never prepares a publication or writes to the ledger.

If the first reply is lost, retry `prepare_source` through a newly verified session with the same original preparation and current authority. Use the returned publication ID and version for that plan. This retry does not depend on `check_inputs`. The read-only `source` action looks up the current publication and can return `unavailable` before preparation or once the plan is sealed.

### Recover a C5 close with its original publication

Keep the original publication ID alongside the version and the exact close in the parent. `confirm_close` confirms a close against the current publication. It accepts the older version-only input while the original publication is still current. After a lost reply, `close_receipt` takes the original publication ID and exact close with current authority. A `recorded` reply reports an existing close without confirming it again.

If a legacy parent kept only the version, leave an uncertain close on hold. A later publication can contain the same bytes. Preserve the original request and receipts, and seek the original ID from the saved planning record. If that evidence or current authority is unavailable, retain the hold.

### Decide whether a previous close can be cited

Rust callers making a planning decision use [`Ledger::cache_candidate_citation_set`](../src/cache_candidate/history.rs). `Ok(None)` leaves the decision on hold when the close, next plan, scope, or original publication cannot be confirmed. `Ok(Some(vec![]))` confirms the close and plan with no currently citable contributors. A confirmed non-empty result contains references whose separate outcomes and observations still need to be checked before using them for assignment.

Through the paired bridge, `citations` replies `{"status":"unavailable"}` for an unconfirmed request and `{"status":"ok","citations":[]}` for a confirmed empty set. A republished source can keep the same bytes while its publication ID changes, so keep the original close and publication together. The compatibility method `Ledger::cache_candidate_citations` intentionally flattens both empty results into the same list for display.

### Inspect the result without repeating work

- If a repeated `prepare` fails after expiry or revocation, have the case owner call `Ledger::execution_status` with the original execution ID. Keep the original start receipt. A new ID risks repeating an effect.
- When a team observer expires or loses authority, keep the target locked. The owner can offboard that appointment, verify a different observer for the same scope and call `Ledger::authorize_execution_readback` for that execution. The executor, the original observer and previous replacements for that execution are ineligible. A new appointment by itself grants no access to the old result.
- A match or authoritative absence releases the target. Mismatch and unknown results keep it locked. Cost settlement remains separate. A disputed budget still blocks new work. For an unresolved team start, the owner can appoint an eligible replacement observer at zero cost and authorize readback. This leaves the dispute open. Signed M2 executions still require the signed settlement path.

### Read wiki revocation times

Approvals and cached versions retain the grants that authorized them. Revoking one grant preserves work covered by another eligible grant. A later grant requires fresh review or ingestion once access is lost. Use the current client for revocation and replay checks. Older clients cannot check the new access records when reading.

Use `Ledger::revoke_wiki_access_at` with a time from the trusted adapter. A first cutoff earlier than an affected approval, preparation or start fails atomically. Check the clock before retrying. The grant issuer can retrieve the first receipt with `wiki_revocation_receipt`. A retry preserves that receipt even after a new grant.

The case owner can call `wiki_cancellation_time` for a linked execution. For a preparation at tick 12 and a cutoff at tick 19, the result is `Recorded(19)`. A trusted same-tick cutoff returns `Recorded(12)`. The older `revoke_wiki_access` API has no clock and returns no receipt directly. Its stored revocation time is unknown and a linked cancellation returns `LowerBound(12)`. Both same-tick and unclocked cancellations store 12 in the outbox. Use the receipt to distinguish them. Historical rows without a recorded link have no verifiable wiki cancellation time.

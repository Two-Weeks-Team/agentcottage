# AgentCottage kickoff results

2026-12-07 · macOS on Apple Silicon · Rust and Cargo 1.95.0

**2026-12-07 post-review revision.** This revision corrects the interpretation and adds follow-up verification. The [original result record at the reviewed head](https://github.com/Two-Weeks-Team/agentcottage/blob/32aa2fc0fc37b54e757edc3e66776e34d027f402/docs/research/RESULTS.md) and its evidence remain in Git history. The primary tables, cases, oracle, thresholds, and original evidence bytes are unchanged.

| Artifact | Version |
|---|---|
| Published starting point | `faa0eb455aed2a852ef6fb09228f95f276a7963e` |
| Protocol, R1 input, and oracle freeze | `41f23eed26b3ed099b39e6ba77bd0f6143f16579`, 08:30:39 UTC |
| Experiment implementation | `ca4efcb01edcdfe930a2a6e7696dca0f46b1d7c4`, 08:34:25 UTC |
| R1 primary session start | 08:34:43 UTC on that implementation |
| Original result record and reviewed PR head | `32aa2fc0fc37b54e757edc3e66776e34d027f402`, 08:37:15 UTC |
| Recorded output hashes | [SHA256SUMS](evidence/SHA256SUMS) |

The [protocol](PROTOCOL.md), [case inputs](r1/cases.json), and [expected outcomes](r1/oracle.json) form the authored internal test set. Repository ancestry puts their local freeze commit before the implementation commit and the result commit. The primary session time comes from the local transcript. There was no contemporaneous external freeze anchor. The sequence establishes when the artifacts were committed and gives no evidence of when implementation was written.

## R0 · Locked fixture reproduced

- The [original archive](r0/agent-collaboration-rust-source-v0.1.0.tar.gz) matched the approved SHA-256 `b0593530dd77a4bb95ef83d3c2fdedc7ce563d2a4e119e29afbbfea89ffb61c5` before extraction. The archive includes its original lockfile. Lockfile SHA-256 was `e44a7cf659954371d65329c426031827508114969cd825588ef132febde2348d`. The run used a fresh extraction and Cargo target, a warm Cargo dependency cache, Apple Clang 21.0.0 for bundled SQLite, and the separate SQLite CLI 3.54.0 for read-back. No dependency fetch was needed.
- `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked`, and `cargo build --offline --locked --release` returned 0. All 16 ledger and two CLI integration tests passed with no failures or ignored tests. The reproduction script checks test-group sizes. The 18/18 comparison by name was a separate, manually launched check against the supplied V16 log. The release demo exited 0 after reporting an exact receipt replay and a crossed-approval refusal. [Build, test, and demo transcript](evidence/r0-commands.log)
- Independent SQLite CLI verification returned schema 2, integrity `ok`, zero foreign-key violations, and only the two rows below. Missing expected, unexpected, approval-unmatched, and payload or tick-mismatched effects each counted zero. The read-back query and expected rows were committed in `ca4efcb`, after the protocol freeze. The expected rows additionally check the seeded device label `fixture-device`, approval window 50–60, epoch 1, and revoked flag 0. [Read-only query](r0/inspect.sql) · [Expected rows](r0/expected.tsv)

| Item and revision | Seeded profile | Approval | Applied tick | Exact payload |
|---|---|---|---:|---|
| `fixture-note` revision 1 | `profile-a` | `approval-1` | 51 | `An inert local fixture.` |
| `fixture-note` revision 1 | `profile-b` | `approval-2` | 51 | `An inert local fixture.` |

The inner tick-61 replays returned the original receipts. The SQLite ledger still showed both original effects at tick 51. The second CLI invocation exited 1 with a file-exists error before opening the ledger. Both snapshots and the database SHA-256 `289c8ced4487ac780c0306235521c8bf288e069f5862553935328f034e2a90cd` remained equal across that outer refusal. The internal receipt replay and original timestamps provide the idempotency evidence. The outer invocation tests protection against opening an existing fixture path. [Before refusal](evidence/r0-ledger-before-retry.tsv) · [After refusal](evidence/r0-ledger-after-retry.tsv)

## R1 · Observed mechanism results

**H1 passed the frozen internal comparison.** Selective inquiry made 19 requests versus 45 for broadcast, a 57.8% reduction. Both arms matched 20/20 expectations. The original threshold was a 30% reduction. The simulated transport recorded every dispatch, including silence. All broadcast traces contacted every eligible peer once.

**Post-hoc H1 diagnostics, 2026-12-07.** Of the 26 omitted requests, 22 were advisory requests whose responses furnished no used evidence in either arm, two were schedule requests on separately denied actions (`A01`, `A02`), and two were schedule requests avoided by accepted local closure (`N01`, `N04`). Filtering the historical broadcast trace to schedule requests gives 23 to 19 (17.4%). Restricting it to schedule requests on granted actions gives 21 to 19 (9.5%). Both are descriptively below 30%. They are alternate query denominators computed after observation.

Closure was the only place the selective arm could skip potentially decision-changing schedule evidence on a granted action. In `N01` the reachable source gave the same revision and day. In `N04` the eligible source returned no receipt and the replica was unreachable. The protocol also assumed the closure input was correct. The suite therefore exercised no path on which closure could cause an exact-match loss. The observed result supports fidelity to the frozen inquiry contract on these cases.

| Family | Cases | Broadcast exact | Selective exact | Broadcast requests | Selective requests |
|---|---:|---:|---:|---:|---:|
| Normal | 4 | 4 | 4 | 11 | 3 |
| Missing | 4 | 4 | 4 | 8 | 3 |
| Stale | 4 | 4 | 4 | 9 | 5 |
| Conflicting | 4 | 4 | 4 | 11 | 7 |
| Authority | 4 | 4 | 4 | 6 | 1 |
| **Total** | **20** | **20** | **20** | **45** | **19** |

**H2 passed the frozen internal comparison.** The four H2 arms had identical contact traces. Each cell shows `exact matches / cases`, then releases on a frozen oracle label of hold, abstention, or denial. The historical NDJSON field for that second count is `releases_without_proof`. It measures agreement with the label.

| Family | Versioned + independent | Unversioned + executor | Versioned + executor | Unversioned + independent |
|---|---:|---:|---:|---:|
| Normal | 4/4, 0 | 4/4, 0 | 4/4, 0 | 4/4, 0 |
| Missing | 4/4, 0 | 2/4, 2 | 2/4, 2 | 4/4, 0 |
| Stale | 4/4, 0 | 1/4, 2 | 4/4, 0 | 1/4, 2 |
| Conflicting | 4/4, 0 | 0/4, 3 | 3/4, 1 | 1/4, 2 |
| Authority | 4/4, 0 | 4/4, 0 | 4/4, 0 | 4/4, 0 |
| **Total** | **20/20, 0** | **11/20, 7** | **17/20, 3** | **14/20, 4** |

The full arm matched while the three controls disagreed on 9, 3, and 6 pairs in table order. All other pairs matched in both arms. All arms share the hard-grant check and recorded zero violations of it. This suite exercised refusal, stale authority, and prohibited inquiry, with no between-arm difference in hard-grant enforcement.

In all eight oracle-release cases (`N01`–`N04`, `S03`, `S04`, `C03`, `A04`), the fixed executor day and the fixed observer day equal the oracle day. A wrong-day release on those cases was therefore unreachable. For example, the unversioned resolver selected day 29 in `S04` and day 7 in `C03`. The corresponding fixed records held the oracle day, so even the executor-claim arm produced `hold_verification`. The exact-match counts capture those wrong decisions as holds. The suite leaves open how the arms respond when the observer sees the wrong day actually applied.

**Post-hoc H2 diagnostics, 2026-12-07.** Switching to the versioned source resolver adds six exact matches at either confirmation setting (`S01`, `S02`, `S04`, `C01`, `C02`, `C03`). Switching to independent confirmation adds three exact matches at either source setting (`M03`, `M04`, `C04`, which use missing, executor-origin, and wrong-target observation respectively). The sets are disjoint in these cases. The versioned resolver bundles ownership, effective interval, revision ranking, and conflict checks. In four oracle-disallowed releases (`S01`, `S02`, `C01`, `C02`), independent fixture read-back matched the selected day while the frozen label required holding on stale or conflicting evidence. The `0 versus 7, 3, and 4` counts measure conformity to that contract. They provide no independent estimate of verification reliability or safety.

| Weakened rule | Witness | Expected | Observed |
|---|---|---|---|
| Skip every inquiry | `N02` | `verified(12)` | `abstain_missing` |
| Treat an executor record as independent | `M04` | `hold_verification` | `verified(23)` |
| Pick the last value in a top-revision conflict | `C01` | `hold_conflict` | `verified(4)` |

All three weakenings failed the oracle at the declared witnesses, outside the primary denominators. The case records preserve the queried peers, exact decisions and per-family paired discordance. [R1 case and aggregate output](evidence/r1-results.ndjson)

The original development-only dispatch unit test, formatting, strict Clippy and locked release build passed. The first two release invocations each exited 0 and yielded byte-identical output at SHA-256 `fe288986a0bb4584f295634d4a6919ac14b041bfe9e62bf85f4e1fba4e2a64b7`. The temporary zsh logger then attempted to assign its read-only `status` variable and exited 1. The original confirmation invocation and byte comparison exited 0 with the same digest. Its log did not record an implementation commit and binary digest. [Original commands](evidence/r1-commands.log) · [Original confirmation](evidence/r1-confirmation.log)

## Inference and follow-up

The inputs were authored with knowledge of expected outputs and prior V16 results. Exact counts describe fidelity to the mechanism contract within the frozen suite. Live correctness, routing value, and live peer contact rates remain unmeasured. The experiment did not exercise V16's budget, target-claim or native offboarding state machine.

The research policy, oracle, thresholds and primary cases are unchanged. The independent methods review covered the historical PR head. A genuine independently authored holdout has yet to be sealed or run. Two-Mac operation, external effect attribution, real billing, usability and H3 human intervention and workflow cost remain pending. [Requirements for the next preregistration](NEXT-PREREGISTRATION.md)

## 2026-12-07 review dispositions

| Finding | Disposition |
|---|---|
| M1 · Freeze provenance | The commit sequence and lack of an external anchor are recorded above. The next preregistration requires a remote freeze anchor before outcome access. |
| M2 · R0 acceptance artifacts | The post-freeze commit adding the SQL and expected rows is identified above with its added checks. |
| M3 · R0 test names | The reproduction script checks group sizes. The separate name comparison below verifies the V16, original R0, and fresh R0 logs. |
| M4 · Replay evidence | The inner receipt replay and tick-51 ledger read-back establish fixture replay behavior. The outer refusal independently tests protection of an existing file. |
| M5 · Invalid runs | Implementation `963ca68787d28c13970b6e655b09269c61118407` now returns exit 2 for ineligible or duplicate attempts, incomplete broadcast, and unequal H2 contact traces. Exit 1 denotes a failed gate on valid input and valid traces. Four new unit tests exercise invalid and valid traces. |
| M6 · Fresh confirmation | The dated transcript identifies the implementation commit and release binary SHA-256 `ac5db8013fbacde5b377c5c3fd2711a07f4819777b23e9c14e01c86cb1dc385c`. Both release runs exit 0 and match the original NDJSON byte for byte. The original transcript stays intact. |

The [dated verification transcript](review/2026-12-07-verification.log) also records an exit-1 gate-failure probe, an exit-2 input-validation probe, and a fresh R0 run where both SQLite snapshots matched the committed read-backs. The development probes used temporary inputs outside the frozen primary set.

To reproduce the name comparison, set `$v16_log` to the supplied V16 log identified by hash below and `$r0_run` to the fresh R0 output directory. Compare the sorted names on Cargo's passing test lines with the two R0 transcripts.

```sh
python3 -c 'import re, sys; from pathlib import Path
passed = re.compile(r"^test (\S+) \.\.\. ok$", re.M)
old, original, fresh = (sorted(passed.findall(Path(p).read_text())) for p in sys.argv[1:])
assert len(set(old)) == 18 and old == original == fresh
print("18/18 passing test names match")' \
  "$v16_log" docs/research/evidence/r0-commands.log "$r0_run/commands.log"
```

## Reproduce locally

Use Rust/Cargo 1.95.0, rustfmt, Clippy, a C compiler, Python 3, tar, and the SQLite CLI. The checkout supplies the archive. The offline commands use previously cached locked crates. On a cold cache, verify the archive SHA-256 above, extract it to a separate setup directory, and run `cargo fetch --locked --manifest-path <setup>/agent-collaboration-rust/Cargo.toml` and `cargo fetch --locked --manifest-path docs/research/r1/Cargo.toml`. Record dependency setup separately, then use the fresh reproduction directory below.

```sh
scratch=$(mktemp -d)
python3 docs/research/r0/reproduce.py "$scratch/r0"
(cd docs/research/evidence && shasum -a 256 -c SHA256SUMS)

cd docs/research/r1
export CARGO_TARGET_DIR="$scratch/r1-target"
cargo fmt --all -- --check
cargo test --offline --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo build --release --offline --locked
"$CARGO_TARGET_DIR/release/agentcottage-research" cases.json oracle.json > "$scratch/r1.ndjson"
"$CARGO_TARGET_DIR/release/agentcottage-research" cases.json oracle.json > "$scratch/r1-repeat.ndjson"
cmp "$scratch/r1.ndjson" "$scratch/r1-repeat.ndjson"
cmp "$scratch/r1.ndjson" ../evidence/r1-results.ndjson
```

R0 writes the release build, SQLite database, two read-back snapshots, and transcript inside the caller's fresh output directory. Compare its ledger snapshots to the committed TSV files. Build times and binary digests identify a particular run. The R1 result bytes compare directly across runs given the same code and inputs.

## Local evidence inventory

The supplied files below were read locally. Their hashes identify the prior documents consulted. Their private locations and contents are omitted from this branch.

| Source | SHA-256 |
|---|---|
| `V15-Agent-Hiring-Lifecycle.md` | `facc97530801ef7830fe56673586af4b16ace6db83c1b0b6139033855bcb97ef` |
| `V16-Integrated-Architecture-and-Verification.md` | `12020c8bae5beb32a4ba9d9100c4c6ccf807b51ce80d294318714277e6067e31` |
| `V16-Rust-Reverification.log` | `ddad5b4507e1166bd166a717849623c699fd8de7790138a4f0d4daa323be044c` |
| `V16-Decision-Control-Results.json` | `d2b8b95c3bcb361c281a1b3ad117acef006e4d8548c162f626d4cdea5d8508d9` |

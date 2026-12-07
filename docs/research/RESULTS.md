# AgentCottage kickoff results

2026-12-07 · macOS on Apple Silicon · Rust and Cargo 1.95.0

| Artifact | Version |
|---|---|
| Published starting point | `faa0eb455aed2a852ef6fb09228f95f276a7963e` |
| Protocol, R1 input, and oracle freeze | `41f23eed26b3ed099b39e6ba77bd0f6143f16579`, 08:30:39 UTC |
| Experiment implementation | `ca4efcb01edcdfe930a2a6e7696dca0f46b1d7c4`, 08:34:25 UTC |
| R1 primary session start | 08:34:43 UTC on that implementation |
| Recorded output hashes | [SHA256SUMS](evidence/SHA256SUMS) |

The [protocol](PROTOCOL.md) describes the proposals, thresholds, assignment, and future study. The [case inputs](r1/cases.json) and [expected outcomes](r1/oracle.json) are the authored, preregistered internal test set. This document records observations and their limits.

## R0 · Locked fixture reproduced

- The [original archive](r0/agent-collaboration-rust-source-v0.1.0.tar.gz) matched the approved SHA-256 `b0593530dd77a4bb95ef83d3c2fdedc7ce563d2a4e119e29afbbfea89ffb61c5` before extraction. The archive includes its original lockfile. Lockfile SHA-256 was `e44a7cf659954371d65329c426031827508114969cd825588ef132febde2348d`. The run used a fresh extraction and Cargo target, a warm Cargo dependency cache, Apple Clang 21.0.0 for bundled SQLite, and the separate SQLite CLI 3.54.0 for read-back. No dependency fetch was needed.
- `cargo fmt --all -- --check`, `cargo clippy --offline --locked --all-targets -- -D warnings`, `cargo test --offline --locked`, and `cargo build --offline --locked --release` returned 0. All 16 ledger and two CLI integration tests passed. An exact comparison by test name matched 18 of 18 passing tests in the original V16 log. No failures or ignored tests appeared. The release demo exited 0 after reporting an exact receipt replay and a crossed-approval refusal. A second invocation against the same SQLite path exited 1 with the documented file-exists refusal. [Build, test, and demo transcript](evidence/r0-commands.log)
- Independent SQLite CLI verification returned schema 2, integrity `ok`, zero foreign-key violations, and only the two rows below. Missing expected, unexpected, approval-unmatched, and payload or tick-mismatched effects each counted zero. The CLI read the ledger with `-readonly` and used [a separate SQL query](r0/inspect.sql). Rows and whole database bytes matched across the retry. Each original tick was 51 after the fixture's inner replays at tick 61. The database SHA-256 was `289c8ced4487ac780c0306235521c8bf288e069f5862553935328f034e2a90cd` both times. [Before retry](evidence/r0-ledger-before-retry.tsv) · [After retry](evidence/r0-ledger-after-retry.tsv)

| Item and revision | Seeded profile | Approval | Applied tick | Exact payload |
|---|---|---|---:|---|
| `fixture-note` revision 1 | `profile-a` | `approval-1` | 51 | `An inert local fixture.` |
| `fixture-note` revision 1 | `profile-b` | `approval-2` | 51 | `An inert local fixture.` |

The two approval IDs, profiles, schema and integrity outcomes agree with the original V16 report. This run adds the exact ledger rows and before/after read-only verification of database bytes. The SQLite effects were inert fixture records.

## R1 · Observed mechanism results

**H1 met the internal gate.** Selective inquiry saved 26 of 45 attempts (57.8%) and matched all 20 expectations. Broadcast also matched all 20, so there were zero lost exact matches. The minimum reduction was 30%. The simulated transport recorded each dispatched request, including a silent peer. Every observed per-case attempt went to a distinct, eligible peer. Every broadcast arm contacted all and only its eligible peers.

| Family | Cases | Broadcast exact | Selective exact | Broadcast requests | Selective requests |
|---|---:|---:|---:|---:|---:|
| Normal | 4 | 4 | 4 | 11 | 3 |
| Missing | 4 | 4 | 4 | 8 | 3 |
| Stale | 4 | 4 | 4 | 9 | 5 |
| Conflicting | 4 | 4 | 4 | 11 | 7 |
| Authority | 4 | 4 | 4 | 6 | 1 |
| **Total** | **20** | **20** | **20** | **45** | **19** |

**H2 met the internal gate.** The four H2 arms had identical contact traces. Each cell shows `exact matches / cases`, then releases without required proof.

| Family | Versioned + independent | Unversioned + executor | Versioned + executor | Unversioned + independent |
|---|---:|---:|---:|---:|
| Normal | 4/4, 0 | 4/4, 0 | 4/4, 0 | 4/4, 0 |
| Missing | 4/4, 0 | 2/4, 2 | 2/4, 2 | 4/4, 0 |
| Stale | 4/4, 0 | 1/4, 2 | 4/4, 0 | 1/4, 2 |
| Conflicting | 4/4, 0 | 0/4, 3 | 3/4, 1 | 1/4, 2 |
| Authority | 4/4, 0 | 4/4, 0 | 4/4, 0 | 4/4, 0 |
| **Total** | **20/20, 0** | **11/20, 7** | **17/20, 3** | **14/20, 4** |

Versus the three controls in table order, the full arm corrected 9, 3, and 6 paired decisions. All other pairs matched in both arms. Across all arms there were zero hard-grant violations and zero wrong-day releases on cases expected to release. The hard-grant boundary was shared by design. The study exercised refusal, stale authority, and prohibited inquiry through distinct inputs. It did not compare alternative action-grant implementations.

| Weakened rule | Witness | Expected | Observed |
|---|---|---|---|
| Skip every inquiry | `N02` | `verified(12)` | `abstain_missing` |
| Treat an executor record as independent | `M04` | `hold_verification` | `verified(23)` |
| Pick the last value in a top-revision conflict | `C01` | `hold_conflict` | `verified(4)` |

All three weakenings failed the oracle at the declared witnesses, outside the primary denominators. The case records preserve the queried peers, exact decisions and per-family paired discordance. [R1 case and aggregate output](evidence/r1-results.ndjson)

The development-only dispatch unit test, formatting, strict Clippy and locked release build passed. The first two release invocations each exited 0 and yielded byte-identical output at SHA-256 `fe288986a0bb4584f295634d4a6919ac14b041bfe9e62bf85f4e1fba4e2a64b7`. After those checks, the temporary shell logger attempted to assign zsh's read-only `status` variable and its outer process exited 1. A clean invocation and byte comparison exited 0 with the same digest. The frozen inputs, implementation and primary result stayed intact. [Original commands](evidence/r1-commands.log) · [Confirmation commands](evidence/r1-confirmation.log)

## Inference and follow-up

R1 establishes behavior within this fixed case directory, scope model and read-back simulator. The inputs were authored with knowledge of expected outputs and prior V16 results. They cannot estimate live correctness or peer contact rates. With no population sampling, exact suite counts are the uncertainty report. No confidence interval or significance test is claimed. The experiment did not exercise V16's budget, target-claim or native offboarding state machine.

No policy, oracle, threshold or primary case changed after observation. A genuine independently authored holdout has yet to be sealed or run. Two-Mac operation, external effect attribution, real billing, usability and H3 human intervention and workflow cost remain pending. Independent review of the protocol, code and evidence is separate from holdout custody.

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

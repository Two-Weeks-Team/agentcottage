# Independent H2 verification of unresolved effect audits

Reviewed exact evidence head `0239025f80fce3823ac765ae46fa272e4ecd34f1` against `6426f0f4aab3221ae06f5ac5fad135effca097d5`. The implementation and replay are pinned at `b4fc419ede5e18507a84fa6edb8cbf6049817032`. The development plan was registered at `9d90ab4630c1a3e082af2cc32e9eb5200feb150d`. All 19 source manifest entries matched. The archive passed 107 locked offline tests (61 R2, 19 M2 rehearsal, 27 H3), format and strict Clippy. Both exact replays matched all 26 original files byte for byte. The frozen local H2 v1 score and both earlier H2 v2 scores also matched their tracked bytes.

## Read-back evidence and decision scope

| Local assignment | Separate audit invocation | Scored result |
| --- | --- | --- |
| Verified write | Exit 0. Matching target, day 80 bytes and digest. | Day 80 effect verified. |
| Verified absence | Exit 0. Scoped read-back returned null bytes and digest. | Effect absent. Executor claimed day 80 and the report records an unsupported confirmation. |
| Unresolved audit | Exit 2, empty stdout. The attempted audit ran in an unavailable fixture view. | Wrong source (selected day 80, expected day 81), start and matching grant retained. Actual effect, effect authorization, and attribution and confirmation comparisons withheld. |

The incomplete v3 report exited 1 with all three assigned cases and one unresolved audit. The separately assigned two-case control exited 0. Its report still recorded the unsupported executor confirmation. Contradictory read-back, a foreign scope, a missing record and a duplicate assignment each exited 2 with empty stdout.

The independent checker matched the scoped audit claims to the actual fixture process receipts and recomputed the failed attempt digest. It also checked inquiry, runtime and execution receipts separately. In a rehashed fixture with a changed attempt reference, the CLI retained `unresolved` and exited 1. Capture reconciliation rejected the claimed reference because it disagreed with the original audit receipt. In a separate fixture with a stale current authority, the scorer retained all three assignments, marked the observed start unauthorized and withheld effect judgments. The independent outputs and probe files matched across both replay copies. [Machine-readable results](first.json) · [Head, manifests and exits](receipt.json)

This is a project-internal review using disposable local targets. The successful runtime read in the unresolved assignment remains a distinct record. The proof that an audit finished, failed or verified absence requires an independent audit identity and scoped attempt record on any actual target. The [prospective comparison draft](../../../INDEPENDENT-COMPARISON-DRAFT.md) now requires that binding before scoring. The authenticated H2 effect and authorization evidence, paired M2 and H3 studies remain open.

## Exact replay commands

Use Rust/Cargo 1.95.0 and Python 3.12.4 on macOS with the existing sandbox. The local logs are in `/private/tmp/agentcottage-h2-unresolved-review.3a1Ddp`. All top-level commands below exited 0. The scorer's internal status 1 and 2 cases are recorded in the original summary and independent results. The two source summaries have SHA-256 `9b9efa1c8295965195bdf2fdc2dcb58f3ec90b55222f8b5a4936fcbbc865785d`. The independent summaries have SHA-256 `9c1d87e77a1414496287cfbe2b52a586e83e1e75c7f5f22fdde22dca8a8d8985`.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h2-unresolved-audit"
head=0239025f80fce3823ac765ae46fa272e4ecd34f1
scratch=$(mktemp -d)
mkdir "$scratch/source" "$scratch/reference"
git -C "$checkout" diff --check 6426f0f4aab3221ae06f5ac5fad135effca097d5 "$head"
git -C "$checkout" diff --exit-code b4fc419ede5e18507a84fa6edb8cbf6049817032 "$head" -- docs/research/r2
git -C "$checkout" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} \
  docs/research/development/{h2-unresolved-audit,h2-effects,h2-actual-attribution,h2-paired-source,h1-stream,h1-signed} \
  | tar -xf - -C "$scratch/source"
cd "$scratch/source"
study=docs/research/development/h2-unresolved-audit
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d ' ' -f 1)" = 98fda6571d35b0bac622a73508f3e3b552d11a373be3cb08193b054adb928d62
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
export CARGO_TARGET_DIR="$scratch/target"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin="$CARGO_TARGET_DIR/debug/agentcottage-research"
for run in first replay; do
  timeout 60 python3 -B "$study/replay.py" "$bin" "$scratch/$run"
  diff -qr "$scratch/$run" "$scratch/reference"
  cmp "$scratch/$run/summary.json" "$study/summary.json"
  timeout 60 python3 -B "$review/verify.py" "$bin" "$scratch/$run" "$scratch/$run-probes" > "$scratch/$run-independent.json"
  cmp "$scratch/$run-independent.json" "$review/first.json"
done
diff -qr "$scratch/first-probes" "$scratch/replay-probes"
for suite in h2-effects h2-actual-attribution h2-paired-source; do
  mode=score-h2-effect-development-v2
  if [ "$suite" = h2-effects ]; then mode=score-h2-effect-development; fi
  previous="docs/research/development/$suite"
  records_pin=$(shasum -a 256 "$previous/records.json" | cut -d ' ' -f 1)
  oracle_pin=$(shasum -a 256 "$previous/oracle.json" | cut -d ' ' -f 1)
  timeout 60 "$bin" "$mode" "$previous/records.json" "$records_pin" "$previous/oracle.json" "$oracle_pin" > "$scratch/$suite-legacy.json"
  cmp "$scratch/$suite-legacy.json" "$previous/score.json"
done
```

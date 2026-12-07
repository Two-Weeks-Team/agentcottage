# Exact-head review of common response and crossed provenance gates

| Reviewed evidence | Exact Git head | Verified manifest SHA-256 |
| --- | --- | --- |
| Common response and charged stops | `2f7273117faf9be93fa710c0029cd09497a73532` | `1ad101d74b0becbb980a0a4928401ce528f8562a851ebb49e6d95acd744a5624` |
| Condition-bound crossed scoring wrapper | `6616ab38299370fffebc54593db11694a288a920` | `d576aeb93b1960662b918e6e1deef7f7e5147bbc149d7915ad6d3d94d8bb1817` |

The common-response review at `f604c84` was reverified before this follow-up. The reproduction commands in its README exited 0 on another clean archive, with 90 locked tests, strict format and Clippy, and matching replay bytes. Both schedules retained one paid dispatch and withheld source selection for a malformed, wrong-origin or unrecorded first reply. The candidate accepted the two signed fixture witnesses carried on a completed empty second response. The frozen R2.1 bridge retained literal coverage values. Wrong tick, rejected origin and missing revision used one paid registry attempt and four fallback route contacts. The differing bad-origin dispositions between a registry claim and a registry empty response remain recorded. [Common reply review and exact commands](../common-reply-boundary/README.md)

## Audit and score the same crossed snapshot

At `6616ab3`, the wrapper copies the independent audit, plan, oracle, frozen observations, archived meter and run input into a mode-0700 temporary directory. It verifies the audit and reference hashes, records the run digest before the audit, checks that digest again, and passes the snapshot paths and digest to the scorer. This matches `score-with-provenance.sh` lines 22–42. The audit was extracted from exact `64b13597eb6ad3161d968cac4bfdf71badd87df1`; SHA-256 `359a6ace9ddc7278cf3da2d52eb8618d0b0a76517cb21440d42bb793e767059c`.

The valid wrapper replay returned exit 1 on both runs, the expected inconclusive state for the absent independent comparator. Audit output was identical across them, with 5,184 reused arm/root projections, 144 cells and 99 primary cells. The emitted score matched its archived bytes, SHA-256 `781b927cd32744ed999b02434fa3fbf4d2eaf9e8b471e76f6301d0e0dcbc9909`. The rehashed registry-condition substitution returned exit 2 and empty score stdout.

A reviewer-owned scorer observer verified the temporary directory mode, the completed audit and the actual plan, oracle and runs digest arguments before invoking the real scorer. It observed one scorer invocation on the valid input. It observed zero invocations for both the registry-condition substitution and a supplied audit copy with an extra newline. Each refused input exited 2, yielded empty stdout and retained its diagnostic. The complete observer replay was byte-identical at SHA-256 `dacf6fce894782f29f5e24a462f837eda5e7ccce5279bf94ce7b59a0decca459`. [Machine-readable invocations and exits](first.json)

This verifies the same-snapshot gate through the development wrapper under the trusted local operator and independently pinned public inputs. The underlying development scoring command remains available separately. The local shell snapshot establishes ordering and consistency for the tested wrapper. Real comparison requires a separately controlled launcher, authenticated pre-outcome assignment and broker evidence, authorized independent comparator, untouched custody and final review.

## Exact reproduction

Run the [common reply reproduction](../common-reply-boundary/README.md#reproduce) first with the signed historical binary recorded there. On this run the command was `AGENTCOTTAGE_FROZEN_R21=/private/tmp/agentcottage-crossed-review.VqKyWQ/frozen/docs/research/r2/target/release/agentcottage-research bash /private/tmp/agentcottage-common-crossed-review.e0EXNZ/reproduce-common.sh`, exit 0. The shell file is the fenced command block of that README.

The crossed wrapper archive passed 52 locked offline R2 tests, format, strict Clippy and build. The following top-level commands completed with exit 0 after checking expected wrapper exits 1 and 2. Use Rust/Cargo 1.95.0 and Python 3.12.4. Raw review logs are in `/private/tmp/agentcottage-common-crossed-review.e0EXNZ`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/common-crossed-wrapper"
scratch=$(mktemp -d)
mkdir "$scratch/evidence"
git archive 6616ab38299370fffebc54593db11694a288a920 -- docs/research | tar -xf - -C "$scratch/evidence"
git show 64b13597eb6ad3161d968cac4bfdf71badd87df1:docs/research/development/crossed-intake-audit/audit.py \
  > "$scratch/audit.py"
cd "$scratch/evidence"
study=docs/research/development/h1-crossed-integration
manifest="$study/PROVENANCE-SHA256SUMS"
test "$(shasum -a 256 "$manifest" | cut -d ' ' -f 1)" = d576aeb93b1960662b918e6e1deef7f7e5147bbc149d7915ad6d3d94d8bb1817
shasum -a 256 -c "$manifest"
export CARGO_TARGET_DIR="$scratch/target"
project=docs/research/r2/Cargo.toml
timeout 60 cargo test --locked --offline --manifest-path "$project"
timeout 60 cargo fmt --check --all --manifest-path "$project"
timeout 60 cargo clippy --locked --offline --manifest-path "$project" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$project"
mkdir "$scratch/reference"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
archive=docs/research/development/h1-stream-ledger/first.tar.gz
binary="$scratch/target/debug/agentcottage-research"
timeout 60 python3 -I -B "$scratch/audit.py" "$scratch/reference" "$archive" "$binary" \
  "$scratch/substitution" > "$scratch/independent.json"
wrapper="$study/score-with-provenance.sh"
for run in first replay; do
  rc=0
  sh "$wrapper" "$scratch/$run" "$binary" "$scratch/audit.py" "$scratch/reference" \
    "$scratch/reference/runs.json" > "$scratch/$run.score.json" || rc=$?
  test "$rc" = 1
  cmp "$scratch/$run.score.json" "$scratch/reference/score.json"
done
cmp "$scratch/first/audit.json" "$scratch/replay/audit.json"
rc=0
sh "$wrapper" "$scratch/rejected" "$binary" "$scratch/audit.py" "$scratch/reference" \
  "$scratch/substitution/registry-condition-substitution.json" \
  > "$scratch/rejected.score.json" 2> "$scratch/rejected.stderr" || rc=$?
test "$rc" = 2
test ! -s "$scratch/rejected.score.json"
for run in first replay; do
  timeout 60 python3 -B "$review/review_wrapper.py" "$wrapper" "$binary" "$scratch/audit.py" \
    "$scratch/reference" "$scratch/substitution/registry-condition-substitution.json" \
    "$scratch/observed-$run" > "$scratch/observed-$run.json"
done
cmp "$scratch/observed-first.json" "$scratch/observed-replay.json"
cmp "$scratch/observed-first.json" "$review/first.json"
```

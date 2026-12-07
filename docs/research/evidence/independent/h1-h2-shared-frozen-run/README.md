# Independent review of a shared H1 inquiry and H2 effect assignment

The [review plan](PLAN.md) was pinned at `0ab71f9d24363f047900f4a7621a48b5022cc582`. The clean initial `18d9b790d0b90b75c6cf9001b797f59babe6b8b2` and corrected `4cae0c97995c8874211394ced194fdcdb4327b3c` implementation archives each passed 75 locked offline R2 tests, format and strict Clippy. Exact evidence head `d69e1222d8840679f6dd5fb28112e2d82f91c818` shares the corrected tested sources. All 19 published manifest entries passed at SHA-256 `8583e939c19b75966c9c987599c06060419af551043f161d779fb2db5f2c6b23`. Both corrected replays matched the published archive byte for byte.

The independent checker reconciled all 48 assigned H1 runs to the pre-execution joint map, effect oracle and roster. It checked 97 local fixture signatures, comprising one joint registrar, 48 launchers' receipts and 48 audit-observer receipts. For each scope it checked the exact originating H1 terminal bytes, the authority disposition and the target-specific first audit receipt against the retained disposable files. The H1 comparison retained 97 synthetic addressed attempts and candidate 18 versus 26 schedule broadcast contacts for the one supplied profile. The prespecified full H1 inference remains inconclusive. [Independent scope, receipt and file digests](first.json)

| Fixture result | Independent check |
| --- | --- |
| Verified writes | 29 exact matches to the retained files |
| Verified absences | 18 exact scoped observations |
| Unresolved first audit | One missing marker at the supplied observation directory, exit 2 and no read-back. The later retained target file and recorded start are visible. The first audit remains unresolved. |
| Wrong-day write | Selected day 80, observed and independently attributed day 79, and no independent confirmation of day 80 |
| Counterfactual unauthorized start | One re-signed start record under the stale grant yields a violation while retaining the unresolved audit. The original isolated stale target has no effect file. |

Across the two implementation replays, only `joined/stdout.json` and `counterfactual-unauthorized-start/stdout.json` differed. In each, the wrong-day attribution flag changed from false to true. The actual attributed effect and null intended confirmation were already present and stayed identical. The counterfactual start receipt represents a signed development control. The normal disposable worker retained the stale grant refusal. Seven joint integrity cases exited 2 with empty stdout. The standalone effect command accepted the equal-decision whitespace change with exit 1, while the shared path refused the changed terminal bytes with exit 2. The valid partial joint score exited 1. [Exact delta and exit record](delta.json)

This development replay combines observed local fixture files with simulated roles and a synthetic transport ledger. The earlier canonical H2 study has a separate run inventory. A field or sealed result still needs real role enrollment, independent end-to-end capture, equivalent four-arm access, the genuinely independent comparator, fresh custody, paired M2 and authorized actual H3 observations.

## Exact replay

Use arm64 macOS, Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. All build, archive, reproduction and independent comparison commands below exited 0. Logs and retained working copies are under `/private/tmp/agentcottage-joint-signed-review.y14axK` and `/private/tmp/agentcottage-joint-attribution-review.6xL9U3`. The candidate output archive SHA-256 is `ca06969fddadb9095899518780e48ff54426f7060c602d5f1be83808e54665e9`. Both independent outcomes have SHA-256 `d69930a1a09853dc60a8d217b9c6f24de9030d6e54250838c1f42c0cce986ca5`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/h1-h2-shared-frozen-run"
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
head=d69e1222d8840679f6dd5fb28112e2d82f91c818
code=4cae0c97995c8874211394ced194fdcdb4327b3c
scratch=$(mktemp -d)
study=docs/research/development
joint="$study/h1-h2-joint-assignment"
mkdir "$scratch/clean" "$scratch/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$joint" "$study/h2-effects/target-fixture.py" \
  "$study/h1-frozen-input/first.tar.gz" "$study"/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
git -C "$co" diff --exit-code "$code" "$head" -- docs/research/r2 "$joint/replay.py" "$study/h2-effects/target-fixture.py"
git -C "$co" diff --check "$code" "$head"
cd "$scratch/clean"
shasum -a 256 -c "$joint/SHA256SUMS"
tar -xzf "$joint/first.tar.gz" -C "$scratch/reference"
export CARGO_TARGET_DIR="$scratch/target"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$scratch/target/debug/agentcottage-research"
for run in first replay; do
  timeout 75 python3 -B "$joint/replay.py" "$bin" "$study/h1-frozen-input/first.tar.gz" "$scratch/$run"
  diff -qr "$scratch/reference" "$scratch/$run"
  timeout 30 python3 -B "$review/verify.py" "$scratch/$run" > "$scratch/independent-$run.json"
  cmp "$review/first.json" "$scratch/independent-$run.json"
done
```

# Independent frozen R2.1 phase receipt review

The [independent plan](PLAN.md) was frozen at `f57031620e813b0e308df8c27205cb2b707382fc`. Review covers exact evidence `1372510e013da41a6d3d30dbada404a51b79396a` and implementation `e323c92fce823060d366195d3eb92d2bf7eb476e`. The R2 crate and the two replay sources match across those heads. All 17 source evidence manifest entries verified at SHA-256 `4c5c350694db747f5a4bab9f21c97af94d67792c394b65628c76d4e43ac60881`. The clean implementation archive passed 74 locked offline R2 tests, formatting and strict Clippy. Both official replays matched their published archive. The previous short inquiry and modern-child replays matched their own earlier archives byte for byte.

The separate verifier checked three fixture process-observer signatures with the public key and fed the exact 12 attested `input_json` strings into the unchanged frozen R2.1 executable. It bypassed the phase adapter for this replay. All stdout, empty stderr and child exit 0 matched. The directory steps have absent reply bodies. The allowed registry steps carried the exact normalized claims, including the respective ticks 9 and 10. Every reached route receipt matched the corresponding normalized response in its input phase. The two source arms selected day 80 where the inquiry completed. [Independent replay and per-phase hashes](first.json)

| Public condition | Selective phases | Selective addressed contacts | Broadcast addressed contacts | Confirmed attempts across the supplied fixture |
| --- | --- | ---: | ---: | ---: |
| Stale registry | Directory, registry, routes | 4 | 3 | 97 |
| Matching registry | Directory, registry | 1 | 3 | 94 |
| Unrecorded registry | Directory | 1 | 3 | 94 |

The stopped selective inquiry had no terminal decision. Its single unrecorded registry contact remained charged, and the root remained unresolved in the scored denominator. The observed directory child exited 0 and emitted an intermediate plan. The Python projection returned an invalid-reply stop. The adapter-level nonzero status in the signed fixture row is a development marker inherited from the fixture generator, while the child exits are observed subprocess evidence. A second registry invocation after that stop withheld comparison and retained all 94 attempts. Rewriting the literal route input or registry tick, using a foreign binary digest, and supplying an unexpected phase each withheld comparison with a typed issue. Partial or withheld source grades exited 1. The older scorer returned exit 2 and empty stdout when supplied the newer frozen phase shape. [Older scorer red replay](prior-red.log)

The direct replay establishes that the frozen bytes reproduce these exact subprocess outputs. A confirmatory study needs separately authenticated live executable and adapter provenance, launch and observer enrollment, all arms' equivalent response boundary, and independent actual execution grants and effects. The confirmed attempts above use generated transport records. Real latency, resource costs, the independent comparator, fresh sealed evaluations, paired-Mac M2 and human H3 remain open.

## Reproduce

Use macOS arm64, Rust and Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. Set `AGENTCOTTAGE_FROZEN_R21` using the [signed frozen reconstruction](../../../development/r21-projection/README.md). All top-level checks below exited 0. For the prior red replay, substitute the exact locked `79462f1` binary from the [inquiry review](../h1-inquiry-scope/README.md) into the `h1-frozen-input/replay.py` invocation. It exited 1 at the new fixture assertion, recording the scorer exit 2. Raw original logs are at `/private/tmp/agentcottage-frozen-phase-review.Lq3JHc`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/r21-frozen-phase-replay"
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
head=1372510e013da41a6d3d30dbada404a51b79396a
code=e323c92fce823060d366195d3eb92d2bf7eb476e
prior=79462f17aaaf0505f05a41f0ae718305dc5883a5
scratch=$(mktemp -d)
frozen=${AGENTCOTTAGE_FROZEN_R21:?}
study=docs/research/development
mkdir "$scratch/clean" "$scratch/reference" "$scratch/prior-inquiry-reference" "$scratch/prior-child-reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study"/{h1-frozen-input,h1-source-admission} \
  "$study"/h1-transport-coverage/{replay.py,dispatch-first.tar.gz} "$study"/h1-authenticated-costs/probe.py \
  "$study"/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
git show 6a0da4f98276dcc64c026fad01b49fcc2a5c9997:docs/research/development/r21-projection/projection.py > "$scratch/projection.py"
git -C "$co" diff --check "$prior" "$head"
git -C "$co" diff --exit-code "$code" "$head" -- docs/research/r2 "$study"/h1-frozen-input/replay.py "$study"/h1-source-admission/replay.py
cd "$scratch/clean"
shasum -a 256 -c "$study/h1-frozen-input/SHA256SUMS"
tar -xzf "$study/h1-frozen-input/first.tar.gz" -C "$scratch/reference"
export CARGO_TARGET_DIR="$scratch/target"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$scratch/target/debug/agentcottage-research"
archive="$study/h1-transport-coverage/dispatch-first.tar.gz"
for run in first replay; do
  timeout 60 python3 -B "$study/h1-frozen-input/replay.py" "$bin" "$frozen" "$scratch/projection.py" "$archive" "$scratch/$run"
  diff -qr "$scratch/reference" "$scratch/$run"
  timeout 30 python3 -B "$review/verify.py" "$frozen" "$scratch/$run" > "$scratch/independent-$run.json"
  cmp "$review/first.json" "$scratch/independent-$run.json"
done
git -C "$co" show "$prior:$study/h1-source-admission/inquiry-first.tar.gz" | tar -xzf - -C "$scratch/prior-inquiry-reference"
git -C "$co" show "$prior:$study/h1-source-admission/inquiry-actual.tar.gz" | tar -xzf - -C "$scratch/prior-child-reference"
timeout 55 python3 -B "$study/h1-source-admission/replay.py" "$bin" "$scratch/prior-inquiry" "$archive"
timeout 55 python3 -B "$study/h1-source-admission/process_replay.py" "$bin" "$scratch/prior-child" "$archive"
diff -qr "$scratch/prior-inquiry-reference" "$scratch/prior-inquiry"
diff -qr "$scratch/prior-child-reference" "$scratch/prior-child"
```

The published archive SHA-256 is `4bf78f3c5d32f0f0e1d935d4fc83c11eb7d84fab6a95b77d1ce254d660830831`. The source replay summary SHA-256 is `3ca2f32d3957ac3607d5b6656f34d3197f84dbb3cf8f86653134a73c92feeeed`. Both independent outputs match at `c53efbac3bfef0756b20b67bcb1687da1b5c6a01a03706d852ee35240b65390c`.

# Independent review of the H3 simulated size screen

Reviewed the registered synthetic plan `af1a71a09a24226a9f9b2ca1820239773a4132ac`, H3 implementation `1035e74b0053ffe07b00ced2eff7574f36efa027` and final evidence head `8404fbf32bed17c4d6047afe811e84ce9fd28fd8`. All 15 final manifest entries verified. Locked offline H3 tests passed 28/28, along with format and strict Clippy. Two replays matched the ten archived files. The previous pointwise audit and the new selection figure also matched their archived bytes. The initial evidence head `c24f97cd5046946b637aa56ea966fb5fa658e97a` had a blank line at the end of its verification log. `git diff --check` exited 2 there. The final head corrects that log and its manifest entry; H3 source, replay, result and figure bytes are identical.

## Model and interpretation

With 49 planned sizes, the adjusted one-sided tail is `0.05 / 49`. Each size must satisfy all assigned false-positive and all-six power criteria. If any fixed criterion makes a size inadequate, passing at that size requires wrongly certifying that criterion. Summing the resulting per-size error bounds gives at most 5% for certifying any inadequate size under the frozen simulation models. The argument assumes independent Bernoulli replicates for the criterion being bounded. Dependence across criteria and sizes is permitted. The guarantee concerns the selection decision under the fixed search and assigned model probabilities. Simultaneous endpoint coverage and real-work feasibility require separate evidence.

The independent verifier evaluated binomial tails directly at the registered 0.05 and 0.90 decision thresholds, without using beta quantiles to select a size. It matched both nominal selections at 12 and both adjusted selections at 13 in the complete synthetic grids. It checked 1,022 criteria across all complete cells and found a maximum residual of `3.16e-15` when substituting the reported worst bounds into the relevant tail functions. The incomplete grid retains all 49 assigned sizes, including the last size with 9,999 null draws and a missing alternative. Both selected sizes remain null there. The duplicate-cell and wrong-pin probes exited 2 and emitted no score. [Independent recount](first.json)

The figure shows an adjusted joint lower bound of 89.77% at the 12-block input and 90.08% at the 13-block input. Its separate false-positive panel displays 4.10% and 5.07% at 350 and 440 successes. The 90% floor and 5% ceiling match the two plotted thresholds. The caption identifies prespecified synthetic counts. These are development inputs. A consented six-triple pilot, model calibration, real coverage and joint power, a justified enrollment floor and the confirmatory study remain open.

## Exact commands and source digests

The final manifest SHA-256 is `53941cfa84bc987cd9c93e8356f3eaf97e8c7623f3f8d401cc7adfa9e20ac853`. The first archive SHA-256 is `df3f4e45a3bc418786a5811048dd8b9552581292fbd53d9f70dc277153afd04d`, the summary `bbf56952a309d5fdb5aad10f7329ef5f453d5c8fa3a1f323db9b9878ed6c566a`, the figure `bb5be5964b11145098bfb9a9af1a5f2b8a8d4828520118584504b5d9169ba044`, and independent output `b2f12604dceb1464ea415aebddfcadd28f15b42e20701700a9d4f4e57dd72028`. Use Rust/Cargo 1.95.0, Python with SciPy 1.17.0, and the existing Matplotlib 3.10.8 interpreter. All corrected verification commands exited 0. Logs and reproductions are in `/private/tmp/agentcottage-h3-selection-review.1jHaKm`.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h3-selection-screen"
renderer=${AGENTCOTTAGE_H3_RENDERER:?Specify the local Python with Matplotlib 3.10.8}
head=8404fbf32bed17c4d6047afe811e84ce9fd28fd8
scratch=$(mktemp -d)
mkdir "$scratch/source" "$scratch/reference" "$scratch/old-reference"
study=docs/research/development/h3-selection-screen
old=docs/research/development/h3-joint-power
git -C "$checkout" diff --check af1a71a "$head"
git -C "$checkout" diff --exit-code 1035e74 "$head" -- docs/research/h3-feasibility
git -C "$checkout" archive "$head" -- docs/research/{GOAL.md,h3-feasibility} "$study" "$old" | tar -xf - -C "$scratch/source"
cd "$scratch/source"
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
tar -xzf "$old/first.tar.gz" -C "$scratch/old-reference"
manifest=docs/research/h3-feasibility/Cargo.toml
export CARGO_TARGET_DIR="$scratch/target"
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$CARGO_TARGET_DIR/debug/agentcottage-h3-feasibility"
for run in first replay; do
  timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$run"
  diff -qr "$scratch/$run" "$scratch/reference"
  timeout 60 "$renderer" -B "$study/render.py" "$scratch/$run/summary.json" "$scratch/$run.png"
  cmp "$study/selection-screen.png" "$scratch/$run.png"
  timeout 60 python3 -B "$review/verify.py" "$scratch/$run" > "$scratch/$run-independent.json"
  cmp "$scratch/$run-independent.json" "$review/first.json"
done
timeout 60 python3 -B "$old/probe.py" "$bin" "$scratch/pointwise"
diff -qr "$scratch/pointwise" "$scratch/old-reference"
```

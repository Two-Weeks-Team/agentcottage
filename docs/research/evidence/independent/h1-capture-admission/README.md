# Independent H1 capture-admission review

Reviewed evidence head `3c0a706c86a5f8a45658027017f572254b8750e2` and implementation `084dfea2ed5783f834d1e31d88bfd995dfd12521`. The Rust tree is identical at those heads. All 14 source manifest entries matched. The archive passed 109 locked offline tests (63 R2, 19 M2 rehearsal, 27 H3), format and strict Clippy. Both H1 replays matched the 106 original files byte for byte. The previous H2 admission archive still reproduced byte for byte. This is project-internal development verification on the two-arm preloaded stream and assigned synthetic preparation charges.

| Case | Candidate schedule attempts | Assigned preparation contacts | Candidate / broadcast charged |
| --- | ---: | ---: | --- |
| Mask 6, acquisition timeout | 17 | 1 | 18 / 26, pass |
| Mask 6, timeout and separate refresh | 17 | 2 | 19 / 26, fail |
| Mask 3, timeout and separate refresh | 16 | 2 | 18 / 26, pass |

Independent counting used the ordered broker contacts and preparation rows. Removing the refresh from the submitted meter, allocation and proof basis made the legacy ledger report 18/26. With the independent capture held fixed, the admission path instead exited 2 with empty stdout. The registered proof-reference, reliance, allocation, missing-session and duplicate-session probes also exited 2 with no score.

An additional local scope probe retained the observed `mask-6-refresh` sessions and charges while labeling the newly pinned capture mask 3. The submitted proof-use references were resynchronized to the newly pinned cell bytes. The standalone ledger returned the numerically identical accepted 19/26 report. Comparison with the independent assignment still rejects the changed mask. This demonstrates why confirmatory admission needs both the independently authenticated condition commitment and proof/cost reconciliation in the same executable path. It provides no authority to substitute a capture. The independent results and probe files matched across both replays. [Frozen check contract](contract.json) · [Independent result](first.json)

The exact source manifest SHA-256 is `84ae2d418ceb80462bcd18cb1fdc5b5f42de72a5e652badaf70d2a639d6a6f6e`, first archive SHA-256 `11445e3e8b2ef585ec8d3f6bdf531ed505b12fbb5cf254e2a1c13023547b269b`, replay summary `d33028bb709090a9b8e82edd2cae0392dc8b19510a57e0146241574f8c3dbb69`, independent contract `d80105abe6b3c8c85341649c1ed8f2174f00d1af8e2f0ecd84a1c90b53b4661d`, and independent summary `1449f207bae8de14bfe7483d869c5ebc64885663fa9e8586a949973fbbd55f65`.

## Exact commands and exits

Use Rust/Cargo 1.95.0 with Python 3.12.4. The older H2 archive extraction initially stopped on a GNU tar option unsupported by the installed tar. Extraction into an explicit directory completed the regression check. Local logs and disposable probe inputs are under `/private/tmp/agentcottage-h1-capture-review.XggfYx`. The corrected top-level commands below exited 0. The five pinned inputs to the admitted CLI are policy, meter, allocation, proof basis and capture, in that order.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h1-capture-admission"
head=3c0a706c86a5f8a45658027017f572254b8750e2
scratch=$(mktemp -d)
mkdir "$scratch/source" "$scratch/reference" "$scratch/h2-reference"
git -C "$checkout" diff --check 1ef651a "$head"
git -C "$checkout" diff --exit-code 084dfea2ed5783f834d1e31d88bfd995dfd12521 "$head" -- docs/research/r2
git -C "$checkout" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} \
  docs/research/development/{h1-capture-admission,h1-preloaded-proof,h1-root-proof-basis,h2-capture-admission,h2-unresolved-audit} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/source"
cd "$scratch/source"
study=docs/research/development/h1-capture-admission
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d ' ' -f 1)" = 84ae2d418ceb80462bcd18cb1fdc5b5f42de72a5e652badaf70d2a639d6a6f6e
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
  timeout 60 python3 -B "$review/verify.py" "$bin" "$scratch/$run" "$review/contract.json" "$scratch/$run-probe" > "$scratch/$run-independent.json"
  cmp "$scratch/$run-independent.json" "$review/first.json"
done
diff -qr "$scratch/first-probe" "$scratch/replay-probe"
h2=docs/research/development/h2-capture-admission
tar -xzf "$h2/first.tar.gz" -C "$scratch/h2-reference"
timeout 60 python3 -B "$h2/replay.py" "$bin" "$scratch/h2-replay"
diff -qr "$scratch/h2-replay" "$scratch/h2-reference"
cmp "$scratch/h2-replay/summary.json" "$h2/summary.json"
```

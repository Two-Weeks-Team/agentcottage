# Independent H1 zero-dispatch case-binding review

Reviewed correction `c11262a849447316a349c7a9bf45a5b44b857a21` against base `3c0a706c86a5f8a45658027017f572254b8750e2` and documentation/evidence head `517ccd0d4173370be5930b386f070ddeb0b8efd9`. The evidence head matches the correction's Rust and replay source. All 18 source manifest entries matched and the correction passed 64 locked offline R2 tests, format and strict Clippy. Both H1 ledger replays matched the archived summary `d33028bb709090a9b8e82edd2cae0392dc8b19510a57e0146241574f8c3dbb69` and every retained original result file. This is a project-internal development check of previously recorded public fixture traces.

Both binaries accepted the valid zero-dispatch case, with aggregate cost 18/26. The foreign terminal case ID differs from the assigned root, although the capture and derived proof references were consistently repinned. The original binary accepted the substitution and retained the 18/26 numerical report. The corrected binary exited 2 with empty stdout and `captured terminal case ID disagrees with the assigned root`. Both control and refusal trees match their respective archived copies. Their retained summary digests are `e7288e109337717943dfb51c174cfbd74db42ae409f682ba852a44613c9eda7f` and `8b829cb5bc1e277e1dbe08d5be3ceb19d2ff9efe5631830b6cb1418d89f9978a`. [Machine-readable receipt](first.json)

Two locked release builds with remapped extraction paths produced identical Mach-O arm64 bytes at SHA-256 `e594671341b977e3b65831cdc0664042cbafa92b16c3c4d209d66a1ca6839064`. This verifies local build reproducibility for the corrected source on the recorded toolchain.

The public fixture uses the root alias as the case ID. A full comparison needs an independently pinned assignment that maps the run, arm, condition, case ID and root ID, including when case and root IDs are distinct. Bind the actual terminal output to that assignment before cost admission. Verified actor, capture, condition and transport provenance remain separate prerequisites for fresh scoring. [Methods draft](../../../INDEPENDENT-COMPARISON-DRAFT.md)

## Replay commands

Use Rust/Cargo 1.95.0 with Python 3.12.4. Local logs and archive copies are under `/private/tmp/agentcottage-h1-case-binding-review.oRUas4`. Manifest SHA-256 is `9df803abf582eaff6eb2af672816532dfa0ab7413f52f03f4705cb38e3984c19`. The case-binding archive SHA-256 is `f2b40a71d7b7236cf087d3bb194c14beac3197f06533cbb27aa0fca095165256`. All top-level replay and comparison commands below exited 0. The expected inner refusal exit is retained in the summaries.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
base=3c0a706c86a5f8a45658027017f572254b8750e2
candidate=c11262a849447316a349c7a9bf45a5b44b857a21
evidence=517ccd0d4173370be5930b386f070ddeb0b8efd9
study=docs/research/development/h1-capture-admission
manifest=docs/research/r2/Cargo.toml
binary=docs/research/r2/target/debug/agentcottage-research
scratch=$(mktemp -d)
mkdir "$scratch/base" "$scratch/candidate" "$scratch/evidence" "$scratch/reference" "$scratch/case-reference"
git -C "$checkout" diff --check "$base" "$candidate"
git -C "$checkout" diff --check "$candidate" "$evidence"
git -C "$checkout" diff --exit-code "$candidate" "$evidence" -- docs/research/r2 "$study/check_case_binding.py"
archive() {
  git -C "$checkout" archive "$1" -- docs/research/r2 \
    docs/research/development/{h1-capture-admission,h1-preloaded-proof,h1-root-proof-basis,h2-capture-admission} \
    docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$2"
}
archive "$base" "$scratch/base"
archive "$candidate" "$scratch/candidate"
archive "$evidence" "$scratch/evidence"
for run in base candidate; do
  (cd "$scratch/$run" && timeout 60 cargo build --locked --offline --manifest-path "$manifest")
done
(cd "$scratch/evidence" && shasum -a 256 -c "$study/SHA256SUMS")
tar -xzf "$scratch/evidence/$study/case-binding-first.tar.gz" -C "$scratch/case-reference"
probe="$scratch/evidence/$study/check_case_binding.py"
(cd "$scratch/base" && timeout 60 python3 -B "$probe" "$binary" "$scratch/before" --expect-original-acceptance)
(cd "$scratch/candidate" && timeout 60 python3 -B "$probe" "$binary" "$scratch/after")
diff -qr "$scratch/before" "$scratch/case-reference/original"
diff -qr "$scratch/after" "$scratch/case-reference/corrected"
cd "$scratch/candidate"
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
for run in first replay; do
  timeout 60 python3 -B "$study/replay.py" "$binary" "$scratch/$run"
  diff -qr "$scratch/$run" "$scratch/reference"
done
for run in candidate evidence; do
  (
    cd "$scratch/$run"
    RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" timeout 60 cargo build --release --locked --offline --manifest-path "$manifest"
  )
done
release=docs/research/r2/target/release/agentcottage-research
cmp "$scratch/candidate/$release" "$scratch/evidence/$release"
shasum -a 256 "$scratch/candidate/$release" "$scratch/evidence/$release"
```

# Independent verification of H2 capture before scoring

Reviewed implementation `b6863c2d19185e163b9cd8d35f2c10dab898899c` and evidence head `a1221045e18d418e4cb42a13358db9f5a6567073`. The R2 Rust tree, replay and source capture archive match between the two. The [independent probe contract](PLAN.md) was pinned at `9ef34596c9d5e14189ce52e76a135a1295974e03` before those probes ran. All 13 evidence manifest entries matched. Clean archives passed 108 locked offline tests (62 R2, 19 M2 rehearsal, 27 H3), format and strict Clippy. The two implementation replays and the evidence-head replay matched all 55 files in the archived result. This is a project-internal review of supplied development capture and a synthetic authority assignment.

For identical public score inputs, the new wrapper and legacy v3 scorer returned identical report objects. The incomplete input kept all three assigned rows and one unresolved audit, exiting 1. The separately assigned audited control kept two rows and exited 0. The eight registered negative cases exited 2 with empty stdout for changed audit attempt, source, execution grant, authority, audit disposition, runtime observation, missing capture and duplicate capture. The altered audit reference still entered the legacy-only v3 command and remained unresolved there.

The independently pinned probes also refused a changed raw receipt string with a stale submitted digest and a replacement read-back from another target, both with exit 2 and empty stdout. A captured execution showing a start after the final grant had gone stale was admitted with one unresolved audit among three assigned rows. The score retained the wrong-source decision and marked the unauthorized start and execution-grant disagreement. Its effect, effect authorization and confirmation judgments were withheld. [Independent result](first.json)

This executable verifies a caller-pinned capture against the supplied record. The fixture authority is a synthetic grant, and the case/run/target joins match the recorded process envelopes. Capture authentication for a fresh study must establish the independent actor and explicit assigned arm, the execution grant and target at the actual time, and the source of the capture commitment. Method acceptance for independently evidenced unauthorized writes remains separately required. [Prospective four-arm draft](../../../INDEPENDENT-COMPARISON-DRAFT.md)

## Replay and hashes

Source manifest SHA-256 `e7ace5b9f52cc20a68843540e5adbd36ff48e0004b809392f47a28f2cc3f24d2`, first archive SHA-256 `1f931764f94290149e0516ab19b79e8d23de632bc03c28c1686a015a567fe951`, summary SHA-256 `7d5e2357dbc6c351eded9de8bb73cc369891b90d23618711cf9e766513c7732b`, and independent summary SHA-256 `88c8b8e9a290a4ad0f4f9405c35958ff240a609665d7abcd72bb3976297721e3`. The CLI is `score-h2-effect-capture-development RECORDS RECORDS_SHA ORACLE ORACLE_SHA CAPTURE CAPTURE_SHA`. All top-level commands below exited 0; expected nested score exits are retained in both summaries. Use Rust/Cargo 1.95.0 and Python 3.12.4. Raw logs and probe files are in `/private/tmp/agentcottage-h2-capture-review.Reih3k`.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h2-capture-admission"
head=a1221045e18d418e4cb42a13358db9f5a6567073
implementation=b6863c2d19185e163b9cd8d35f2c10dab898899c
scratch=$(mktemp -d)
mkdir "$scratch/evidence" "$scratch/reference"
study=docs/research/development/h2-capture-admission
source=docs/research/development/h2-unresolved-audit/first.tar.gz
git -C "$checkout" diff --check "$implementation" "$head"
git -C "$checkout" diff --exit-code "$implementation" "$head" -- docs/research/r2 "$study/replay.py" "$source"
git -C "$checkout" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} \
  "$study" "$source" docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} \
  | tar -xf - -C "$scratch/evidence"
cd "$scratch/evidence"
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d ' ' -f 1)" = e7ace5b9f52cc20a68843540e5adbd36ff48e0004b809392f47a28f2cc3f24d2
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
timeout 60 python3 -B "$study/replay.py" "$bin" "$scratch/evidence-replay"
diff -qr "$scratch/evidence-replay" "$scratch/reference"
cmp "$scratch/evidence-replay/summary.json" "$study/summary.json"
timeout 60 python3 -B "$review/verify.py" "$bin" "$scratch/evidence-replay" "$scratch/independent-probes" > "$scratch/independent.json"
cmp "$scratch/independent.json" "$review/first.json"
```

#!/bin/bash
set -eu
set -o pipefail

review=$(cd "$(dirname "$0")" && pwd -P)
scratch=${1:?Use a new empty scratch directory}
co=${AGENTCOTTAGE_CANDIDATE_CHECKOUT:-/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation}
head=4a5d20c619c73ac5f4574565d1ba3c035550a663
code=f6b3b69b5f45b1e0b01bae5126b89b63317d4c81
study=docs/research/development/h1-source-admission

mkdir "$scratch/clean" "$scratch/source-reference" "$scratch/process-reference"
git -C "$co" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility,GOAL.md} \
  "$study" docs/research/development/h1-transport-coverage/{replay.py,dispatch-first.tar.gz} \
  docs/research/development/h1-authenticated-costs/probe.py \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
git -C "$co" diff --check "$code" "$head"
git -C "$co" diff --exit-code "$code" "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility}

cd "$scratch/clean"
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d' ' -f1)" = 2575094c98a5f487b047ec779437df27b71aa0d9b2b27abcdc13e2040111a83f
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/source-reference"
tar -xzf "$study/actual.tar.gz" -C "$scratch/process-reference"
export CARGO_TARGET_DIR="$scratch/target"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  timeout 60 cargo fmt --manifest-path "$manifest" -- --check > "$scratch/$crate-fmt.log" 2>&1
  timeout 60 cargo test --locked --offline --manifest-path "$manifest" > "$scratch/$crate-test.log" 2>&1
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings > "$scratch/$crate-clippy.log" 2>&1
  rg 'test result:' "$scratch/$crate-test.log"
done
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml > "$scratch/build.log" 2>&1
bin="$scratch/target/debug/agentcottage-research"
archive=docs/research/development/h1-transport-coverage/dispatch-first.tar.gz
for run in first replay; do
  timeout 55 python3 -B "$study/replay.py" "$bin" "$scratch/$run" "$archive"
  timeout 55 python3 -B "$study/process_replay.py" "$bin" "$scratch/process-$run" "$archive"
  diff -qr "$scratch/source-reference" "$scratch/$run"
  diff -qr "$scratch/process-reference" "$scratch/process-$run"
  timeout 55 python3 -B "$review/verify.py" "$bin" "$scratch/$run" "$scratch/independent-$run"
  cmp "$review/first.json" "$scratch/independent-$run/summary.json"
done
diff -qr "$scratch/independent-first" "$scratch/independent-replay"

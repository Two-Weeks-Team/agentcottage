#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=dd5f82e028a369d8374ffcb0aab15e492ba923f5
plan=457afc16816db5619b35e49db7c0d92b1a3fc38f
code=bed94e2088b5730acd093f1caa6a8fae71ed94be
study=docs/research/development/h1-transport-coverage
previous=docs/research/development/h1-cost-run-binding
fixture=docs/research/development/h1-authenticated-costs
run() {
  local label=$1
  local rc=0
  shift
  {
    printf '$'; printf ' %q' "$@"; printf '\n'
    "$@" || rc=$?
    printf 'exit=%d\n' "$rc"
  } > "$scratch/$label.log" 2>&1
  printf '%s exit=%d\n' "$label" "$rc"
  return "$rc"
}
mkdir "$scratch/clean" "$scratch/previous-reference"
run diff-check git -C "$co" diff --check "$base" "$code"
run plan-only git -C "$co" diff --exit-code "$base" "$plan" -- docs/research/{r2,m2-rehearsal,h3-feasibility}
git -C "$co" archive "$code" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study" "$fixture"/probe.py "$previous"/{replay.py,first.tar.gz} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
cd "$scratch/clean"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  run "$crate-fmt" timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  run "$crate-test" timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  run "$crate-clippy" timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
run build timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin=docs/research/r2/target/debug/agentcottage-research
for round in first replay; do
  run "$round-current" timeout 60 python3 -B "$study/dispatch_replay.py" "$bin" "$scratch/$round"
done
run byte-compare diff -qr "$scratch/first" "$scratch/replay"
run previous-extract tar -xzf "$previous/first.tar.gz" -C "$scratch/previous-reference"
run previous-replay timeout 60 python3 -B "$previous/replay.py" "$bin" "$scratch/previous"
run previous-byte-compare diff -qr "$scratch/previous-reference" "$scratch/previous"
run digests shasum -a 256 "$scratch/first/summary.json" "$scratch/previous/summary.json"

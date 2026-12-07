#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=c958bf3a64e6be1fd8b705a604877a634d52ead2
plan=1aaaaa47a2510d973ac9a7b5680b0d8f91c589d4
code=20bc1cdfe26808b81f928d5a14d1fca5d267464c
study=docs/research/development/h1-cost-run-binding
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
mkdir "$scratch/clean"
run diff-check git -C "$co" diff --check "$base" "$code"
run plan-only git -C "$co" diff --exit-code "$base" "$plan" -- docs/research/{r2,m2-rehearsal,h3-feasibility}
git -C "$co" archive "$code" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study" "$fixture"/probe.py \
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
  run "$round-current" timeout 60 python3 -B "$study/replay.py" "$bin" "$scratch/$round"
done
run byte-compare diff -qr "$scratch/first" "$scratch/replay"
run digests shasum -a 256 "$scratch/first/summary.json" "$scratch/first/full-grid/stdout.json" "$scratch/first/partial-and-gap/stdout.json"

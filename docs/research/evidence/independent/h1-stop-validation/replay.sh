#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=f0b3981fc6753c507908f989d2ffe8e8f5935226
plan=9e2ceea491e54185e84fd7178259f3c03a0410d1
code=42e328158549e9c6ecc995ee4121c2c027111122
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
run plan-only git -C "$co" diff --exit-code "$base" "$plan" -- docs/research/{r2/src/crossed.rs,r2/src/ledger.rs,m2-rehearsal,h3-feasibility}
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

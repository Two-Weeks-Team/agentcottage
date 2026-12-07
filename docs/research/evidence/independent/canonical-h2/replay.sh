#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=d739c69abdeb542357a4ba4a583bf47257825ecc
plan=983bf4fdee959b73fb6e4bbaf9995473bb37972d
code=1c954fce84aff0081ce6529342b08f52b70f7ac2
head=d1dd9dcbdf2e1e6432b56e18b771de848641eacd
study=docs/research/development/canonical-h2
signed=docs/research/development/signed-linked-capture
unsigned=docs/research/development/linked-capture-admission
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
mkdir "$scratch/clean" "$scratch/reference" "$scratch/signed-reference" "$scratch/unsigned-reference"
run diff-check git -C "$co" diff --check "$base" "$head"
run plan-only git -C "$co" diff --exit-code "$base" "$plan" -- docs/research/{r2,m2-rehearsal,h3-feasibility}
run source-stable git -C "$co" diff --exit-code "$code" "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study"/{PLAN.md,probe.py,red.log}
git -C "$co" archive "$head" -- docs/research/{GOAL.md,r2,m2-rehearsal,h3-feasibility} "$study" \
  "$signed"/{probe.py,first.tar.gz} "$unsigned"/{replay.py,first.tar.gz,prepared-inputs.tar.gz} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
cd "$scratch/clean"
run manifest shasum -a 256 -c "$study/SHA256SUMS"
run source-sha256 shasum -a 256 "$study/SHA256SUMS" "$study/first.tar.gz" "$study/summary.json" "$unsigned/prepared-inputs.tar.gz"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  run "$crate-fmt" timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  run "$crate-test" timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  run "$crate-clippy" timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
run build timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin=docs/research/r2/target/debug/agentcottage-research
run canonical-extract tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
run signed-extract tar -xzf "$signed/first.tar.gz" -C "$scratch/signed-reference"
run unsigned-extract tar -xzf "$unsigned/first.tar.gz" -C "$scratch/unsigned-reference"
for round in first replay; do
  run "$round-canonical" timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$round"
  run "$round-canonical-compare" diff -qr "$scratch/reference" "$scratch/$round"
done
run signed-replay timeout 60 python3 -B "$signed/probe.py" "$bin" "$scratch/prior-signed"
run signed-compare diff -qr "$scratch/signed-reference" "$scratch/prior-signed"
run unsigned-replay timeout 60 python3 -B "$unsigned/replay.py" "$bin" "$scratch/prior-unsigned"
run unsigned-compare diff -qr "$scratch/unsigned-reference" "$scratch/prior-unsigned"
run digest-replays shasum -a 256 "$scratch/first/summary.json" "$scratch/prior-signed/summary.json" "$scratch/prior-unsigned/summary.json"

#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=e87edf726fe9aa5dcc0261b7080036255043dd67
plan=a52be134e51a07d7b3ece940e15cb690d58b1431
candidate=0eb02b4f425c8629ab2fc0259d5e2c2adb0c6044
study=docs/research/development/signed-linked-capture
prior=docs/research/development/linked-capture-admission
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
mkdir "$scratch/clean" "$scratch/previous"
run patch git -C "$co" diff --check "$base" "$candidate"
run plan-scope git -C "$co" diff --exit-code "$base" "$plan" -- docs/research/r2
git -C "$co" archive "$candidate" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study" "$prior" \
  docs/research/development/{h1-capture-admission/first.tar.gz,h2-unresolved-audit/replay.py,h2-effects/rehearse.py,h2-effects/target-fixture.py,h1-stream/broker-fixture.py} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} \
  | tar -xf - -C "$scratch/clean"
cd "$scratch/clean"
run prepared-manifest shasum -a 256 -c "$prior/PREPARED-SHA256SUMS"
run prepared-digests shasum -a 256 "$prior/prepared-inputs.tar.gz" "$prior/first.tar.gz" "$study/PLAN.md" "$study/probe.py" "$study/red.log"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  run "$crate-fmt" timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  run "$crate-test" timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  run "$crate-clippy" timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
run candidate-build timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin=docs/research/r2/target/debug/agentcottage-research
run original-extract tar -xzf "$prior/first.tar.gz" -C "$scratch/previous"
run unsigned-replay timeout 60 python3 -B "$prior/replay.py" "$bin" "$scratch/unsigned"
run unsigned-compare diff -qr "$scratch/previous" "$scratch/unsigned"
for round in first second; do
  run "$round-signed" timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$round"
done
run signed-compare diff -qr "$scratch/first" "$scratch/second"
run score-digests shasum -a 256 "$scratch/first/summary.json" "$scratch/first/valid/stdout.json" "$scratch/unsigned/summary.json"

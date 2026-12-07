#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=eaa7202f89d381ca0f2e414d16bfeb9585927939
plan=d2c599cf86f25ece1c91a7b004704c5fff2201ff
code=c060e9b0cf856030d76e999e2a44f443dcb98859
head=c958bf3a64e6be1fd8b705a604877a634d52ead2
study=docs/research/development/h1-authenticated-costs
old_h1=docs/research/development/h1-crossed-integration
old_h2=docs/research/development/h2-confirmation-isolation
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
mkdir "$scratch/clean" "$scratch/reference" "$scratch/legacy-h1" "$scratch/legacy-h2"
run patch git -C "$co" diff --check "$base" "$head"
run prospective git -C "$co" diff --exit-code "$base" "$plan" -- docs/research/{r2,m2-rehearsal,h3-feasibility}
run implementation-evidence git -C "$co" diff --exit-code "$code" "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study"/{PLAN.md,probe.py,red.log}
git -C "$co" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility,GOAL.md} "$study" \
  "$old_h1"/first.tar.gz "$old_h2"/{probe.py,first.tar.gz} docs/research/development/canonical-h2/probe.py \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
cd "$scratch/clean"
run manifest shasum -a 256 -c "$study/SHA256SUMS"
run source-digests shasum -a 256 "$study/SHA256SUMS" "$study/first.tar.gz" "$study/summary.json"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  run "$crate-fmt" timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  run "$crate-test" timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  run "$crate-clippy" timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
run build timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin=docs/research/r2/target/debug/agentcottage-research
run reference-extract tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
run old-h1-extract tar -xzf "$old_h1/first.tar.gz" -C "$scratch/legacy-h1"
run old-h2-extract tar -xzf "$old_h2/first.tar.gz" -C "$scratch/legacy-h2"
for round in first replay; do
  run "$round-current" timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$round"
  run "$round-diff" diff -qr "$scratch/reference" "$scratch/$round"
done
run legacy-h1-replay bash -c 'rc=0; timeout 60 "$1" score-h1-crossed-development "$2/plan.json" "$(shasum -a 256 "$2/plan.json" | cut -d" " -f1)" "$2/oracle.json" "$(shasum -a 256 "$2/oracle.json" | cut -d" " -f1)" "$2/runs.json" "$(shasum -a 256 "$2/runs.json" | cut -d" " -f1)" > "$3" || rc=$?; test "$rc" -eq 1 && cmp "$2/score.json" "$3"' _ "$bin" "$scratch/legacy-h1" "$scratch/legacy-h1-replayed.json"
run legacy-h2-replay timeout 60 python3 -B "$old_h2/probe.py" "$bin" "$scratch/legacy-h2-replayed"
run legacy-h2-compare diff -qr "$scratch/legacy-h2/isolation" "$scratch/legacy-h2-replayed"
run replay-digests shasum -a 256 "$scratch/first/summary.json" "$scratch/legacy-h1-replayed.json" "$scratch/legacy-h2-replayed/summary.json"

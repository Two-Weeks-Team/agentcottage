#!/bin/bash
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
scratch="$(cd "$(dirname "$0")" && pwd -P)"
base=d1dd9dcbdf2e1e6432b56e18b771de848641eacd
code=72e4bae21483f5255e3566449dfba79b73ea943d
study=docs/research/development/h2-confirmation-isolation
canonical=docs/research/development/canonical-h2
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
mkdir "$scratch/clean" "$scratch/signed-original" "$scratch/unsigned-original"
run patch git -C "$co" diff --check "$base" "$code"
run freeze-only git -C "$co" diff --exit-code "$base" 8024bac23d64556aad8055cf2fdf3d083f7d0d75 -- docs/research/{r2,m2-rehearsal,h3-feasibility}
git -C "$co" archive "$code" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study" "$canonical"/probe.py \
  "$signed"/{probe.py,first.tar.gz} "$unsigned"/{replay.py,first.tar.gz,prepared-inputs.tar.gz} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
cd "$scratch/clean"
run source-sha256 shasum -a 256 "$study"/{PLAN.md,probe.py,red.log} "$canonical/probe.py"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  run "$crate-fmt" timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  run "$crate-test" timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  run "$crate-clippy" timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
run build timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin=docs/research/r2/target/debug/agentcottage-research
run signed-extract tar -xzf "$signed/first.tar.gz" -C "$scratch/signed-original"
run unsigned-extract tar -xzf "$unsigned/first.tar.gz" -C "$scratch/unsigned-original"
for round in first replay; do
  run "$round-isolation" timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$round"
done
run isolation-compare diff -qr "$scratch/first" "$scratch/replay"
run canonical-controls timeout 60 python3 -B "$canonical/probe.py" "$bin" "$scratch/canonical"
run signed-replay timeout 60 python3 -B "$signed/probe.py" "$bin" "$scratch/signed"
run signed-compare diff -qr "$scratch/signed-original" "$scratch/signed"
run unsigned-replay timeout 60 python3 -B "$unsigned/replay.py" "$bin" "$scratch/unsigned"
run unsigned-compare diff -qr "$scratch/unsigned-original" "$scratch/unsigned"
run replay-sha256 shasum -a 256 "$scratch/first/summary.json" "$scratch/canonical/summary.json" "$scratch/signed/summary.json" "$scratch/unsigned/summary.json"

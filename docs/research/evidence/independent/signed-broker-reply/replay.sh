#!/bin/bash
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
base=d10bf5a02ea96bbe5e364634b48ee58365d003b1
candidate=fcb9bf1af4c0bf62f1dcebae976d1016c76dd5d4
evidence=11399d17072849504ce3c9c499000198b1b8e955
frozen=4a54d16c42006f2ffdcbcfb36e419efa0b325f38
study=docs/research/development/signed-broker-reply
scratch="$(cd "$(dirname "$0")" && pwd -P)"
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
mkdir "$scratch/current" "$scratch/frozen" "$scratch/reference"
git -C "$checkout" archive "$evidence" -- docs/research/{r2,m2-rehearsal,h3-feasibility,GOAL.md,2026-12-08-METHODS-ANCHOR-REGISTRATION.md} \
  "$study" docs/research/development/common-reply-boundary/{first.json,rehearse.py} \
  docs/research/development/h1-stream/broker-fixture.py \
  docs/research/development/h1-signed/{signed.fixture.json,trust.fixture.json} | tar -xf - -C "$scratch/current"
git -C "$checkout" archive "$frozen" -- docs/research/{r2,PREREGISTRATION-V2.1.md} \
  docs/research/evidence/v21 docs/research/evidence/v2/allowed-signers | tar -xf - -C "$scratch/frozen"
run patch git -C "$checkout" diff --check "$base" "$evidence"
run code-unchanged git -C "$checkout" diff --exit-code "$candidate" "$evidence" -- docs/research/{r2,m2-rehearsal,h3-feasibility}
run frozen-tag git -C "$checkout" -c "gpg.ssh.allowedSignersFile=$scratch/frozen/docs/research/evidence/v2/allowed-signers" \
  verify-tag c5bff0b55be6e37261740082b231c78c7b152300
git -C "$checkout" show 6a0da4f:docs/research/development/r21-projection/projection.py > "$scratch/projection.py"
cd "$scratch/frozen"
run frozen-manifest shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS
RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" run frozen-build timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml --release --locked --offline
frozen_bin="$scratch/frozen/docs/research/r2/target/release/agentcottage-research"
run frozen-hashes shasum -a 256 "$frozen_bin" "$scratch/projection.py"
run frozen-executable-pin bash -c 'test "$(shasum -a 256 "$1" | cut -d " " -f 1)" = 9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83' _ "$frozen_bin"
run projection-pin bash -c 'test "$(shasum -a 256 "$1" | cut -d " " -f 1)" = c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe' _ "$scratch/projection.py"
cd "$scratch/current"
run source-manifest shasum -a 256 -c "$study/SHA256SUMS"
run evidence-hashes shasum -a 256 "$study/SHA256SUMS" "$study/first.tar.gz" "$study/red.log"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  run "$crate-fmt" timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  run "$crate-test" timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  run "$crate-clippy" timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
run candidate-build timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
run reference-extract tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
bin="$scratch/current/docs/research/r2/target/debug/agentcottage-research"
for round in first second; do
  run "$round-probe" timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$round-probe"
  run "$round-paired" timeout 60 python3 -B "$study/rehearse.py" "$bin" "$frozen_bin" "$scratch/projection.py" "$scratch/$round-paired"
  run "$round-probe-compare" diff -qr "$scratch/$round-probe" "$scratch/reference/probe"
  run "$round-paired-compare" diff -qr "$scratch/$round-paired" "$scratch/reference/paired"
done
run replay-hashes shasum -a 256 "$scratch/first-probe/summary.json" "$scratch/first-paired/summary.json" "$scratch/first-paired/observed.json"

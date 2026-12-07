#!/usr/bin/env bash
set -euo pipefail

review=$(cd "$(dirname "$0")" && pwd -P)
author=$1
scratch=$2
head=eb3b7b0e65c5ef9b061bc54e6e0b38c841cf464e
parent=d9a238da8c8a3dfcdc5e373917fd7d701abfdd10
manifest=docs/research/m2-rehearsal/Cargo.toml
source=docs/research/m2-rehearsal/src/tests.rs

test "$(git -C "$author" rev-parse "$head^")" = "$parent"
git -C "$author" diff --check "$parent" "$head"
mkdir "$scratch/archive"
git -C "$author" archive "$head" -- \
  docs/research/{GOAL.md,M2-PREFLIGHT.md,M2-REVOCATION-EVIDENCE.md,M2-RUN-ANCHOR.md,M2-WIRE-RECEIPTS.md,m2-rehearsal,development/m2-expiring-request} \
  > "$scratch/input.tar"
tar -xf "$scratch/input.tar" -C "$scratch/archive"
cd "$scratch/archive"

shasum -a 256 -c docs/research/development/m2-expiring-request/SHA256SUMS
timeout 55 cargo test --locked --offline --manifest-path "$manifest" --target-dir "$scratch/target"
timeout 40 cargo fmt --check --manifest-path "$manifest"
timeout 55 cargo clippy --locked --offline --all-targets --manifest-path "$manifest" \
  --target-dir "$scratch/target" -- -D warnings

printf '%s  %s\n' e001dd442c42c3400394bb883c3ccdf67f026cd96e9eda22c5264adebb4c49c1 "$source" | shasum -a 256 -c
printf '\n' >> "$source"
cat "$review/deadline_probes.rs" >> "$source"
timeout 46 cargo test --locked --offline --lib --manifest-path "$manifest" \
  --target-dir "$scratch/target" review_ -- --nocapture > "$scratch/probes.log" 2>&1
timeout 50 cargo test --locked --offline --manifest-path "$manifest" \
  --target-dir "$scratch/target" -- --nocapture > "$scratch/combined.log" 2>&1
for run in probes combined; do
  LC_ALL=C awk '/^\{"case":/' "$scratch/$run.log" | LC_ALL=C sort > "$scratch/$run.jsonl"
  cmp "$scratch/$run.jsonl" "$review/first.jsonl"
done

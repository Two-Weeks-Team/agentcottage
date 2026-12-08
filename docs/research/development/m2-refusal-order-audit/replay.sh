#!/usr/bin/env bash
set -euo pipefail

lane=$(cd "$(dirname "$0")" && pwd -P)
repo=$1
out=$2
prior_lane=docs/research/development/m2-refusal-exchange
prior=3ddcbfaf2fa6adeac9b611cb33613619fb42a90c
mkdir "$out" "$out/published" "$out/variant"
git -C "$repo" archive "$prior" -- "$prior_lane" | tar -xf - -C "$out/published"
source="$out/published/$prior_lane"
(cd "$source" && shasum -a 256 -c SHA256SUMS)
cp "$source/replay.sh" "$source/capture.rs" "$source/pins.json" "$source/audit_capture.py" "$out/variant/"
timeout 10 python3 -B "$lane/variant.py" "$source/probe.rs" > "$out/variant/probe.rs"
bash -x "$out/variant/replay.sh" "$repo" "$out/clock-gap"
cmp "$source/evidence/first.json" "$out/clock-gap/summary.json"
cmp "$source/evidence/first-audit.json" "$out/clock-gap/audit.json"
pin=$(shasum -a 256 "$out/clock-gap/capture.json" | cut -d ' ' -f 1)
timeout 25 python3 -B "$lane/audit_order.py" "$source/audit_capture.py" \
    "$source/evidence/first-capture.json" "$out/clock-gap/capture.json" "$pin" > "$out/first.json"
rg 'test result:' "$out/clock-gap/rust.log"
shasum -a 256 "$out/clock-gap/capture.json" "$out/first.json"

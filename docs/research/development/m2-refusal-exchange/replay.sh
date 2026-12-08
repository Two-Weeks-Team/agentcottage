#!/bin/sh
set -eu

lane=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$1
out=$2
crate=docs/research/m2-rehearsal
mkdir "$out" "$out/source"
head=$(python3 -B -c 'import json,sys; print(json.load(open(sys.argv[1]))["source_head"])' "$lane/pins.json")
git -C "$repo" archive "$head" -- "$crate" > "$out/exact.tar"
tar -xf "$out/exact.tar" -C "$out/source"
python3 -B - "$lane/pins.json" "$out/source/$crate" <<'PY'
from hashlib import sha256
import json
from pathlib import Path
import sys

pins = json.loads(Path(sys.argv[1]).read_bytes())
folder = Path(sys.argv[2])
for path, expected in pins["source_files"].items():
    assert sha256((folder / path).read_bytes()).hexdigest() == expected, path
PY
cat "$lane/capture.rs" >> "$out/source/$crate/src/wire.rs"
cat "$lane/probe.rs" >> "$out/source/$crate/src/tests.rs"
M2_REFUSAL_CAPTURE_OUTPUT="$out/capture.json" timeout 65 cargo test --locked --offline \
    --manifest-path "$out/source/$crate/Cargo.toml" --target-dir "$out/target" \
    -- --nocapture > "$out/rust.log" 2>&1
rg -N '^refusal-exchange ' "$out/rust.log" | cut -d ' ' -f 2- > "$out/summary.json"
sha=$(shasum -a 256 "$out/capture.json" | cut -d ' ' -f 1)
timeout 30 python3 -B "$lane/audit_capture.py" "$out/capture.json" "$sha" > "$out/audit.json"

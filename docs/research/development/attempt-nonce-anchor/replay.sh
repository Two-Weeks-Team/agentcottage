#!/bin/bash
set -eu

study="$(cd "$(dirname "$0")" && pwd -P)"
output=$1
mkdir "$output"
output="$(cd "$output" && pwd -P)"
cd "$study"
journal=../attempt-nonce-journal/journal.py
older=../attempt-nonce-journal/fixture
original="$output/current.sqlite"
rollback="$output/rollback.sqlite"
fork="$output/alternate.sqlite"

reserve() {
    local pin
    pin="$(shasum -a 256 "$2" | cut -d ' ' -f 1)"
    timeout 10 python3 -B "$journal" reserve "$1" "$2" "$pin"
}
timeout 10 python3 -B "$journal" init "$original" synthetic-journal-a
reserve "$original" "$older/alpha.json" > "$output/alpha-receipt.json"
cp "$original" "$rollback"
cp "$original" "$fork"
reserve "$original" "$older/beta.json" > "$output/beta-receipt.json"
reserve "$fork" fixture/fork-batch.json > "$output/alternate-receipt.json"
timeout 10 python3 -B anchor.py capture "$original" > "$output/checkpoint.json"
cmp fixture/checkpoint-alpha-beta.json "$output/checkpoint.json"

verify() {
    local label=$1
    local db=$2
    local checkpoint="fixture/checkpoint-$3.json"
    local expected=$4
    local pin
    local rc=0
    pin="$(shasum -a 256 "$checkpoint" | cut -d ' ' -f 1)"
    timeout 10 python3 -B anchor.py verify "$db" "$checkpoint" "$pin" \
        > "$output/$label.json" 2> "$output/$label.stderr" || rc=$?
    printf '%s\n' "$rc" > "$output/$label.exit"
    test "$rc" -eq "$expected"
    if test "$rc" -ne 0; then
        test ! -s "$output/$label.json"
    fi
}
verify prior_pins_original "$original" alpha 0
verify prior_pins_fork "$fork" alpha 0
verify newer_pins_original "$original" alpha-beta 0
verify newer_rejects_fork "$fork" alpha-beta 2
verify newer_rejects_rollback "$rollback" alpha-beta 2

python3 -B - "$output" <<'PY'
import json
from pathlib import Path
import sys

folder = Path(sys.argv[1])
checks = {}
for exit_file in sorted(folder.glob("*.exit")):
    label = exit_file.stem
    status = int(exit_file.read_text())
    checks[label] = {
        "exit": status,
        "diagnostic": (folder / f"{label}.stderr").read_text().strip(),
        "report": json.loads((folder / f"{label}.json").read_bytes()) if status == 0 else None,
    }
common = checks["prior_pins_original"]["report"], checks["prior_pins_fork"]["report"]
assert common[0]["witnessed_checkpoint_sha256"] == common[1]["witnessed_checkpoint_sha256"]
assert common[0]["observed_checkpoint_sha256"] != common[1]["observed_checkpoint_sha256"]
result = {"scope": "synthetic read-only checkpoint coverage", "checks": checks}
(folder / "summary.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")
PY

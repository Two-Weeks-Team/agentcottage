#!/bin/bash
set -eu

study="$(cd "$(dirname "$0")" && pwd -P)"
output=$1
mkdir "$output"
output="$(cd "$output" && pwd -P)"
database="$output/journal.sqlite"
cd "$study"

python3 -B journal.py init "$database" synthetic-journal-a
run() {
    local step=$1
    local verb=$2
    local fixture=$3
    local expected=$4
    local input="fixture/$fixture.json"
    local pin
    local rc=0
    pin="$(shasum -a 256 "$input" | cut -d ' ' -f 1)"
    timeout 10 python3 -B journal.py "$verb" "$database" "$input" "$pin" \
        > "$output/$step.json" 2> "$output/$step.stderr" || rc=$?
    printf '%s\n' "$rc" > "$output/$step.exit"
    test "$rc" -eq "$expected"
    if test "$rc" -ne 0; then
        test ! -s "$output/$step.json"
    fi
}

run reserve_alpha reserve alpha 0
run audit_alpha audit alpha 0
cmp "$output/reserve_alpha.json" "$output/audit_alpha.json"
run repeat_alpha reserve alpha 2
run cross_cohort reserve foreign 2
run conflict_batch reserve conflict 2
run audit_rolled_back audit conflict 2
run reserve_beta reserve beta 0
run audit_beta audit beta 0
cmp "$output/reserve_beta.json" "$output/audit_beta.json"

python3 -B - "$output" <<'PY'
import json
from pathlib import Path
import sys

folder = Path(sys.argv[1])
rows = {}
for file in sorted(folder.glob("*.exit")):
    name = file.stem
    status = int(file.read_text())
    rows[name] = {
        "exit": status,
        "diagnostic": (folder / f"{name}.stderr").read_text().strip(),
        "receipt": json.loads((folder / f"{name}.json").read_bytes()) if status == 0 else None,
    }
report = {
    "scope": "disposable local synthetic reservation journal",
    "alpha_audit_matches_reservation": (folder / "reserve_alpha.json").read_bytes() == (folder / "audit_alpha.json").read_bytes(),
    "beta_audit_matches_reservation": (folder / "reserve_beta.json").read_bytes() == (folder / "audit_beta.json").read_bytes(),
    "commands": rows,
}
(folder / "summary.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")
PY

#!/usr/bin/env bash
set -euo pipefail

lane=$(cd "$(dirname "$0")" && pwd -P)
repo=$1
binary=$2
out=$3
original=docs/research/development/h3-observation-composition
head=958e3adff1ca270141f3cf5f6a3b20980395f7ab
mkdir "$out" "$out/old_source"
git -C "$repo" archive "$head" -- "$original" | tar -xf - -C "$out/old_source"
source="$out/old_source/$original"
(cd "$source" && shasum -a 256 -c SHA256SUMS)
(cd "$lane" && shasum -a 256 -c FIXTURE-SHA256SUMS && timeout 12 python3 -B -m unittest -v test_chronology)
bash -x "$source/replay.sh" "$repo" "$binary" "$out/original"
for pair in blind-commands.json:fixture/blind-commands.json observations.json:fixture/observations.json \
    first-admission.json:admission.json first-probe.json:first-probe.json first-result.json:result.json; do
    cmp "$source/evidence/${pair%%:*}" "$out/original/${pair#*:}"
done
for operation in describe prepare-contrasts; do
    test "$(cat "$out/original/$operation.exit")" = 2
    test ! -s "$out/original/$operation.stdout"
done
rg 'test result:' "$out/original/rust.log"
timeout 15 python3 -B "$lane/audit.py" "$source" "$out/original" > "$out/first.json"
shasum -a 256 "$out/first.json"

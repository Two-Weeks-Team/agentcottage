#!/bin/sh
set -eu

lane=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$1
binary=$2
out=$3
mkdir "$out"

timeout 35 python3 -B "$lane/prepare_fixture.py" "$repo" "$binary" "$out/fixture"
plan="$out/fixture/plan.json"
observation="$out/fixture/observations.json"
plan_sha=$(shasum -a 256 "$plan" | cut -d ' ' -f 1)
observation_sha=$(shasum -a 256 "$observation" | cut -d ' ' -f 1)
timeout 20 python3 -B "$lane/verify.py" "$out/fixture" "$observation" "$observation_sha" > "$out/admission.json"
timeout 20 python3 -B "$lane/test_verify.py" "$out/fixture" -v > "$out/python.log" 2>&1

for operation in describe prepare-contrasts; do
    result=0
    timeout 10 "$binary" "$operation" "$plan" "$plan_sha" "$observation" "$observation_sha" \
        > "$out/$operation.stdout" 2> "$out/$operation.stderr" || result=$?
    printf '%s\n' "$result" > "$out/$operation.exit"
    test "$result" = 2
    test ! -s "$out/$operation.stdout"
    rg -qx 'descriptive feasibility requires independently observed work episodes' "$out/$operation.stderr"
done

crate=docs/research/h3-feasibility
head=$(python3 -B -c 'import json,sys; print(json.load(open(sys.argv[1]))["h3_source"])' "$lane/contract.json")
mkdir "$out/source"
git -C "$repo" archive "$head" -- "$crate" > "$out/rust-source.tar"
tar -xf "$out/rust-source.tar" -C "$out/source"
cat "$lane/probe.rs" >> "$out/source/$crate/src/report.rs"
H3_COMPOSITION_PLAN="$plan" H3_COMPOSITION_OBSERVATIONS="$observation" \
    timeout 60 cargo test --locked --offline --manifest-path "$out/source/$crate/Cargo.toml" \
    --target-dir "$out/target" -- --nocapture > "$out/rust.log" 2>&1
rg -N '^synthetic-composition ' "$out/rust.log" | cut -d ' ' -f 2- > "$out/first-probe.json"
timeout 10 python3 -B "$lane/check_probe.py" "$out/first-probe.json" > "$out/result.json"

#!/bin/sh
# Run from the root of a clean candidate archive. Use one scratch output directory.
set -eu
study=docs/research/development/h1-resilient
manifest=docs/research/r2/Cargo.toml
output=${1:?output directory required}
python=${AGENTCOTTAGE_FIGURE_PYTHON:-python3}
export CARGO_TERM_COLOR=never
mkdir -p "$output"

check() {
  printf '\n$ timeout 60'
  printf ' %s' "$@"
  printf '\n'
  timeout 60 "$@"
  printf 'exit=0\n'
}

rustc --version
cargo --version
for crate in r2 m2-rehearsal h3-feasibility; do
  crate_manifest="docs/research/$crate/Cargo.toml"
  check cargo fmt --manifest-path "$crate_manifest" -- --check
  check cargo test --manifest-path "$crate_manifest" --offline --locked
  check cargo clippy --manifest-path "$crate_manifest" --offline --locked --all-targets -- -D warnings
done

printf '\n$ timeout 60 cargo test --offline --locked --manifest-path %s resilient_inquiry -- --nocapture --test-threads=1\n' "$manifest"
timeout 60 cargo test --offline --locked --manifest-path "$manifest" resilient_inquiry -- --nocapture --test-threads=1 > "$output/green.log" 2>&1
awk 'match($0, /H1_MASK\t/) { print substr($0, RSTART) }' "$output/green.log" > "$output/profile.tsv"
test "$(wc -l < "$output/profile.tsv" | tr -d ' ')" -eq 16
printf 'exit=0; extracted masks=16\n'

printf '\n$ timeout 60 cargo run --offline --locked --manifest-path %s -- run-resilient-development %s/cli-fixture.json\n' "$manifest" "$study"
timeout 60 cargo run --offline --locked --manifest-path "$manifest" -- run-resilient-development "$study/cli-fixture.json" > "$output/cli-first.json"
timeout 60 cargo run --offline --locked --manifest-path "$manifest" -- run-resilient-development "$study/cli-fixture.json" > "$output/cli-replay.json"
cmp "$output/cli-first.json" "$output/cli-replay.json"
jq -e '.rows[0] | .candidate.source.day == 80
    and .candidate.confirmation.day == 80
    and .candidate.attempts == ["normal-1","normal-2"]
    and .charged_contacts == 3 and .schedule_broadcast.source.day == 80' "$output/cli-first.json"
jq -e '.rows[1] | .candidate.source.day == 81 and .candidate.confirmation == null
    and .candidate.attempts == ["normal-1","normal-2","normal-3","normal-4"]
    and .charged_contacts == 4 and .schedule_broadcast.source.day == 81' "$output/cli-first.json"
old_cli_code=0
timeout 60 cargo run --offline --locked --manifest-path "$manifest" -- run "$study/cli-fixture.json" > "$output/historical-cli.log" 2>&1 || old_cli_code=$?
test "$old_cli_code" -eq 2
rg -F 'unknown field `case`' "$output/historical-cli.log"
printf 'exit=0; replay identical; historical command rejects development manifest (exit 2)\n'

check "$python" "$study/render.py" "$output/profile.tsv" "$output/AgentCottage-H1-Resilience.png"
check "$python" "$study/render.py" "$output/profile.tsv" "$output/h1-replay.png"
cmp "$output/AgentCottage-H1-Resilience.png" "$output/h1-replay.png"
printf 'figure replay identical\n'

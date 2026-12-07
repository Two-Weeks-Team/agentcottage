#!/bin/sh
# Offline witness/candidate/ledger rehearsal with synthetic readbacks and keys.
set -eu
umask 077
study=docs/research/development/h1-witness
ledger=docs/research/development/h1-ledger
manifest=docs/research/r2/Cargo.toml
out=${1:?output directory required}
python=${AGENTCOTTAGE_FIXTURE_PYTHON:-python3}
mkdir -p "$out"
run() {
  timeout 60 cargo run --quiet --offline --locked --manifest-path "$manifest" -- "$@"
}
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
prepare() {
  run prepare-h1-coverage "$study/$1.directory.json" "$(sha "$study/$1.directory.json")" \
    "$study/trust.fixture.json" "$(sha "$study/trust.fixture.json")" "$2"
}
timeout 60 "$python" "$study/rehearse.py" inputs "$out/regenerated"
for fixture in complete.capture complete.directory contradicted.capture contradicted.directory trust.fixture; do
  cmp "$out/regenerated/$fixture.json" "$study/$fixture.json"
done
for execution in first replay; do
  prepare complete "$study/complete.capture.json" > "$out/prepared-$execution.json"
done
cmp "$out/prepared-first.json" "$out/prepared-replay.json"
jq -e '.prepared | .checked_routes==4 and .scope=="h1_private_witness_preparation_only"
       and (.statement | contains("synthetic-complete-normal") | not)' "$out/prepared-first.json"

denied=0
prepare contradicted "$study/contradicted.capture.json" > "$out/late.out" 2> "$out/late.err" || denied=$?
test "$denied" -eq 2
test ! -s "$out/late.out"
rg -Fxq 'snapshot has a contradictory governing receipt' "$out/late.err"
printf 'Correctly pinned snapshot with a late governing receipt contains no signable statement (exit 2)\n'

cp "$study/complete.capture.json" "$out/changed.capture.json"
printf ' ' >> "$out/changed.capture.json"
denied=0
prepare complete "$out/changed.capture.json" > "$out/bad-sha.out" 2> "$out/bad-sha.err" || denied=$?
test "$denied" -eq 2
test ! -s "$out/bad-sha.out"
rg -Fxq 'private readbacks do not match the pinned snapshot digest' "$out/bad-sha.err"
printf 'Snapshot byte mutation denied before statement emission (exit 2)\n'

for execution in first replay; do
  timeout 60 "$python" "$study/rehearse.py" sign-prepared "$out/prepared-$execution.json" "$out/fixtures-$execution.json"
  run run-resilient-signed-development "$out/fixtures-$execution.json" "$(sha "$out/fixtures-$execution.json")" \
     "$study/trust.fixture.json" "$(sha "$study/trust.fixture.json")" > "$out/candidate-$execution.json"
done
cmp "$out/fixtures-first.json" "$out/fixtures-replay.json"
cmp "$out/candidate-first.json" "$out/candidate-replay.json"
jq -e '.rows[0] | .relied_on_proof and .candidate.source.day==80
  and .candidate.attempts==["normal-1","normal-2"]
  and [.checks[].verified]==[true,true]' "$out/candidate-first.json"
jq -e '.rows[1] | (.relied_on_proof|not) and .candidate.source.day==81
  and .candidate.attempts==["normal-1","normal-2","normal-3","normal-4"]
  and .checks==[]' "$out/candidate-first.json"

# This exact, public two-root test is prescribed to match the frozen meter.
jq '{
  schema: "agentcottage.h1.policy-requests.v1",
  profile: "public-two-root-ledger-rehearsal",
  arms: ["candidate","schedule_broadcast"],
  roots: [.rows[].id],
  rows: [
    .rows[] as $row
    | ["candidate","schedule_broadcast"][] as $arm
    | {
      arm: $arm,
      root: $row.id,
      relied_on_proof: ($arm == "candidate" and $row.relied_on_proof),
      attempts: ($row[$arm].attempts | to_entries | map({
        id: ($row.id + "/" + $arm + "/" + ((.key + 1)|tostring)),
        kind: "schedule",
        endpoint: .value
      }))
    }
  ]
}' "$out/candidate-first.json" > "$out/policy.json"
cmp "$out/policy.json" "$ledger/policy.fixture.json"
run audit-h1-ledger "$out/policy.json" "$(sha "$out/policy.json")" \
  "$ledger/meter.fixture.json" "$(sha "$ledger/meter.fixture.json")" \
  "$ledger/allocation.fixture.json" "$(sha "$ledger/allocation.fixture.json")" > "$out/audit.json"
cmp "$out/audit.json" "$ledger/audit-first.json"
printf 'Witness preparation, candidate trace and metered accounting replayed\n'

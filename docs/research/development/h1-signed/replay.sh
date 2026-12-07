#!/bin/sh
# Run from the repository root with the public development fixtures.
set -eu
umask 077
study=docs/research/development/h1-signed
ledger=docs/research/development/h1-ledger
manifest=docs/research/r2/Cargo.toml
out=${1:?output directory required}
mkdir -p "$out"
run() {
  timeout 60 cargo run --quiet --offline --locked --manifest-path "$manifest" -- "$@"
}
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}

fixtures="$study/signed.fixture.json"
trust="$study/trust.fixture.json"
for execution in first replay; do
  run run-resilient-signed-development "$fixtures" "$(sha "$fixtures")" "$trust" "$(sha "$trust")" > "$out/$execution.json"
done
cmp "$out/first.json" "$out/replay.json"
jq -e --arg fixtures "$(sha "$fixtures")" --arg trust "$(sha "$trust")" \
  '.fixtures_sha256 == $fixtures and .trust_sha256 == $trust' "$out/first.json"
jq -e '.rows[0] | .relied_on_proof
  and .candidate.attempts == ["normal-1","normal-2"]
  and .candidate.source.day == 80 and .schedule_broadcast.source.day == 80
  and [.checks[].verified] == [true,true]' "$out/first.json"
jq -e '.rows[1] | (.relied_on_proof | not)
  and .candidate.attempts == ["normal-1","normal-2","normal-3","normal-4"]
  and .candidate.source.day == 81 and .schedule_broadcast.source.day == 81
  and [.checks[].verified] == [false,false]' "$out/first.json"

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
}' "$out/first.json" > "$out/policy.json"
cmp "$out/policy.json" "$ledger/policy.fixture.json"
run audit-h1-ledger "$out/policy.json" "$(sha "$out/policy.json")" \
  "$ledger/meter.fixture.json" "$(sha "$ledger/meter.fixture.json")" \
  "$ledger/allocation.fixture.json" "$(sha "$ledger/allocation.fixture.json")" > "$out/audit.json"
cmp "$out/audit.json" "$ledger/audit-first.json"
printf 'Signed trace reconciles with the public meter and reproduces the prior ledger output\n'

status=0
run run-resilient-signed-development "$fixtures" "$(sha "$fixtures")" "$trust" "$(sha "$fixtures")" > "$out/bad-trust.out" 2> "$out/bad-trust.err" || status=$?
test "$status" -eq 2
test ! -s "$out/bad-trust.out"
rg -Fxq 'coverage trust manifest does not match its pinned SHA-256' "$out/bad-trust.err"
printf 'Mismatched trust pin denied with exit 2 and empty stdout\n'

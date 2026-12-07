#!/bin/sh
# From a clean repository archive. The two-root fixtures have no live actors.
set -eu
umask 077
study=docs/research/development/h1-ledger
manifest=docs/research/r2/Cargo.toml
result_dir=${1:?output directory required}
mkdir -p "$result_dir"

run() {
  timeout 60 cargo run --quiet --locked --offline --manifest-path "$manifest" -- "$@"
}
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
run run-resilient-development docs/research/development/h1-resilient/cli-fixture.json > "$result_dir/resilient-first.json"
cmp "$result_dir/resilient-first.json" docs/research/development/h1-resilient/cli-first.json

# Fixed two-root adapter. In these roots exclusively, shortened schedule
# inquiry requires relying on proof. Other workload adapters must report it.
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
      relied_on_proof: ($arm == "candidate" and ($row[$arm].attempts | length) < ($row.schedule_broadcast.attempts | length)),
      attempts: ($row[$arm].attempts | to_entries | map({
        id: ($row.id + "/" + $arm + "/" + ((.key + 1)|tostring)),
        kind: "schedule",
        endpoint: .value
      }))
    }
  ]
}' "$result_dir/resilient-first.json" > "$result_dir/policy.json"
policy="$result_dir/policy.json"
meter="$study/meter.fixture.json"
plan="$study/allocation.fixture.json"
for execution in first replay; do
  run audit-h1-ledger "$policy" "$(sha "$policy")" "$meter" "$(sha "$meter")" "$plan" "$(sha "$plan")" > "$result_dir/audit-$execution.json"
done
cmp "$result_dir/audit-first.json" "$result_dir/audit-replay.json"
jq -e -c '.report | select(.evidence=="development_fixture"
  and .physical_contacts==15
  and .arms.candidate.standalone_contacts==7
  and .arms.candidate.standalone_pre_episode_contacts==1
  and .arms.candidate.physical_by_outcome.timeout==1
  and .arms.schedule_broadcast.standalone_contacts==8
  and .candidate_contact_margin_met==null)' "$result_dir/audit-first.json"

wrong_sha_rc=0
run audit-h1-ledger "$policy" "$(sha "$meter")" "$meter" "$(sha "$meter")" "$plan" "$(sha "$plan")" > "$result_dir/wrong-digest.out" 2> "$result_dir/wrong-digest.err" || wrong_sha_rc=$?
test "$wrong_sha_rc" -eq 2
test ! -s "$result_dir/wrong-digest.out"
rg -Fq 'input does not match the pinned SHA-256' "$result_dir/wrong-digest.err"
printf 'mismatched policy digest rejected with exit 2 and empty stdout\n'

jq '.rows |= map(select(.request_id!="metered-pre-run-refresh"))' "$plan" > "$result_dir/missing-allocation.json"
missing_rc=0
run audit-h1-ledger "$policy" "$(sha "$policy")" "$meter" "$(sha "$meter")" "$result_dir/missing-allocation.json" "$(sha "$result_dir/missing-allocation.json")" > "$result_dir/missing-allocation.out" 2> "$result_dir/missing-allocation.err" || missing_rc=$?
test "$missing_rc" -eq 2
test ! -s "$result_dir/missing-allocation.out"
rg -Fq 'metered-pre-run-refresh: missing allocation' "$result_dir/missing-allocation.err"
printf 'correctly rehashed allocation with a missing request rejected with exit 2 and empty stdout\n'

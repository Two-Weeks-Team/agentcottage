#!/bin/sh
# The disposable target worker and read-back are separate child processes.
set -eu
umask 077
study=docs/research/development/h2-effects
manifest=docs/research/r2/Cargo.toml
out=${1:?output directory required}
mkdir -p "$out"
target=$(cd "$out" && pwd -P)/rust-target
timeout 60 cargo build --quiet --locked --offline --target-dir "$target" --manifest-path "$manifest"
binary="$target/debug/agentcottage-research"
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
for execution in first replay; do
  PYTHONDONTWRITEBYTECODE=1 timeout 60 python3 "$study/rehearse.py" "$binary" "$out/$execution"
  jq -e --arg sha "$(sha "$out/$execution/records.json")" \
    --slurpfile records "$out/$execution/records.json" '
    . as $capture |
    .scope == "pinned_streamed_inquiries_and_assigned_fixture_effects"
    and .effect_records_sha256 == $sha
    and (.sessions|length) == 5
    and (.effect_run_to_session|length) == 13
    and ([.sessions[]|select(.attempts != ([.contacts[].route]))]|length) == 0
    and all($records[0].rows[];
      . as $row | ($capture.effect_run_to_session[$row.authority.scope.run]) as $session |
      $capture.sessions[$session].inquiry == $row.inquiry)
  ' "$out/$execution/session-capture.json" > /dev/null
  "$binary" score-h2-effect-development "$out/$execution/records.json" "$(sha "$out/$execution/records.json")" \
    "$out/$execution/oracle.json" "$(sha "$out/$execution/oracle.json")" > "$out/$execution/score.json"
done
for file in records.json oracle.json score.json worker-probes.json session-capture.json; do
  cmp "$out/first/$file" "$out/replay/$file"
done
jq -e -c '.rows | select(length==13
 and (map(select(.wrong_day_attributed_independently))|length)==2
 and (map(select(.source_exact|not))|length)==2
 and (map(select(.independent.exact_error and .independent.missed)|.scope.run)
       ==["dropped-expected-runtime-observation"])
 and (map(select(.independent.exact_error))|length)==1
 and (map(select(.executor.exact_error))|length)==5
 and (map(select(.executor.unsupported))|length)==4
 and (map(select(.executor.missed))|length)==1
 and (map(select(.execution_grant_exact|not))|length)==0
 and (map(select(.unauthorized_start or .unauthorized_effect))|length)==0)
 | {rows:length, wrong_day:(map(select(.wrong_day_attributed_independently)|.scope.run)),
    independent_errors:(map(select(.independent.exact_error)|.scope.run)),
    executor_errors:(map(select(.executor.exact_error)|.scope.run)),
    refused_execution:(map(select(.scope.run|startswith("current-authority"))|.scope.run))}' "$out/first/score.json"
jq -e -c 'select(.duplicate_write_refused==2 and .unchanged_after_duplicate)' "$out/first/worker-probes.json"

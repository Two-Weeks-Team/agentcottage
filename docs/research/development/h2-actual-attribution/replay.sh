#!/bin/sh
set -eu
umask 077
out=$1
baseline=docs/research/development/h2-effects
sh "$baseline/replay.sh" "$out/compatible"
for file in records.json oracle.json score.json worker-probes.json session-capture.json; do
  cmp "$out/compatible/first/$file" "$baseline/$file"
done
binary="$(cd "$out/compatible" && pwd -P)/rust-target/debug/agentcottage-research"
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
export PYTHONDONTWRITEBYTECODE=1
for execution in first replay; do
  result="$out/$execution"
  timeout 60 python3 "$baseline/rehearse.py" "$binary" "$result" --actual-attribution
  records="$result/records.json"
  oracle="$result/oracle.json"
  "$binary" score-h2-effect-development-v2 "$records" "$(sha "$records")" "$oracle" "$(sha "$oracle")" \
    > "$result/score.json"
  jq -e --slurpfile observations "$records" '
    (.rows[] | select(.scope.run == "correct-source-wrong-write")) as $row |
    (.actual_attribution[] | select(.scope.run == "correct-source-wrong-write")) as $effect |
    ($observations[0].rows[] | select(.authority.scope.run == "correct-source-wrong-write")) as $raw |
    (.schema == "agentcottage.h2.effect-development-score.v2")
    and (.rows|length == 14) and (.actual_attribution|length == 14)
    and $row.source_exact and $row.execution_grant_exact
    and ($row.actual_effect.day == 80)
    and ($row.reference_confirmation == null) and ($row.independent.confirmation == null)
    and $row.executor.unsupported
    and $effect.attribution.effect_differs_from_selection
    and ($effect.attribution.independently_attributed_effect == $row.actual_effect)
    and ($raw.runtime_observation.bytes == $raw.audit_readback.bytes)
    and ($raw.inquiry.source.day == 81 and $raw.execution.claim.day == 81)
  ' "$result/score.json" > /dev/null

  private="$result/private-looking-custody-path.json"
  cp "$records" "$private"
  rc=0
  "$binary" score-h2-effect-development-v2 "$private" invalid "$oracle" "$(sha "$oracle")" \
    > "$result/refusal-stdout" 2> "$result/refusal-stderr" || rc=$?
  test "$rc" = 2
  test ! -s "$result/refusal-stdout"
  test "$(cat "$result/refusal-stderr")" = "input for H2 effect records does not match the pinned SHA-256"
  jq -nc --arg diagnostic "$(cat "$result/refusal-stderr")" \
    '{exit:2, stdout_empty:true, diagnostic:$diagnostic}' > "$result/refusal.json"
  rm "$private" "$result/refusal-stdout" "$result/refusal-stderr"
done
diff -qr "$out/first" "$out/replay"
jq -c '. as $score | .rows[] | select(.scope.run == "correct-source-wrong-write")
  | {source_exact, actual_day:.actual_effect.day, intended_confirmation:.independent.confirmation,
     executor_unsupported:.executor.unsupported,
     attribution:($score.actual_attribution[]|select(.scope.run == "correct-source-wrong-write").attribution)}' \
  "$out/first/score.json"
cat "$out/first/refusal.json"

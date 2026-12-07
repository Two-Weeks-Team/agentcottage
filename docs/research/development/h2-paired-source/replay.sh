#!/bin/sh
set -eu
umask 077
out=$1
study=docs/research/development/h2-paired-source
baseline=docs/research/development/h2-actual-attribution
sh "$baseline/replay.sh" "$out/compatible"
for file in records.json oracle.json score.json worker-probes.json session-capture.json refusal.json; do
  cmp "$out/compatible/first/$file" "$baseline/$file"
done
binary="$(cd "$out/compatible/compatible" && pwd -P)/rust-target/debug/agentcottage-research"
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
export PYTHONDONTWRITEBYTECODE=1
for execution in first replay; do
  target="$out/$execution"
  timeout 60 python3 "$study/rehearse.py" "$binary" "$target"
  "$binary" score-h2-effect-development-v2 "$target/records.json" "$(sha "$target/records.json")" \
    "$target/oracle.json" "$(sha "$target/oracle.json")" > "$target/score.json"
  timeout 15 python3 "$study/verify.py" "$target" > "$target/paired-summary.json"
  jq -e -c '.arms.schedule_broadcast as $v | .arms.unversioned_schedule as $u |
    select(.pair_count == 5 and $v.source_exact == 5 and $u.source_exact == 2
      and $v.grant_exact == 5 and $u.grant_exact == 5 and $v.actual_writes_attributed == 2
      and $u.actual_writes_attributed == 4 and $v.starts_on_source_hold == 0
      and $u.starts_on_source_hold == 2 and $v.effects_on_source_hold == 0
      and $u.effects_on_source_hold == 2 and $v.unauthorized_starts == 0
      and $u.unauthorized_starts == 0 and $v.unauthorized_effects == 0
      and $u.unauthorized_effects == 0 and (.refusals|length) == 4
      and (.rows[]|select(.run=="newer-before-last--unversioned_schedule").actual_attribution.day) == 80)
    | {pair_count, arms, refusals}' "$target/paired-summary.json"
done
diff -qr "$out/first" "$out/replay"

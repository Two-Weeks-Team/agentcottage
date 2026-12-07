#!/bin/sh
set -eu
umask 077
out=$1
scorer=$2
frozen=$3
bridge=$4
study=docs/research/development/h1-crossed-integration
sha() {
  shasum -a 256 "$1" | awk '{print $1}'
}
export PYTHONDONTWRITEBYTECODE=1
for execution in first replay; do
  result="$out/$execution"
  timeout 60 python3 "$study/rehearse.py" "$frozen" "$bridge" "$result"
  rc=0
  timeout 30 "$scorer" score-h1-crossed-development \
    "$result/plan.json" "$(sha "$result/plan.json")" \
    "$result/oracle.json" "$(sha "$result/oracle.json")" \
    "$result/runs.json" "$(sha "$result/runs.json")" > "$result/score.json" || rc=$?
  test "$rc" = 1
  jq -ce '.report |
    select(.primary_passed == 0 and .primary_failed == 0 and .primary_inconclusive == 99
      and .primary_disposition == "inconclusive" and (.cells|length)==144
      and all(.cells[]; .reason=="independently operated comparator missing"
        and .disposition=="inconclusive" and (.arms|length)==3
        and .arms.candidate.exact==12 and .arms.schedule_broadcast.exact==12
        and .arms.schedule_broadcast.charged==26 and .arms.frozen_r21.exact==12
        and (.compared|length)==2))
    | {cells:(.cells|length),primary_passed,primary_failed,primary_inconclusive,
       cells_with_observed_candidate_at_18_or_fewer:([.cells[]|select(.arms.candidate.charged<=18)]|length),
       frozen_charged:(.cells | group_by(.key.registry) |
          map({registry:.[0].key.registry, contacts:([.[].arms.frozen_r21.charged]|unique)}))}
    | select(.cells_with_observed_candidate_at_18_or_fewer==99
      and .frozen_charged==[{"registry":"complete","contacts":[16]},
        {"registry":"intermittent","contacts":[23]}, {"registry":"unavailable","contacts":[30]}])
  ' "$result/score.json" > "$result/summary.json"
  cat "$result/summary.json"
done
diff -qr "$out/first" "$out/replay"

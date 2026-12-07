#!/bin/sh
set -eu
umask 077
out=$1
current=$2
frozen=$3
bridge=$4
study=docs/research/development/common-reply-boundary
mkdir -p "$out"
export PYTHONDONTWRITEBYTECODE=1
for execution in first replay; do
  timeout 60 python3 "$study/rehearse.py" "$current" "$frozen" "$bridge" > "$out/$execution.json"
done
cmp "$out/first.json" "$out/replay.json"
timeout 30 python3 docs/research/development/h1-stream/broker-fixture.py \
  "$current" --macos-sandbox > "$out/legacy-stream.json"
cmp "$out/legacy-stream.json" docs/research/development/h1-stream/first.json
jq -ce '{
  ordinary: (.ordinary | map_values({
    charged:([.current.meter[].charged]|add), first_outcome:.current.meter[0].outcome,
    current_source:.current.source, frozen_source:.frozen.source})),
  registry: (.registry | map_values({
    charged:([.meter[].charged]|add), first_outcome:.meter[0].outcome, source}))}
' "$out/first.json"

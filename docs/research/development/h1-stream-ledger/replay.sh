#!/bin/sh
set -eu
umask 077
study=docs/research/development/h1-stream-ledger
out=$1
binary=$2
mkdir -p "$out"
export PYTHONDONTWRITEBYTECODE=1
for erased in 1 2 3; do
  timeout 90 python3 "$study/rehearse.py" "$binary" "$erased" "$out"
done
jq -se 'length == 204
  and ([.[]|select(.candidate_source_exact == 12 and .broadcast_source_exact == 12)]|length)==204
  and ([.[]|select(.margin)]|length)==51
  and ([.[]|select(.profile == "no-proof" and .extra == 0 and .candidate == 26)]|length)==3
' "$out"/role-1/profile.jsonl "$out"/role-2/profile.jsonl "$out"/role-3/profile.jsonl

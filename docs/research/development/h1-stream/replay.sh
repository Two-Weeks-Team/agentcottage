#!/bin/sh
set -eu
umask 077
out=${1:?output directory required}
shift
study=docs/research/development/h1-stream
manifest=docs/research/r2/Cargo.toml
mkdir -p "$out"
target=$(cd "$out" && pwd -P)/rust-target
timeout 60 cargo build --quiet --locked --offline --target-dir "$target" --manifest-path "$manifest"
for execution in first replay; do
  timeout 60 python3 "$study/broker-fixture.py" "$target/debug/agentcottage-research" "$@" \
    > "$out/$execution.json"
done
cmp "$out/first.json" "$out/replay.json"
jq -e -c '{
  scope,macos_private_file_probe,
  candidate_attempts:(.candidate.contacts|length),
  candidate_source:.candidate.finished.source.day,
  broadcast_attempts:(.broadcast.contacts|length),
  broadcast_source:.broadcast.finished.source.day,
  malformed_broadcast_attempts:(.broadcast_with_malformed_contacted_reply.contacts|length),
  malformed_broadcast_exit:.broadcast_with_malformed_contacted_reply.exit,
  backup_proof_attempts:(.first_unavailable_with_backup_proof.contacts|length),
  unavailable_source:.unavailable_reply.finished.source.disposition,
  denied_attempts:(.denied_action.contacts|length)
}' "$out/first.json"

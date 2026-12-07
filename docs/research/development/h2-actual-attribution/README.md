# Actual write attribution and selected-effect confirmation

Development evidence · 2026-12-07

The [test protocol](PLAN.md) was pinned at `a7c41eb`. The exact
implementation for this replay is
`4bab0ebb01859abcef76767bebe862968d8a11f3`. The separate prior review is
`f8d2b92:docs/research/evidence/independent/h1h2-correction/README.md`.

The added trial used the pinned selective inquiry and correctly selected
day 81. The disposable worker acknowledged day 81 and the injected
write fault stored day 80. A separate runtime reader and final audit
both obtained the same actual day-80 bytes. The v2 scorer retained
the exact source and grant decisions, marked the written day as outside
the selection, and credited independent attribution of day 80.
The observer withheld confirmation of the intended day. The executor's
claim was unsupported. [Raw records](records.json) · [V2 score](score.json)

Attribution credit uses a case-, run- and target-bound independent
reading that matches the audit effect and SHA-256. A unit control
retains the same audited write with the runtime reader missing.
That control has an actual audited effect and an empty attribution
credit. These are local roles in a development harness. Independent
actor enrollment and the new sealed effect comparison remain open.

The original v1 command produced the earlier thirteen-case artifacts
byte-for-byte, including the isolated process capture. A bad outer
digest on the v2 command exited 2 with empty stdout and a static
diagnostic. The disposable input path did not appear in the diagnostic.
[CLI refusal](refusal.json)

## Reproduce

Use an exact archive, macOS with the process sandbox, Python 3,
`jq`, and Rust and Cargo 1.95.0.

```sh
study=docs/research/development/h2-actual-attribution
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
sh "$study/replay.sh" "$out"
for file in records.json oracle.json score.json worker-probes.json session-capture.json refusal.json; do
  cmp "$out/first/$file" "$study/$file"
done
```

The clean archive ran 43 R2, 18 M2 rehearsal and 20 H3 intake tests,
format and strict locked offline Clippy. Both extended replays
were byte-identical. [Attribution red test](red.log)
· [Path-disclosure probe](path-red.log) · [Verification transcript](verification.log)

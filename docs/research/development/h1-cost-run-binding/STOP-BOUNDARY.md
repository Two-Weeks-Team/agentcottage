# H1 interrupted inquiry admission

Prospective development disposition · 2026-12-08

Exact-head review of `f0b3981fc6753c507908f989d2ffe8e8f5935226`
found that any unrecorded event could justify a missing terminal or
shortened broadcast for its assigned root and arm. The existing
positive probes ended at the gap. Preserve their original result.

In the current signed fixture format, only an unrecorded last
in-episode inquiry contact for the exact arm and root can substantiate
the interrupted run allowance. An unrecorded preparation, or an
unrecorded contact followed by another in-episode attempt, still
charges and withholds paired comparison. It cannot explain a
separate terminal or directory omission. Accept a lower broadcast
denominator only when an authenticated stopping contact ends a
proper prefix of its frozen directory. Keep actual transport stop
receipts as a future admission prerequisite.

Use unit controls for an unexplained missing terminal after a
preparation gap and after a recovered inquiry gap, and a truncated
broadcast following a recovered inquiry gap. Retain the valid prefix,
its charges and unresolved source in the existing signed replay.
Reproduce the previously recorded exact outputs and the refusal
controls with the corrected clean archive.

## Observed development outcome

The unit controls at `9e2ceea` reproduced both invalid admissions
before the correction. At implementation `42e3281`, the tests reject
a missing terminal after either a preparation or recovered inquiry
gap, and reject a truncated broadcast after a recovered inquiry
gap. The clean archive passed 69 R2, 19 M2 rehearsal and 28 H3
feasibility tests. [Red transcript](stop-red.log) ·
[Clean archive verification](stop-verification.log)

The independent public fixture at `4a55720` keeps the 24 charges and
unresolved source when the broadcast ends on the unrecorded reply.
The otherwise shortened fixture with a delivered contact after the
gap exits 2 with empty stdout. Its 25 physical records remain in
the signed input, represented by the retained input digests.
[Independent control replay](stop-peer-replay.json)

The original 144-profile replay and all 15 refusal controls match
their `f0b3981` archive. The original v1, earlier three-arm H1 and prior
H2 outputs also match their retained evidence. Verify the current
delta with [STOP-SHA256SUMS](STOP-SHA256SUMS). The original
[manifest](SHA256SUMS) remains tied to `f0b3981`.

Rerun the independent public control from a clean copy using the
same Rust and Python versions as the [first correction](README.md).

```sh
study=docs/research/development/h1-cost-run-binding
peer=4a55720
out=$(mktemp -d)
shasum -a 256 -c "$study/STOP-SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
git show "$peer:docs/research/evidence/independent/h1-semantic-admission/check_stop.py" > "$out/check_stop.py"
timeout 25 python3 -B "$out/check_stop.py" "$out/target/debug/agentcottage-research" \
  "$out/control" "docs/research/development/h1-authenticated-costs/probe.py" > "$out/stop-peer-replay.json"
cmp "$study/stop-peer-replay.json" "$out/stop-peer-replay.json"
```

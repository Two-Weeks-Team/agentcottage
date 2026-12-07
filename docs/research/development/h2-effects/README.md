# Pinned inquiry and disposable effect evidence

Development integration · 2026-12-07

The [integration protocol](PINNED-PLAN.md) was registered at `25c0082`.
The clean replay tested `93f88bcdc0d65085bfb962e2876a36ecab8d4845`
against the exact earlier H2 evidence `d3a8f4da07918de6b77759547ec9c4115a09b118`.

Five scoped inquiry sessions used the compiled pinned startup with the
arm, directory hash and trust hash supplied by the launcher. The separate
broker released individual responses on authorized dispatch. Its ordered
observations matched the terminal policy attempts in all five sessions.
The capture maps each of the thirteen assigned fixture runs back to its
inquiry and pins the exact effect records. The replay validates that the
case, source and grant used by each executor equal the captured inquiry.
[Linked session capture](session-capture.json)

The thirteen-case replay reproduced all four original H2 artifacts
byte-for-byte. A separate local worker wrote the disposable target and
independent reader processes obtained actual read-back bytes. The two
wrong-day outcomes remained source errors and were correctly attributed.
Thirteen execution grant decisions matched and no unauthorized start or
write occurred. The observer recorded one missed confirmation, and the
executor had four unsupported and one missed confirmation. The retained
faults stay assigned. [Score](score.json) · [Original trial plan](PLAN.md)

The capture measures actual local fixture dispatches. An independent
sealed custodian must still operate the launcher, attest trust and source
provenance, provide complete pre-episode charges, and enroll the remaining
comparison arms. The paired native run and real H3 study remain open.

## Reproduce

Run from an exact archive of the integration evidence with Rust and Cargo
1.95.0, Python 3, `jq` and the installed Mac sandbox.

```sh
study=docs/research/development/h2-effects
shasum -a 256 -c "$study/PINNED-SHA256SUMS"
out=$(mktemp -d)
sh "$study/replay.sh" "$out"
for file in records.json oracle.json score.json worker-probes.json session-capture.json; do
  cmp "$out/first/$file" "$study/$file"
done
```

The clean archive passed 42 R2, 18 M2 rehearsal and 20 H3 intake tests,
format and strict locked offline Clippy. The separately [retained failed
replay](pinned-red.log) confirms the integration test rejected the old
runner's missing cross-reference. The [verification log](pinned-verification.log)
records the commands, exit values and output pins.

# Required receipt in delivered stream replies

The independent PR #15 verification reproduced a schema boundary
failure at `77efc86a52028fd6e286ec5bae9b4fcd6f38b3a9`.
An omitted delivered `receipt` field was accepted as though the
broker had explicitly returned a complete empty reply. The new
regression failed with exit 101 at the original implementation.
[Red test](red.log)

The [implementation](../../r2/src/stream.rs) at
`16d361ec704a42fbc33c5d81d797378d4d36790a` requires presence of
that field while continuing to support a legitimate JSON `null`.
On the compiled CLI a delivered reply with the field omitted emits
one dispatch, exits 2, and emits no final decision. The explicit
null control makes four dispatches and finishes with day 80 and
exit 0. [Process transcript](first.json)

The follow-up broker check at
`9441ac3d1a4be9cc2f40616ff59bb00f69303497` keeps three forms of
missing data distinct from an explicit empty reply. A legacy
fixture's bare null receipt carries no proof that a response
completed. A declared unavailable reply reports the same unresolved
route through the wire protocol. An absent broker entry additionally
marks `missing_reply_routes` in the audit, with the attempted contact
retained in its original position. Without backup proof, all three
cases kept their four contacts and finished with `abstain_missing`.
The explicit-empty control still selected day 80. The original
broker had exited with a missing-key error on the unrecorded route.
[Broker red test](broker-red.log) · [Broker replay](broker-first.json)

A clean source archive passed 36 locked offline R2 tests, strict
offline Clippy, and format. The previously recorded Mac sandbox
stream replay remained byte-identical. The new CLI probe produced
the same bytes twice. [Verification transcript](verification.log)

## Reproduce

Run from the repository root with Rust and Cargo 1.95.0, Python 3,
and the installed Mac `sandbox-exec`.

```sh
study=docs/research/development/h1-stream-receipt
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
sh docs/research/development/h1-stream/replay.sh "$out" --macos-sandbox
cmp "$out/first.json" docs/research/development/h1-stream/first.json
timeout 10 python3 "$study/probe.py" "$out/rust-target/debug/agentcottage-research" > "$out/receipt.json"
cmp "$out/receipt.json" "$study/first.json"
PYTHONDONTWRITEBYTECODE=1 timeout 10 python3 "$study/broker-probe.py" \
  "$out/rust-target/debug/agentcottage-research" > "$out/broker.json"
cmp "$out/broker.json" "$study/broker-first.json"
```

This is a local parser hardening follow-up. The original PR #15
head, frozen evidence and earlier sealed scores retain their
original versions and scope.

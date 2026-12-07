# Expiring start requests at the M2 authority

Local qualification · 2026-12-08

The installed Orca 1.4.292 help distinguishes a completed mutation,
pending or unread delivery, and an absent durable receipt. Pending
delivery may resume, and an absent receipt does not establish
non-delivery. The checked CLI exposes observation and idempotent retry.
The native pilot still needs evidence for the exact offline route and
the authenticated sender and receiver. [Native run sequence](../../M2-PREFLIGHT.md#acceptance-sequence)

A signed anchor can require a short-lived executor request for the
original prepared payload. The request has a fresh random identifier,
the preparation payload digest, issue time and a deadline within the
anchor lease. The origin checks the role signature and time, then
checks time again inside the immediate SQLite transaction. A start
records the request's signed payload digest and expires no later than
the original request. The same transaction persists the exact returned
start. The required-request anchor refuses the historical start command
and the non-wire anchored issuance and application APIs. Earlier anchors
retain their existing issuance and recovery behavior. The authority uses
the same typed request-expiry refusal through the final commit check.

In the local fixture, the expired request was correctly signed for the
same preparation. Submitting it returned the distinct expiry error and
left the reservation unused, with no recoverable start. A fresh request
issued the one durable start, recovered identical bytes and produced
one append with a subsequent replay in the local receiver journal.
Wrong-signer and foreign-preparation inputs were also refused. The CLI
test verifies the exact refusal and journal state through the enrolled
origin path. Newly signing against the old grant after revocation still
produces the signed epoch refusal.

The deadline uses the enrolled origin's clock. Observe clock agreement,
retain the exact offline probe's transport disposition and reconcile the
same reservation before issuing. Expiry at the authority establishes the
request's actionability only. It cannot establish whether Orca delivered,
queued, canceled or expired the transport message. The paired route,
actual authority outage, independent target read, effect and successor
receipt remain open.

## Reproduce

```sh
set -eu
stage=docs/research/development/m2-expiring-request
manifest=docs/research/m2-rehearsal/Cargo.toml
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 55 cargo test --locked --offline --manifest-path "$manifest" --target-dir "$out/target"
timeout 40 cargo fmt --check --manifest-path "$manifest"
timeout 55 cargo clippy --locked --offline --all-targets --manifest-path "$manifest" \
  --target-dir "$out/target" -- -D warnings
```

[Verification record](verification.log)

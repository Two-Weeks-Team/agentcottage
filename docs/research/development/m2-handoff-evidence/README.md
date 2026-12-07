# Durable M2 successor receipt history

Local qualification · 2026-12-08

The [prospective plan](PLAN.md) covers the handoff completion and
historical recovery steps in the [signed wire runbook](../../M2-WIRE-RECEIPTS.md).
The origin now commits the owner-signed handoff and successor-signed
acceptance envelopes together with their original payload digests.
The SQLite transaction also stores a digest of the two-envelope record.
The record contains only those two signed envelopes. The approved excerpt
stays with the original scoped transfer.

The verify-only `recover-handoff ORIGIN_DB OBSERVED.json` operation uses
the enrolled origin path and pinned actors. It binds the exact previously
settled observation, the receiver nonce and run fingerprint, the stored
pair hash, both signatures and the acceptance link. It returns the
committed pair with its original signed timestamps. It creates no new
authorization. The owner checks the persisted grant epoch and active
lease under an immediate transaction before signing a new handoff.
A previously signed receipt still has its original lease and requires
the existing recipient-checked route.

| Local signed rehearsal | Observed disposition |
| --- | --- |
| Read before recording a valid successor acknowledgement | Refused. |
| Read from a reopened origin database | The exact recorded signed pair, with no excerpt. |
| Repeat the original acknowledgement | Idempotent. |
| Present a different signed acknowledgement for the same handoff | Refused. The original pair persisted. |
| Replay the original pair on a legacy digest-only record | Restored the same durable representation. |
| Revoke after the independently read effect | New handoff refused. The completed receipt pair remained available as history. |
| Use a different observation, altered stored bytes, or the receiver journal path | Refused. |

The existing test uses separate SQLite handles, an allowlisted change
on a temporary fixture file, a separate read-back, and four disposable
SSH keys. The CLI role-path refusal uses the signed fixture bundle.
These local checks leave actual cross-device delivery, verified actor
enrollment, independent target read-back, the offline route probe and
the native successor receipt open. Losing the transfer before the origin
records the successor's acknowledgement still requires recovering the
original recipient evidence.

## Reproduce

Use Rust and Cargo 1.95.0 and the system OpenSSH at the recorded version.
No project devices or private keys are needed to run the local tests.

```sh
set -eu
stage=docs/research/development/m2-handoff-evidence
manifest=docs/research/m2-rehearsal/Cargo.toml
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo test --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
timeout 55 cargo fmt --manifest-path "$manifest" -- --check
timeout 55 cargo clippy --offline --locked --manifest-path "$manifest" \
  --target-dir "$out/target" --all-targets -- -D warnings
```

[Test-first failure](red.log) · [Exact verification](verification.log)

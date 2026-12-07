# M2 start authority bound to the signed run

The verifier derives the intent from the signed manifest and returns a `VerifiedAnchor` whose fields cannot be constructed by a library caller. The receiver prepares that anchor and persists its run identity. The origin reserves the exact prepared run in one SQLite transaction with the signed manifest digest, public-key pin digest and validity interval. Changing the anchor, signer pin or intent changes the fingerprint used by both ledgers.

## Local verification sequence

1. Call `anchor::verify` with the signed manifest, role signatures and independently pinned signer list. The `m2-verify-anchor` CLI uses the same verification and prints the audit digest.
2. The receiver calls `prepare_anchored`. The origin calls `reserve_anchored` with that typed preparation. The SQLite reservation binds the grant epoch and signed validity interval before any start.
3. The receiver obtains one typed start from the authority with `request_anchored_start`. One conditional SQLite update enforces the exact reserved identity, current epoch, active interval and unconsumed status. Competing callers share that single update. A missing authority returns an offline refusal.
4. The receiver calls `apply_anchored`. It checks the returned start against the same run, verifies the exact target bytes and repeats the expiry check immediately before the atomic replacement. A persisted applied phase permits replay after reopening the receiver database with the retained local start handle. An uncertain invocation stays held for independent observation.
5. `revoke_anchored` advances the authority epoch and denies any fresh start with the previous epoch. The fixture observation API cannot settle an anchored run.

This milestone uses local SQLite and a temporary local README for effect tests. A live acceptance run still requires real actor enrollment, authenticated preparation and start delivery through the existing Orca pairing, authenticated independent read-back, and the approved successor handoff. The opaque local start handle has no cross-host representation in this milestone. Captured local replay and offline refusal are fixture observations. Recovery across separate processes after lease expiry must use authenticated historical receipts without permitting a new invocation.

## Evidence

- Preregistered case and acceptance boundaries are in the [native preflight](M2-PREFLIGHT.md).
- The [verification log](evidence/m2-start/verification.log) covers reservation digest and signer mismatches, old epoch and offline refusal, concurrent starts, receiver replay after restart, and expiry at the authority and receiver boundaries.
- The previous signed-anchor verifier remains pinned in PR #7. The sealed R2 and R2.1 data, verdicts and original records remain on their original commits.

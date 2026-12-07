# M2 signed receipts for the paired run

The `m2-wire` command exchanges short-lived, role-signed JSON receipts between separate processes. Each receipt binds the manifest digest, signer pin, scope fingerprint, receiver nonce and grant epoch. The origin requires the observer's signed baseline before reserving the run. It consumes one start and records that exact start digest in the same SQLite transaction. The receiver checks the start signature, the existing journal nonce, the signed lease and the start's 30-second deadline before replacing the file. The origin accepts settlement from the enrolled observer who reads the actual target and binds that digest to the recorded start.

## Run sequence

Complete the [run anchor](M2-RUN-ANCHOR.md) and verify actor enrollment first. Pin the exact binary and evidence hashes before the pilot. Use the existing Orca `MacMiniHome` pairing and the registered worktree in the [native preflight](M2-PREFLIGHT.md). The receiver and observer inspect that checkout directly within their separately authenticated routes. Keep a single authorized, persistent origin and receiver journal pair at separately controlled, absolute paths outside the checkout. Compare both machines' clocks before the run. Actor keys remain in each actor's custody.

Each command below uses the prefix `m2-wire OPERATION BUNDLE_DIR PINNED_SIGNERS_SHA256`. The bundle holds the approved manifest, allowed signer file and four detached signatures. Arguments in the table follow this prefix. Successful commands emit a single JSON object on stdout. Roles transmit the receipt JSON through enrolled Orca mail while each side retains its exact file and the Orca delivery reference. A successful authentication uses the key pinned to the role in the anchor. A delivery receipt establishes transport, with no target effect claim.

| Role | Operation and arguments | Evidence and guard |
| --- | --- | --- |
| Executor on Mac mini | `prepare RECEIVER_DB EXECUTOR_KEY` | Verifies the registered Git root and HEAD. Saves the receiver nonce and journals preparation against the exact baseline. Sends signed `PREPARED.json` to the enrolled observer and origin. |
| Independent observer on Mac mini | `observe-before PREPARED.json OBSERVER_KEY` | Reads the original README bytes directly. Sends signed `BASELINE.json` tied to the prepared receipt. |
| Owner at origin | `reserve ORIGIN_DB PREPARED.json BASELINE.json` | Verifies the distinct role signatures and commits the reservation and baseline reference together. |
| Owner at origin | `issue ORIGIN_DB PREPARED.json OWNER_KEY` | Checks current epoch, the lease and unused start at consumption. Records the exact signed start and sends `START.json` to the executor and observer within the start window. |
| Executor on Mac mini | `apply RECEIVER_DB START.json` | Rechecks the Git root, HEAD, target and deadline before the atomic append. The executor's `applied` or `replay` result reports the receiver's state. |
| Independent observer on Mac mini | `observe-after START.json OBSERVER_KEY` | Reads the scoped target's final digest and emits the signed `OBSERVED.json` bound to that start. |
| Owner at origin | `settle ORIGIN_DB START.json OBSERVED.json` | Requires the exact issued start and the observer's attributed read-back. Stores the read-back digest and marks the run settled atomically. |
| Owner at origin | `handoff ORIGIN_DB OBSERVED.json APPROVED_EXCERPT OWNER_KEY` | Requires settled read-back. Sends `HANDOFF.json` to the named successor with the exact approved excerpt and its signed receipt. |
| Authorized successor | `accept-handoff HANDOFF.json SUCCESSOR_KEY` | Checks the owner signature and reads the exact excerpt bytes. Returns `ACCEPTED.json` signed by the pinned successor. |
| Owner at origin | `record-handoff ORIGIN_DB HANDOFF.json ACCEPTED.json` | Verifies that the received receipt refers to the sent handoff and the settled observation, records the pair and returns the verified status to the originating conversation. |

## Failure probes

- **Lost acknowledgement and restart.** Retain the signed start and the existing receiver database. After applying, intentionally withhold the executor's result from the origin. Start a separate receiver invocation with the same historical receipt and database. It should return `replay` without appending again. Inspect origin `state ORIGIN_DB PREPARED.json` before settlement and use the independent read-back to resolve the hold.
- **Offline and revoked authority.** Remove only the authorized start route for the isolated probe. The receiver invokes an effect only when it has a verified, fresh start from the origin. Missing, expired and other-journal tickets cannot start an effect. After reconnecting, `revoke ORIGIN_DB PREPARED.json` returns the incremented persisted epoch. Reissue against the old epoch and record the refusal. The local unused-start revocation test isolates revocation from prior single-use consumption.
- **Uncertain outcomes.** If issuance or delivery cannot be confirmed, retain the original journals, candidate receipts and exact transport references. Fresh issuance is single-use. An already applied receiver phase can accept the historical start for replay after expiry. A merely prepared receiver still rejects expiry immediately before the effect. Independent observation and settlement can use the historical signed scopes.

Verify fixture behavior with `cargo test --manifest-path docs/research/m2-rehearsal/Cargo.toml --offline --locked`. The evidence in this milestone uses temporary local journals and a temporary file with ephemeral role keys. It exercises the receipt exchange, one-effect persistence, observed settlement and approved successor excerpt, including tamper, replay, expiry, revocation and wrong-role probes. A live result requires actual enrollment and receipt delivery through the paired Orca route. [Verification log](evidence/m2-wire/verification.log)

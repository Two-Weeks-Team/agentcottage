# Native M2 preflight v1

2026-12-07 · Native setup, read-only target probes and proposed one-effect target

The existing Orca `MacMiniHome` pairing can reach the remote host. The study created an isolated private clone, a worktree named `native-validation-pilot` and a remote preflight terminal. The commands inside the terminal inspected the target read-only. Orca's authenticated route and the terminal reported a `Mac16,10` receiver on macOS 27.2.1. The origin reported `MacBookPro18,2` on macOS 27.2. These are paired machine and checkout observations. The receipt for terminal creation is distinct from typed action authority. [Command evidence](evidence/v2/native-preflight.log)

## Proposed exact operation

| Field | Value |
| --- | --- |
| Case | `agentcottage-native-m2-v1` |
| Route | Existing `MacMiniHome` environment |
| Checkout | `native-validation-pilot` on the isolated `agentcottage-native-pilot` clone |
| Parent Git commit | `1460755873575c1ef73734065f27cad6402078ad` |
| Only file | `README.md` in the canonical registered worktree |
| Before | SHA-256 `5d960fe610b32ecfccd03304b97b6b7c178c3d7abb7db968a1d321d77f82f824`, 3,117 bytes |
| Typed edit | Append the 53 exact UTF-8 bytes represented as `\n<!-- AgentCottage native validation pilot M2-v1 -->\n` |
| Expected after | SHA-256 `5b3d69a3348ef63a6ca8b8c7a7f2de32a26cfeb7d0a71c9cfb762a2e577f47a3`, 3,170 bytes |
| Effect ceiling | One local change on the Mac mini. Neither commit nor push is part of the effect. |
| Runtime | Ten minutes per probe and sixty minutes total, bounded by the authorized window. |

Bind the above values, worktree and authenticated route to the exact enrolled identities, case grant epoch and expiry at the run anchor. The prepared target alone supplies no start receipt. Keep private actor proofs with the evidence custodian and report sanitized identifiers and digests.

Use the [signed run anchor verifier](M2-RUN-ANCHOR.md) to check that each enrolled role signed the same bounded manifest before the typed start.

## Acceptance sequence

1. Record the authorized owner, executor, independent observer and successor. Confirm their distinct authenticated actor identities and read/write distinctions. Verify exact worktree, clean baseline and observer access before minting a start. Put receiver journal and authority records outside the checkout. The executor may apply only the one edit above. The observer reads the pre/post digests directly from the target through its own authorized route. A receipt from the executor's terminal remains executor evidence.
2. Persist intent including case, actor, target, expected before/after SHA-256, operation, expiry and grant epoch. Journal preparation on the receiver. Consume an authenticated single-use start bound to the prepared intent while the origin authority is reachable. Require an exact precondition and atomic write. Collect evidence of the authorized start and remote application. Drop the outgoing success acknowledgment at the isolated receiver after the write for the first probe.
3. Observe that the origin still holds the target while acknowledgment is missing. Restart the isolated receiver process, recover the existing journal, and reissue the same identity and intent. Verify the original outcome comes from recovery, with one mutation total. Obtain the independent observer's direct digest/run/target witness and use it to settle the original receipt. Keep target evidence, executor claim and origin delivery receipts separate.
4. Disable only the test authority route and attempt a new start. Verify refusal at the actual start gate and zero second write. Restore it, revoke the exact pilot authorization with a durable epoch cutoff, and submit a stale new-start request. Verify post-cutoff rejection and unchanged after digest. Actor- or authority-only refusal requires its own receipt. Simulator or mocked refusal remains fixture evidence.
5. Send the exact approved excerpt with source, decision, verified target status and one open action to the distinct authorized successor. Collect the successor's accepted handoff and scoped read proof. Record synchronization of the final verified receipt back to the originating Orca conversation.

## Current gates

The checkout and file baseline are observed. The typed authority/receiver integration, independent target observer, named successor, exact live lease and start anchor remain open. No start token, mutation, acknowledgment-loss run, receiver restart, offline refusal, revocation attempt, or native handoff has been observed. The coordinator independently confirmed that the remote AgentCottage worktrees have no attached native agents and that the available records do not establish the observer's and successor's scoped approvals. Live effects remain withheld pending actor enrollment. [Orca handoff](evidence/v2/native-preflight.log)

The [local rehearsal](m2-rehearsal/README.md) exercises the receipt states with fixture identities, a local SQLite authority and receiver, and one temporary documentation file. Its outputs support the local recovery implementation and are kept separate from actual paired-machine observations.

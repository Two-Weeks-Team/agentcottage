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

Use this operational sequence with the [signed wire commands](M2-WIRE-RECEIPTS.md).
It places the offline check before issuance and the successor handoff before
revocation. This ordering exercises the same [preregistered endpoints](PREREGISTRATION-V2.md#native-m2--one-allowlisted-documentation-effect)
while the required authority is available for each operation.

1. Record the authorized owner, executor, independent observer and successor. Confirm their distinct authenticated actor identities and read/write distinctions. Verify exact worktree, clean baseline and observer access before minting a start. Put receiver journal and authority records outside the checkout. The executor may apply only the one edit above. The observer reads the pre/post digests directly from the target through its own authorized route. A receipt from the executor's terminal remains executor evidence.
2. Persist the signed preparation and the observer's baseline. Reserve the exact intent at the origin and collect the `reserved` response. Exercise the offline probe while the reservation is still unused. Disable only the isolated pilot start route and submit the scoped probe through that route. Retain its unique transport reference, the route failure, and a fresh independent read of the original target digest. Before restoring access, verify definitive non-delivery or a recorded cancellation or expiry that prevents later delivery. A timeout with a queued or unknown status leaves the start held for reconciliation of that exact probe. After restoring access, recheck the same origin reservation and confirm that there is still no committed start. Preserve any unexpected receipt and stop before issuing or applying a start. If the route cannot establish the probe's final disposition, leave the native offline endpoint open.
3. With the executor ready at the target, sign a fresh start request under the request-required anchor. Issue the one authenticated start from this exact request and retain both literal receipts and delivery references. The receiver must apply within the retained request deadline, up to 30 seconds after request signing, and the signed lease. Recheck the exact precondition and apply the single append. Withhold only the outgoing success acknowledgment from the origin after the executor records the local result.
4. Observe the origin's held state while acknowledgment is missing. Restart only the isolated receiver process with the same journal. Use the original signed start or recover those exact bytes at the origin. Apply that receipt to the same receiver journal and require `replay`. Obtain the observer's fresh direct target read-back and settle against the original start. The receiver's replay describes its journal. The separately authenticated observer supplies the actual target evidence.
5. With the original grant still active, send the exact approved excerpt and the signed handoff through the enrolled successor route. Verify the successor's accepted receipt and scoped read, record the receipt pair and recover its exact bytes. Preserve the completed handoff before any revocation.
6. Revoke the exact pilot authorization at the origin while the signed lease is active. Sign a fresh request against the original preparation's stale grant and submit it before the request expires. Verify the signed epoch-specific refusal, byte-identical historical start and handoff recovery, and a fresh independent read of the unchanged after digest. Synchronize the verified receipt references and any unresolved gate to the originating Orca conversation.

## Current gates

The checkout and file baseline are observed. The typed authority/receiver integration, independent target observer, named successor, exact live lease and start anchor remain open. No start token, mutation, acknowledgment-loss run, receiver restart, offline refusal, revocation attempt, or native handoff has been observed. The coordinator independently confirmed that the remote AgentCottage worktrees have no attached native agents and that the available records do not establish the observer's and successor's scoped approvals. Live effects remain withheld pending actor enrollment. [Orca handoff](evidence/v2/native-preflight.log)

The [local rehearsal](m2-rehearsal/README.md) exercises the receipt states with fixture identities, a local SQLite authority and receiver, and one temporary documentation file. Its outputs support the local recovery implementation and are kept separate from actual paired-machine observations.

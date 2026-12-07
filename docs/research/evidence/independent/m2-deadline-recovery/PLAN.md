# M2 applied and unapplied recovery across separate deadlines

Development-only test of the signed wire library at `5a2a4e7c2dd55adeadb7509e448021c6923f308b`. Confirm that the package equals the M2 tree in `aee851c8e3a3714a056a48d5325200a960f596fc` before building. Use new temporary local fixture targets, role keys and journals. The test does not use the paired device, an operating identity or a journal from the live pilot.

Use two independently prepared scratch runs. Give each run a 20-second anchor and an executor-signed request that expires five seconds from its issue timestamp. Issue one start per fixture before the short deadline. Apply only the first run before the deadline, withholding acknowledgment. Keep the other receiver in prepared state with its original target. Wait only for the two committed request deadlines to pass and verify both anchor leases are still active before the middle phase. This separates the receipt's first-effect deadline from the full operating lease.

| Phase | Frozen expected outcome |
| --- | --- |
| Request deadline elapsed, previously unapplied journal | First application refuses, origin remains held, original start recovery is exact, receiver phase remains prepared and baseline bytes are unchanged. |
| Request deadline elapsed, already applied journal reopened | The same start reports replay, target is the exact after bytes and origin is still held. A fresh independent after-read settles. A new handoff can be accepted and recorded while the lease remains active. |
| After the anchor lease | The original start and accepted handoff recover byte-for-byte. A fresh handoff refuses. An out-of-band fixture-only change to the target survives replay unchanged. A fresh independent after-read refuses that changed target, while the original historical settlement remains present. |

The retained outputs distinguish journal state, physical fixture bytes, request deadline, role-lease issuance, historical receipt recovery and independent observation of the current target. Report the single application and the deliberately separate fixture drift. The latter is setup for a negative control and carries no policy effect credit. The test does not measure paired-route latency or lease timing on the two Macs, and it uses the library without the native CLI's fixed checkout and enrolled path gates. Preserve both first and repeated outcomes. The actual M2 pilot stays under its existing freeze and role requirements.

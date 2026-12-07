# M2 post-revocation start evidence

The [signed wire workflow](M2-WIRE-RECEIPTS.md) can issue at most one start. An ordinary denial on a repeated request could come from single-use consumption alone. The newer authority checks the persisted grant epoch for the exact prepared request inside the same immediate transaction that guards issuance. When that epoch has advanced, the authority returns a signed refusal without recording another start. The original start and its deadline remain recoverable.

## Paired pilot probe

Run within the signed lease on the enrolled route, after independent reconciliation of the one permitted effect and permanent recording of the successor's completed handoff. Keep the owner ledger and all evidence paths in their approved private locations. Use the actor, environment and conversation identifiers from the signed [enrollment and anchor](M2-RUN-ANCHOR.md).

| Probe | Evidence to retain |
| --- | --- |
| Revoke at origin | Run `m2-wire revoke BUNDLE PIN ORIGIN_DB PREPARED.json`. Preserve exit 0, the recorded incremented epoch and the private receipt. |
| Submit against the stale grant | For the request-required route, sign a fresh `REQUEST.json` over the identical `PREPARED.json` and use `m2-wire issue-request BUNDLE PIN ORIGIN_DB PREPARED.json REQUEST.json OWNER_KEY` before the request deadline. The historical fixture command is `issue ORIGIN_DB PREPARED.json OWNER_KEY`. Retain the role and transport references, exit 2, empty stdout and the exact JSON envelope from stderr in `DENIED.json`. Keep any unexpected output as a failed or ambiguous probe. |
| Verify the refusal | Run `m2-wire verify-revocation-denial BUNDLE PIN PREPARED.json DENIED.json` on the retained records. It verifies the pinned owner signature, links the exact signed preparation payload and checks the requested epoch, higher current epoch and refusal timestamp. Compare the verified current epoch to the actual revoke receipt. |
| Confirm target continuity | The independently enrolled observer reads the same Mac mini target directly and records the unchanged after digest, scope and time. Preserve the start and effect receipts and keep the target held if any observation is ambiguous. |

The refusal covers a fresh start request at an older grant epoch. The receiver's handling of a previously issued start still follows its original lease and persistent journal. An offline route, malformed request, expired run or same-epoch consumed start has no signed revocation receipt. Record the offline route and no-effect evidence separately. The authority's refusal statement depends on the independently enrolled owner and controlled origin journal. Authentication and delivery on the paired route require their own observed records.

The local tests use ephemeral role keys and temporary journals. They distinguish a consumed request from a revoked request, check an unused revoked reservation, reject tampering and a different preparation, and verify that retry keeps the original committed start. The paired effect, transport, independent read-back and refusal remain unobserved. [Verification log](evidence/m2-revocation/verification.log)

## Origin CLI contract

An integration test signs a disposable preparation and modeled baseline with
temporary role keys. It launches the actual CLI separately for reservation,
issuance, revocation, refusal verification and recovery. The stale issue exits
2, leaves stdout empty and writes one signed JSON envelope to stderr. The
verifier matches the original preparation digest and both epochs. Recovery
returns the original start bytes after revocation. Only the local temporary
origin journal is used. The receiver and enrolled Mac mini target are outside
this test. [Verification record](evidence/m2-cli-revocation/verification.log)

```sh
cargo test --manifest-path docs/research/m2-rehearsal/Cargo.toml --offline --locked \
  --test anchor origin_cli_persists_one_start_and_emits_a_verifiable_refusal_on_stderr
```

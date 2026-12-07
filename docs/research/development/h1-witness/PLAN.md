# H1 witness-side snapshot preflight

Prepare the coverage statement outside the inquiry process. Maintain the
frozen signature and request-ledger studies. This is a local development
procedure under the prospective H1 protocol, with no actor enrollment,
acquisition requests or keys provisioned.

## Inputs and scope

1. The witness receives an independently hash-pinned case directory for
   the same case, root, target, grant and tick. It contains the local
   receipt and route eligibility, with remote route receipts absent.
2. The approved trust-file digest commits the expected case snapshot
   bytes, distinct witness identity records, current lease and epoch,
   and an authority evidence reference.
3. A private snapshot file contains the readback inventory, including its
   case, root, target, tick, grant and authority reference, with exactly
   one evidenced readback for every eligible schedule route. Each row
   binds its snapshot tick. A row is explicitly a receipt, an empty
   response or an unavailable response. An absent row is not an empty
   response. The independent steward retains the source records whose
   references appear in this file.

The witness verifies the snapshot hash from the trusted commitment before
parsing the capture and compares its scope with the authorized directory.
Reject an inconsistent, unavailable, incomplete, duplicate or outside-scope
readback. Use the same current grant, local validity and reachable advisory
rules as the candidate. A current higher revision, even on the same day,
or an equal-revision competing day invalidates local closure. Noncurrent
or nonschedule evidence cannot override the current local Schedule receipt.
Match the candidate resolver and ordered eligible route set.

When successful, emit the exact unsigned statement and its digest with
a scoped verification record. The raw readbacks, sealed labels and source
references per route stay with the authorized witness. This command does
not manage private keys or sign. Production actor independence, the
authority behind the trusted inputs and whether a readback proves actual
complete capture are externally verified. The command must not be
accessed by the candidate during the sealed run. The verifier cannot infer
zero acquisition cost from an existing file. All addressed capture,
refresh and relay costs are separately measured under the request ledger.

## First-run expectations

- A complete four-route synthetic snapshot with one explicitly empty
  row prepares the same bytes the candidate verifies. Sign with two
  test roles independently and replay both fixtures. Source day 80
  and authorized first-route closure follow only if the signed proof is
  actually delivered on the relevant route.
- Changed raw bytes under the original trust pin are rejected before
  acceptance. Rows for an unknown route, an omitted route, a duplicate
  route, unavailable evidence, a missing source reference, row tick
  drift and an authority-reference mismatch all fail even when their
  containing snapshot has been pinned by the test steward.
- A current late higher revision or tied conflicting day produces no
  signable payload. A genuine stale late receipt leaves the current
  local source conclusive.
- An active advisory override, an expired lease, an invalid action grant,
  or a witness directory containing actual remote responses prevents
  preparation. Case setup failures do not modify the legacy runner.

Retain the first red run, exact candidate tests and raw synthetic fixture
outputs. Use bounded offline commands, record all established controls and
separate an authorized live result from all preparations.

# Signed H1 coverage development protocol

Follow on from the independently reviewed synthetic H1 candidate. Preserve
its original reports and the request accounting evidence. This milestone
replaces fixture-asserted authentication at a separate candidate entry point.
It does not enroll actual witnesses or open an existing holdout.

## Cryptographic and policy contract

- One independently pinned trust file names the profile, evidence class,
  three distinct role IDs and enrollment references, their canonical
  nonweak prime-order Ed25519 keys, and scoped snapshot commitments. A
  commitment names the case, digest, grant epoch, valid tick interval and
  an authority reference. A per-case immutable snapshot is represented by
  the trusted digest. The input fixture and trust-file SHA-256 are separate
  inputs.
- The verification message is the exact UTF-8 encoding of a compact JSON
  record serialized in the documented field order starting with the
  coverage-specific domain. It binds the trust-file pinned digest, profile,
  case, root, target, snapshot digest, evaluation tick, authority epoch,
  lease interval, local revision and day, and the complete ordered
  schedule-route set. An attachment carries only a witness role and the
  signature on that message. It has no field that can assert trust or select
  a different snapshot.
- Count a witness only after the associated ordinary authorized route is
  contacted and strict verification succeeds. The same role contributes
  once across routes. A newer or top-revision conflicting ordinary receipt
  blocks early closure. Absent, stale or incorrect proof preserves full
  authorized fallback. Reachable relevant advisory evidence keeps the full
  advisory path. Refused, stale or conflicting action grants stop inquiry.
- Two valid signatures prove agreement on the externally pinned
  commitment. They do not prove how the snapshot was established. Source
  safety under one dishonest witness requires each honest witness to have
  independently verified the complete authorized snapshot. Keep a
  two-dishonest-witness counterexample whose source is wrong and whose
  independently observed effect is accurately attributed.

## First test expectations

The same 12 all-assigned development roots and fixed 26 ordinary comparator
dispatches remain. In the 48 delivery crosses (16 masks and one of three
omitted witness identities), the expected source is exact on all 12 roots.
The first two missed first attachments add one ordinary dispatch per miss
when the second route carries the signed pair. Losing three or four first
attachments preserves source exactness and exceeds 18 contacts. These are
route counts. Upstream traffic remains separately reconciled in the request
ledger and is never inferred from signature validity.

Assertions also cover one signed assertion repeated on both relays, role
impersonation, malformed signatures, bytes signed for a different
snapshot, expired snapshot, and other mismatched scope inputs. Duplicate
role keys, duplicate actor enrollments and weak keys invalidate the roster.
Proof served by a denied route must not be verified or used. Preserve all
failures before any prospective freeze and keep actual witness independence
and snapshot agreement open for native verification.

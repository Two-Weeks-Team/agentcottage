# Signed admission for linked H1 and H2 capture

Prospective development plan · 2026-12-08

The [linked scorer](../linked-capture-admission/README.md) reconciles
submitted captures before scoring. Independent attribution also
requires evidence of who made each linked record. The registered
Stage 1 methods at `d54d8a9736b106cf8db53d9ca88387e7996ff225` call for
an audit attempt tied to the assigned arm, run, target, window, and
actual receipt, with separate authentication of execution evidence.
Add a new signed development entry point around the same scorer.
The [per-reply broker signatures](../signed-broker-reply/README.md)
remain a separate transport boundary.

The launcher's private inputs pin the exact assignment, observations,
role roster and signature bundle. The roster binds the plan digest, a
pre-outcome canonical oracle commitment, a unique attempt nonce, a fixed
observation interval and keys for three distinct actors. Their signed
statements bind the raw roster and plan pins, exact raw broker cell digest
and role-specific payload digest. Each actor signs only its own record.

- The broker capture actor signs the admitted cell, its retained meter,
  allocation and proof basis. Per-request signature, nonce and charge
  reconciliation remain separate requirements for a fully frozen run.
- For each assignment, the launcher signs the authority, terminal,
  execution process and runtime process records with the assigned arm,
  root, case, run and target. Its authority does not extend to audit.
- For each assignment, the separate audit observer signs the same scoped
  assignment, the actual attempt time and the retained audit disposition
  and receipt bytes. Verify the time under the committed half-open
  window, including unsuccessful attempts that remain unresolved.

Require one launcher and one observer receipt per assignment. These
signers use canonical typed JSON projections with recursively sorted
keys. Captured frame and process receipt strings retain their exact
contents within those projections. The role roster's oracle commitment
is checked at admission. The independent custodian owns the oracle
and supplies its bytes only to scoring, without giving labels to the
launcher, broker or observer. Prevent a new attempt from reusing an
old signature by binding the separately pinned roster nonce. Custody
still needs to enforce unique consumption and observe actual times.

Exercise the retained 24-assignment public two-arm cell. Both grades
must match, including its observed wrong-day write and unresolved
read-back. Reject a rehashed joint meter edit, a launcher receipt
change, an observer receipt change, cross-run and cross-role signatures,
a re-pinned attempt, a changed oracle, late and early signed times,
missing and duplicate receipts, and aliased roles. Reject before either
grade is emitted. Replay the earlier linked scorer unchanged and
preserve failures, inputs, signatures, outputs, logs and digests.

The public actors use fixture keys. An authorized custody window,
authenticated origins of real records, the full four-arm comparison
and live M2 and H3 remain outside this local verification. Stop after
a clean development replay and exact-head review.

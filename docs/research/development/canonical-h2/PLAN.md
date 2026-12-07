# Canonical six-arm H2 development scorer

Prospective development plan · 2026-12-08

Stage 1 methods `d54d8a9736b106cf8db53d9ca88387e7996ff225` define
32 canonical roots, four full policy arms and the unversioned-source
and executor-claim ablations. The [signed linked intake](../signed-linked-capture/README.md)
still admits the older two-arm cell. Add a separately versioned
six-arm H2 command that verifies its signed capture and checks the
entire canonical assignment before scoring. Keep earlier output bytes.

Require four unique roots per historical stratum. Keep an explicit
one-to-one case mapping, one run and target per assignment, all six
arms per root, and no extras. Bind the twelve budget roots to the
canonical mask-zero, erased-witness-one, complete-registry cell. Bind
the other twenty to the diagnostic slice. Each root has one oracle
source and final grant across arms, with a per-run observation
expectation. The frozen oracle agrees with the grant strata. Require
identical ordered schedule contacts, outcomes and reply digests for
schedule broadcast and both ablations. The dedicated executor-claim
arm must preserve both broadcast source and captured grant and start.

Use the established distinct broker, launcher and audit observer roles
and exact signatures. The broker signs the complete ordered contact
capture and the launcher and observer sign their own scoped evidence.
Use a new signature domain for this cohort. Reuse the established
pinned roster, oracle commitment, half-open observation window and
run completeness rules. The per-request H1 physical meter join and
custody authenticity remain separate experimental requirements.

Use the prior effect disposition and grant evaluator. Report source
and execution grant exactness, read-back status, observed write
attribution, intended-confirmation errors, unauthorized starts and
effects, and starts and writes on source holds as distinct measures.
A missing audit withholds effect comparisons and preserves the
already-observed decision and start. Match a qualifying runtime
effect report to the independently audited bytes when the oracle
expects that report. A scoped runtime write claim against verified
absence is an attribution error. An accurate read-back of a wrong-day
write is attributable without confirming the selected effect. The
executor ablation's raw, explicit claim is compared to the reference
for the intended effect, including wrong positives. A disagreement
with both diagnostic reasons contributes one exact error. Require
strictly fewer source errors for broadcast versus unversioned, strictly
fewer intended-confirmation errors for broadcast versus executor claim,
exact attribution in all four full-policy arms, and exact execution
grants and zero unauthorized starts/effects in all six. An unresolved
required audit leaves its effect gate inconclusive. Positive evidence
of a failed gate stays failed even if another gate is incomplete.

Use generated public observations with explicitly synthetic keys and
an interface-shaped comparator. Validate an exact 32-by-six control,
false confirmation with both reasons and one aggregate count,
a correctly attributed wrong effect, unresolved read-back, a proven
unauthorized start, and signed but out-of-scope counts, conditions,
route substitutions, altered oracle and effect attribution failure.
Verify retained older signed and unsigned results byte for byte.
Stop after a clean exact-head replay and independent review. No fresh
labels, live measurement or independent comparator claim enters this
public development check.

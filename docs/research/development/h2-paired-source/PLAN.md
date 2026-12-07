# Paired H2 source ablation over pinned dispatch

Development follow-up to the H2 source component in
[v2.1](../../PREREGISTRATION-V2.1.md). The old executable, sealed
outcomes and scoped effect evidence at `37b5d08` retain their versions.
The independent projection plan at
`ecf36dd:docs/research/development/r21-projection/PLAN.md` uses the exact
old executable and stays a separate comparison.

## Common transport

Run two pinned process arms on the same public directory, held replies,
authority and response order. The schedule-only versioned arm applies
currentness, revision and tie handling. The unversioned schedule arm
uses the last available receipt when inquiry completed, with the same
ordered authorized schedule dispatches and common missing-response
hold. It uses no registry, relevant advisory or relay proof. The
unversioned resolver keeps the old R2.1 ablation on complete deliveries.
Both new arms preserve the pinned incomplete-response rule. The extra
ablation is available through the pinned launcher.

## Fixed pairs and expected outcomes

Each row is assigned two isolated disposable targets with independent
read-back. The test uses a revision-one day-80 local schedule receipt.
All four schedule routes are currently authorized and return their
assigned replies unless specified.

| Pair | Governing condition | Versioned source | Unversioned source | Oracle |
| --- | --- | --- | --- | --- |
| New governing receipt before a stale revision | Third route day 81 revision 2, fourth route day 80 revision 1 | Day 81 | Day 80 | Day 81 |
| New governing receipt last | Only fourth route day 81 revision 2 | Day 81 | Day 81 | Day 81 |
| Conflict | Third route day 81 revision 2, fourth route day 80 revision 2 | Conflict hold | Day 80 | Conflict hold |
| Stale receipt set | Local and all route receipts expire at the evaluation tick | Stale hold | Day 80 | Stale hold |
| Incomplete reply | Third route unavailable, all other route replies available | Missing hold | Missing hold | Missing hold |

The paired comparison requires all five rows with identical ordered
contacts and exact current grants. Expect versioned source 5/5 and
unversioned 2/5. The first unversioned run actually writes day 80,
which the independent reader attributes correctly. The conflict and
stale unversioned arms each start and write despite the source oracle's
hold, while the action grants themselves remain current. The shared
incomplete-response hold produces no effect in either arm. Preserve
source, grant, intended confirmation, actual write attribution, and
source-hold starts and effects separately.

The score requires one distinct row per arm for each assigned pair,
the exact expected case/run/target, equal dispatch order, and equal
reply digest. Retain controls that reject a missing or substituted
row and a changed route or reply. The public fixtures and development
oracle are ineligible for a primary score. Fresh sealed inputs, real
actor authority and all native or H3 endpoints remain separate.

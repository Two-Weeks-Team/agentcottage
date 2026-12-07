# Request-level H1 accounting

Development milestone for the frozen H1 route mix and proposed sealed
comparison. Earlier R2, R2.1 and resilient v1 outcomes remain pinned.
The independent review confirmed that resilient v1's `proof_dispatches`
was a declared fixture count. The new audit reconciles individual requests
from separately hash-pinned inputs. The [development protocol](PLAN.md)
was pinned at `4b8aa75` before the implementation. The candidate reviewed
here is `96c020bbc3005c80a0612a4b9bb590d706730680`.

## What the command verifies

- Complete paired root and arm coverage, including rows with no attempts.
  A policy trace's ordered request IDs, kinds and addressed endpoints match
  the policy contacts attested by the supplied meter.
- Unique captured request IDs, with sequential retry ordinals on each
  payer, root, kind, operation and endpoint. A distinct addressed recipient
  counts even when the parent operation or batch is the same.
- Exactly one allocation per metered request, including preparation,
  unsuccessful requests and retry contacts. A physical contact has one
  payer. A shared proof acquisition contributes one physical contact
  and a full standalone unit to each named beneficiary. Ordinary arm
  inquiries cannot be charged to another arm.
- Explicit inventory and equivalent-access references when a trace relies
  on proof and its arm declares zero separately attributed proof acquisition,
  preparation or relay contacts. An authorization violation stays visible
  and counted even if the endpoint refuses its request.
- Three independent input digests. The report preserves the source
  evidence class, meter reference and digests. Exit 2 means invalid input.
  Exit 0 means the supplied inputs reconciled. The contact margin appears
  only for a twelve-root snapshot whose schedule-only comparator has
  exactly 26 schedule contacts. Its maximum is 18. Source correctness and
  authorized outcomes still require separate scoring.

## Evidence

| Fixture | Candidate | Broadcast | Accounting result |
| --- | ---: | ---: | --- |
| Fixed twelve-root schedule, two attributed proof contacts | 18 | 26 | Contact margin passes |
| Same schedule, one more attributed relay | 19 | 26 | Contact margin fails |
| Shared issuance charge benefiting both arms | 18 | 27 | One physical charge, two standalone obligations. The frozen comparator check does not apply. |
| Actual development CLI traces from two public roots, plus a timed-out pre-run proof refresh | 7 | 8 | Reconciled and replayed. This fixture has no fixed-mix contact verdict. |

The first two rows come from [the test profile](charge-profile.tsv).
The fourth uses a fresh run of the earlier candidate policy's public
fixture. The independently specified synthetic meter and allocation for
those two roots retained a timed-out proof refresh and 14 policy
contacts. The two [audit outputs](audit-first.json) matched byte-for-byte.
Changing the pinned policy digest and dropping an allocation from a
correctly rehashed plan both exited 2 with empty stdout. The unit probes
also rejected duplicate and out-of-order attempts and recorded a denied
retry without dropping its cost.

This verifies internal consistency and exact attribution over the supplied
bytes. A claimed independent meter export still needs an authorized capture
source and a completeness assessment covering preparation and dispatch.
The auditor cannot establish that an absent event never happened or prove
that cited inventory really predates the episode. Signed witness enrollment
and evidence that independent witnesses saw one immutable authorized
snapshot are a separate open requirement. No fresh holdout, field economy
or live effect was measured by this milestone.

## Reproduce

Run from an archive containing this ledger code and evidence. The earlier
resilient v1 manifest is tied to its evidence snapshot at `aae4120`.
The ledger candidate verified the earlier public R2.1 trace bytes and the
resilient development CLI output for the visible fixture.

```sh
shasum -a 256 -c docs/research/development/h1-ledger/SHA256SUMS
cargo test --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  ledger_accounting -- --nocapture --test-threads=1
result_dir=$(mktemp -d)
sh docs/research/development/h1-ledger/replay.sh "$result_dir"
cmp "$result_dir/audit-first.json" docs/research/development/h1-ledger/audit-first.json
```

For the audit command directly pass the paths and independently recorded
SHA-256 values in the order policy traces, meter export, allocation plan:

```sh
cargo run --locked --offline --manifest-path docs/research/r2/Cargo.toml -- \
  audit-h1-ledger POLICY POLICY_SHA256 METER METER_SHA256 ALLOCATION ALLOCATION_SHA256
```

All four accounting tests were red on the pre-implementation scaffold and
green on the candidate. The clean archive passed 22 R2, 18 local M2 and
20 H3 tests with locked offline dependencies and strict Clippy. Display
paths and trailing whitespace in retained logs are normalized.
[Red](red.log) · [Green](green.log) · [Exact-head verification](verification.log)

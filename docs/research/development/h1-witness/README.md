# Witness-side preparation for H1 coverage

Development evidence for the prospective H1 signed coverage protocol.
The first [requirements and test oracles](PLAN.md) were pinned at `05ee522`.
The exact candidate is `8cbb054e65f5905cbe4613ccedd8a0987892ee89`.
The prior sealed studies, signed candidate run and request meter retain
their original evidence pins.

## Verify the capture before preparing a statement

```text
Pinned authorized directory + trusted snapshot commitment + private readbacks
  preparation checks scope, coverage and current governing receipts
  emits only an unsigned coverage statement and digest receipt
  two test roles sign the verified bytes
  candidate verifies attachments on contacted routes
  request auditor reconciles the ordered contacts with the separate meter
```

`prepare-h1-coverage` requires a hash-pinned directory with remote
receipts absent, a separately pinned trust manifest, and the exact
private capture bytes already committed by the trust manifest.
The capture includes one row per eligible schedule route and a provenance
reference and snapshot tick for every readback. An explicit evidenced empty
response is valid. A missing, duplicated, unauthorized or unavailable route
or a readback from another tick invalidates closure.

The witness uses the candidate closure rules to confirm the grant,
receipt validity and relevant advisory status. A current receipt at a
higher revision blocks the statement, including a higher revision that
keeps the same day. An equal-revision disagreement also blocks it.
A stale receipt cannot displace the local current receipt. The candidate
and witness use the same eligibility order, contradiction checks and
signed statement bytes.

The preparation output records the private capture digest and the
independently pinned directory and trust digests. It omits the individual
readbacks and their references. The unsigned statement can be delivered to
a scoped signer. The preparation command takes no private key.

## Witnesses and controls

| Development control | Result |
| --- | --- |
| Complete four-route capture with a documented empty second route | Prepared a statement. Two synthetic test roles signed the same bytes. The candidate accepted the second-route pair and selected the correct day, 80. |
| Correctly committed capture containing a late higher governing revision | Refused to produce a statement. With no proof, the candidate queried all four schedule routes and selected day 81. |
| One byte appended to the complete capture | Refused the changed bytes under the original trust pin. |
| Missing, duplicate, unavailable or unknown readback, missing reference, wrong tick or different declared authority | Refused to prepare. |
| Missing grant, expired lease, reachable relevant advisory, or remote response embedded in the directory | Refused to prepare. |

The two public development cases produced the same ordered policy requests
and digest-checked audit output as the earlier [ledger rehearsal](../h1-ledger/README.md).
The replay used seven candidate and eight broadcast contacts, including the
existing timed-out pre-run refresh. It is an integration control, with no
twelve-root budget verdict. The 48 prior signed route and witness crosses
still replayed in the pinned Rust suite.

## Reproduce

Run with Rust and Cargo 1.95.0 and Python cryptography 48.0.0 for the
independent synthetic input and signing script. The tracked evidence logs
normalize displayed temporary paths and whitespace.

```sh
shasum -a 256 -c docs/research/development/h1-witness/SHA256SUMS
result_dir=$(mktemp -d)
sh docs/research/development/h1-witness/replay.sh "$result_dir"
cmp "$result_dir/prepared-first.json" docs/research/development/h1-witness/prepared-first.json
cmp "$result_dir/candidate-first.json" docs/research/development/h1-witness/candidate-first.json
cmp "$result_dir/audit.json" docs/research/development/h1-witness/audit.json
```

The first four tests failed on the scaffold. The clean candidate archive
passed 30 R2, 18 local M2 and 20 H3 tests, format and strict offline Clippy.
Replay reproduced the prepared bytes, signatures, candidate traces, request
accounting and earlier public R2.1 trace bytes. Wrong digest and late
governing receipt both exited 2 with empty stdout.
[Red](red.log) · [Green](green.log) · [Exact-head verification](verification.log)

## Required independent inputs

The issuer reads and checks the externally pinned snapshot; the scheduler
receives only modeled route replies and eligible attachments in the
rehearsal. Real custody still needs authorization for the exact source
records, independent evidence for the inventory and snapshot, scoped
operator enrollment and key control, and an independently attributable
complete request capture. Several labels in the public fixtures are
explicitly synthetic. The H1/H2 fresh holdout, M2 paired run and H3
real-episode feasibility and confirmation remain open.

## Review follow-up

The independent review of PR #14 at `c09fb22` reproduced the witness
preparation and raised three scope findings. The Rust delta at `2e33cac`
removes parser-supplied input values and paths from rejected private witness
directory, trust manifest and snapshot diagnostics. Its clean archive
passed 69 locked offline Rust tests, format and strict Clippy. All three
malformed, correctly pinned input probes exited 2 with empty stdout and
no synthetic private-value marker in stderr. The successful statement,
candidate trace and audit remained byte-identical to the initial review head.
[Red and signer pre-fix probe](privacy-red.log) · [Exact Rust verification](privacy-verification.log)

The fixture signer delta at `ef2413e` verifies the expected directory
digest in the preparation receipt before signing. Replacing only that digest
now exits 1 without producing an attachment artifact. The unchanged fixture
still reproduces the earlier signed bytes and ledger.

The modeled combined fixture is parsed before the inquiry loop. The fresh
sealed run still requires a transport boundary that releases reply data to
the policy only in response to authorized dispatch. The current replay
remains development evidence.

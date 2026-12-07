# Stage 1 admission scope and operating gate cross-check

Project-internal review. The executable archive is `8e4c0fd1b6af6c95966964d499b488591b92c2a2`. The disclosed freshness evidence is `154c9b1d98f24d7e6b5d0b39adb0dbbb2b660b03`, with manifest SHA-256 `cacf2adad25b4e1f7f2781a6b7c8ae573a09745d0f455bd9b33e9cbea9e37701`. The approved methods anchor remains `d54d8a9736b106cf8db53d9ca88387e7996ff225`. This audit uses only prior development fixtures. [Frozen review plan](PLAN.md)

## Verified executable behavior

A clean locked offline build passed 79 Rust tests. All 28 freshness manifest entries verified. Reproducing the sibling's freshness archive matched byte for byte. The stale claim whose literal digest was signed in the inventory was withheld as `registry_claim_not_current`, with 97 retained contacts. The separate missing authenticated startup fixture was withheld as `registry_freshness_unverified`, with 94 retained contacts. [Freshness results](freshness.json) · [Exact commands and exits](verification.log)

The two actual development commands accepted ten byte-identical common inputs for the custody-pinned stale case. They agree on all 97 contacts, the four arm counts (18 candidate, 27 frozen R2.1, 26 schedule broadcast and 26 synthetic comparator), the source audit and submitted ledger. Both invocations exited 1 with structured reports. The condition command returned an inconclusive H1 cell and zero paired comparisons. The joint command returned a passing inquiry cell with three comparisons and carries 48 assigned effect cases in its separate audit. The joint command does not receive the registry inventory and omits the condition report. The earlier project-internal effect review recorded one unresolved effect audit. [Same-input receipts](first.json) · [First stdout and stderr](first.tar.gz) · [Effect review](../h1-h2-shared-frozen-run/README.md)

This demonstrates an executable-freeze gap under the existing requirement for one audited confirmatory path. For H1, the common path needs to enforce condition admission before a comparison from that snapshot can count. For H2, preserve the separate effect and grant judgments and the unresolved audit. Keep the two original receipts and fail the combined admission for this fixture without turning the H1 condition mismatch into an H2 effect judgment. Add this exact shared-input stale case to the eventual executable qualification along with an admitted control and a rehashed cross-snapshot join. The archived development commands retain their respective scopes and results.

## Operating records

The existing coordinator completed a read-only delta check on request `3fabac79-cdb1-4909-98bb-20b014e0bd72`. Its authorized records show no verified change after the prior `2026-12-07T18:27:50Z` receipt for the independent comparator, separate custodian, external reviewer, M2 actor/observer/successor and signed journals, or human H3 consent, blinded evaluator and independent timing/cost. The interim methods registration is still the only verified approval in that record. The executable-freeze gap and the live authorizations are separate open requirements. [Coordinator response](coordinator-delta.json)

The combined replay and retained archive matched on a repeated run. The first summary SHA-256 is `b66176dcc5c5b6c35d338cd3dc6332f123729d46cbb78b04a50c3b12c52d3b60`. [SHA-256 manifest](SHA256SUMS)

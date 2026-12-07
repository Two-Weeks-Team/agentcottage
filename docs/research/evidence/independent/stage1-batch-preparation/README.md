# Independent H1 batch preparation review

Implementation `d9d648ffdbbd374cda25d813f3558f4277765da9` against base `f923a247ecb2df637fab5f0dd4f0973725ccd8f4`, with disclosed evidence head `1f005bf560ba05000f2016e3a9ab88afbed29b31`. The evidence manifest SHA-256 is `9cbd66d412670763f191836dc0c2fb710ccbc2215b52873227b74f25c7ae97ae` and first archive SHA-256 is `a8958651299ed83740f37357b4a9a17bda6961f66430f9154d816c12ec026b29`. This is a project-internal review of a single disclosed development profile per preparation condition. [Frozen review plan](PLAN.md)

| Observed fixture preparation | Inquiry contacts | Preparation contacts | Candidate versus broadcast | Profile budget |
| --- | ---: | ---: | --- | --- |
| One addressed batch | 17 | 1 | 18 vs. 26, 30.8% fewer | Passed |
| Batch and separately charged refresh | 17 | 2 | 19 vs. 26, 26.9% fewer | Failed |
| Prior individually addressed preparations | 17 | 5 | 22 vs. 26, 15.4% fewer | Failed |

Each row retains 12/12 exact candidate sources. Both batch conditions have zero paired source losses versus schedule broadcast. The full primary grid remains inconclusive, with 98 primary profiles unprovided in each condition. The single-batch result has zero headroom for additional attributable requests. All four captures were already local and pinned. Actual issuance, distribution, pre-staging, refresh and relay costs remain separately accountable in the intended comparison. [Reproduced figure](h1-batch-contacts.png) · [Figure values](figure-evidence.json) · [Independent visual check](FIGURE-REVIEW.json)

## Request, receipt and witness scope

The independent check verified both signed fixture transport streams for each condition, the exact batch and trust pins, all four case-specific directory and readback blobs, their original single-root statement outputs and the reached Ed25519 signatures. All 48 inquiry process records in both batch conditions match the five-call fixture. At the selected case the first relay returns no attachment and the second carries witnesses 2 and 3. The physical batch request is anchored to one case and charged once to the candidate. The prepared response carries four distinct case memberships and corresponding directory root IDs. The checker preserves the distinction between those IDs, the charged request's assignment alias and the response's four statement digests.

The separately addressed refresh carries a different request and ordinal but the same pinned batch and identical response bytes. Both attempts remain charged. The contents still fit either issuance occurrence. A real comparison needs an independently authenticated record joining the delivered proof to its preparation attempt and capturing attributable downstream work. Removing the refresh from the submitted ledger leaves the unchanged independently signed observer inventory with 95 confirmed attempts, raises a `transport_only` issue and withholds the score.

The published batch controls refused empty, repeated, swapped and truncated-under-original-pin inputs with exit 2 and empty stdout. The independent probes also returned four ordered cases for a validly re-pinned reversed batch and three for a validly re-pinned subset. Reversing the same input under the original digest exited 2 with empty stdout. The exact study membership and order therefore depend on the independently frozen batch pin. [Machine-readable joins and dispositions](first.json) · [Raw independent probe inputs and outputs](probes.tar.gz) · [Procedure and exits](checks.log)

## Local executable and evidence replay

The clean archive passed 80 locked offline Rust tests, format and strict Clippy. The evidence manifest verified all 44 entries. The first whole-tree `diff -qr` exited 1 because the archived tar omits an empty `unmarked-observer` directory in each of the two scenarios. The follow-up confirmed no other directory differences and byte-identical paths and SHA-256 for all 860 regular files. The prior five-call raw output tree replayed byte for byte. The figure and its values file independently rerendered byte for byte. [Original whole-tree result](verification.log) · [Artifact reconciliation and prior replay](replay-reconciliation.log) · [Figure commands and hashes](figure.log)

Separate locked arm64 release builds with source-path remapping produced identical bytes at SHA-256 `24b53aae6a584f2d7e015797cfeefbb89385ee19a95cb779ef78f2ce0d4fe2d0`. Both passed strict local code signature verification, and the release replay matched the debug replay tree byte for byte. The independent verifier and result replayed from a clean archive at `00d02164019ec922b1eddaa037ccb7ea9d2ef785`. Its first assertion assumed equal case IDs and directory root IDs. The correction checks the two actual fields independently and retains that failed probe. [Release checks](release.log) · [Exact verifier replay](exact.log) · [First identifier probe](first-identifier-probe.log) · [Evidence checksums](SHA256SUMS)

This development gate establishes the measured batch profile's conditional contact result. The remaining crossed profiles, authentically authorized proof supply and grants, independent comparator operation, fresh sealed custody, actual M2 and human H3 are open.

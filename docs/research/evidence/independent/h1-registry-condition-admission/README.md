# Independent review of the H1 direct registry condition gate

Project-internal development review of candidate `2628950b4533608cd2b8017756cb73fb274804b1` against `5efcc8c4d900eb45dfd65c0f85351231ac92ede7`. The source evidence head is `cf740dfd4d461629c022fb9d0ce329d81ac54b36`, with manifest SHA-256 `2092c47e8928cd6466e548adf3a72faa5a5df296cc97ebd4e6cbe3c9ed0e089e`. The reviewer used the existing public development captures and their published synthetic keys. No fresh record or actual registry request was used. [Prefrozen probe expectations](REVIEW-PLAN.md)

The new command verifies a custody signature against the pinned plan, cost role roster and broker roster. It binds the oracle pin, registered endpoint and exactly four frozen closure directories, then checks the authenticated outcome and the literal delivered claim digest at each reached closure route. A semantic mismatch withholds that profile's comparison after retaining metered attempts and source and grant accounting. Comparisons in a separately admitted profile remain visible. Empty, timeout and unrecorded responses have distinct dispositions. The two existing effect and inquiry commands keep their archived outputs.

| Reproduced synthetic fixture | Source-only result | Condition-gated result | Confirmed attempts across the fixture |
| --- | --- | --- | ---: |
| Matching registry reply | Passed | Passed | 94 |
| Stale registry reply | Passed | Inconclusive, reply mismatch | 97 |
| Unrecorded registry reply | Inconclusive | Inconclusive, unresolved delivery | 94 |

All three archived fixture commands returned exit 1 with structured results and empty stderr. Each fixture reached one closure registry root. An unrecorded attempt counted as a paid reach with unresolved delivery. The re-signed wrong oracle, wrong directory, incomplete inventory and damaged signature controls returned exit 2 with empty stdout. From the exact candidate archive, 78 Rust tests passed under the locked offline command, format and strict Clippy passed, 20 evidence checksums verified, and the complete original registry and joint inquiry/effect archives replayed byte for byte. The registry summary SHA-256 is `902b93fa02110b7da09d42a44271a33a97092b514dac682df3d5680d91c7232d`. [Commands, toolchain and exits](verification.log)

| Additional independently frozen control | Exit | Result |
| --- | ---: | --- |
| Re-sign a different claim digest for the reached root | 1 | All 94 attempts and the source and submitted ledger sections agree. One registry reply mismatch withholds all comparisons for that fixture. |
| Re-sign the same change for an uncontacted root | 1 | All 94 attempts and all three synthetic comparisons are unchanged. Three roots still have no recorded contact. |
| Re-sign a four-row inventory duplicating one root and omitting another | 2 | Frozen-root check refuses the inventory with empty stdout. |

The last two clean replays of the additional controls matched byte for byte. Run `python3 -B check_commitments.py <exact-candidate-binary> <extracted-first-archive> <new-output>` with cryptography 48.0.0. The input directory is the extracted `first.tar.gz` from evidence head `cf740dfd4d461629c022fb9d0ce329d81ac54b36`. The retained archive contains the modified inventory bytes and exact stdout/stderr. [Machine-readable control results](controls.json) · [First control archive](controls.tar.gz) · [Replay log](controls.log) · [SHA-256 manifest](SHA256SUMS)

The matching result verifies agreement at the reached root under the supplied inventory, including the expected withholding for a mismatching authenticated reply. It remains compatible with different hypothetical proof claims at a root the fixture did not reach. A future freeze needs independent evidence of the offered proof inventory and current source truth for all four roots, coupled with actual per-arm acquisition and delivery records for reached roots. Include the independently operated comparator and independent custody before a fresh comparison. H1 field efficiency, H2 authorized effect confirmation, the paired Mac and real H3 gates remain open.

# Independent replay of frozen R2.1 phase receipts

Review implementation `e323c92fce823060d366195d3eb92d2bf7eb476e` under candidate plan `0ba03d3e2214bb0fe479269549c53c9346e71489` and stop extension `3859cc0d2337aa7ac6bbfa015c3ac47a49c7ed8a`. Use the signed unchanged R2.1 release at SHA-256 `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83` and the already disclosed fixture at transport archive SHA-256 `908acf92addb8c497042824984844eba93a3c4d72abb07cd2c7e7da232acd110`.

Independently run the frozen executable only on the recorded `input_json` bytes of every admitted frozen phase. Use a fresh directory for each invocation. Compare exact raw stdout, stderr and exit against the source observer's recorded row. Independently check the admitted role signature, raw recorded phase order, metered scope and selected terminal. The direct checker should use only the captured JSON, frozen binary and public verification key. It must not reconstruct the broker fixture or run the adapter. Retain times as unmeasured in the fixture result.

| Condition | Frozen selective phases | Frozen broadcast phases | Expected admitted fixture attempts |
| --- | --- | --- | ---: |
| Stale registry | Directory, registry, routes | Directory, routes | 97 |
| Matching registry | Directory, registry | Directory, routes | 94 |
| Unrecorded registry | Directory | Directory, routes | 94 |

Expect twelve raw phase receipts across the six observed process records. On an unrecorded response, verify that the selective run contains only a paid registry attempt, the recorded directory phase and an unresolved source. The stale registry input must preserve the literal tick 9 and the matching input tick 10. The independent checker must keep the underlying report scoped to inquiry. Separate evidence still governs actual identity, current grant, journal, target observation and comparator assignment.

# Stage 1 cold-start and comparator declaration review

Project-internal review of disclosed synthetic evidence. The independent [review plan](PLAN.md) was pinned at `b9721f3d794a6140d42368d096063e272508bdbd`. This review covers startup admission and the literal source binding for comparator declarations. Independent policy ownership and actual operation still require authorized evidence.

| Reviewed artifact | Exact commit or SHA-256 |
| --- | --- |
| Cold-start source | `82292e16c6e5affafaa545bfe71beaaa77b9c4ee` |
| Cold-start evidence | `a707cbff886472d9f3396df93d7d073ceb4917b3` |
| Cold-start manifest | `093acd72949bce11367f1501ab3caea39a4d4cea3e3425b0a357762c9c7ffe4f` |
| Comparator source | `1b4ec9f52c4af4f22e9290743fe6b8bab2d70e2c` |
| Comparator evidence | `53b760f3e5d7f51d81c54115fe381cb285f4baa3` |
| Comparator manifest | `aca0ae14d210bedc661887b7f2907117a52c8953aabdeafaf2f62a97c0392c73` |
| Comparator first archive | `61b0571a32a3482f8085e6c4862212b592a297db32b01d64e0f440f847987bf1` |

## Cold-start qualification

The cold-start route keeps the 48 assigned fixture processes. Twelve modern candidate inputs and two frozen-directory phases are observed and supported. The remaining 34 are opaque. A changed trust pin converts all 12 modern assignments to pin disagreements while preserving 98 confirmed attempts and separate effect results. The earlier partial-preload fixture has 24 preload-interface markers, one observed frozen startup and 23 opaque startups. Removing one interface marker merely increases the opaque count by one. It preserves the 91 observed attempts, the H2 assignment and its unresolved audit, and the correctly attributed day-79 disposable write. A refusal under the previous effect signature domain exits 2 with empty score output.

## Comparator declarations

The newer command admits 12 synthetic comparator declarations. The checker independently verified each physically assigned run, condition, root, exact directory and terminal digest and both role signatures. The three comparator roster roles have distinct keys and actor labels, disjoint from all enrolled fixture cost, transport, source, broker and effect identities. Synthetic executable and adapter references serve as commitments. Each declaration records an isolation claim, and the live operator, binary and launcher observation still need independent verification.

| Arm in the disclosed profile | Observed or synthetically attested startup | Opaque |
| --- | --- | ---: |
| Candidate | 12 modern observed | 0 |
| Schedule broadcast | 1 frozen-directory phase observed | 11 |
| Frozen R2.1 | 1 frozen-directory phase observed | 11 |
| Comparator | 12 synthetic declarations | 0 |

The earlier fixture's five row-level failure controls, the aliased source observer and the two integrity refusals replayed to their original bytes. In the added independent control the source snapshot gains one trailing newline. The parsed observations and exact terminal, reply and process signatures are unchanged. After rebinding the fixture effect snapshot, the 12 original comparator declarations are withheld with `signature_mismatch`. The two roles then re-sign the same 12 declarations. All 24 updated fixture signatures verify, restoring the 12 attested comparator rows. Both added controls exit 1 with structured output, preserve 98 confirmed attempts, 48 H2 assignments and 14 supported observed starts, and admit zero H1 comparisons. The primary grid still has all 99 profiles inconclusive. [Machine-readable outcome](first.json) · [Exact added control receipts](receipts.tar.gz)

The unresolved launch evidence now has a concrete denominator. Eleven schedule-broadcast and eleven frozen R2.1 observed-launch records are still needed for the supplied development profile. An actual comparison also needs separate comparator ownership and operator and launch-observer enrollment, the approved artifacts actually executed, an equivalent input and permission scope, observed isolation from caches and other sources, authenticated transport, complete cost accounting and untouched independent custody. No development declaration supplies a live grant or an empirical primary result.

## Reproduction

The [cold-start log](cold-verification.log) and [comparator log](verification.log) check 58 and 60 respective manifest entries, 80 locked offline tests at each head, format, strict Clippy and byte-identical first archive replays. The newer executable also produced a byte-identical cold-start replay. Two separate path-remapped comparator release builds on the same arm64 Mac matched. Strict local signature verification and release replay passed. The [checksum and invocation log](checks.log) records the same added control artifacts under the debug and release builds. [Release comparison](release.log)

After replaying the comparator and cold-start archives with a locked binary, run the independent checker from a clean comparator source archive. The checker uses Python 3.12.4 and cryptography 48.0.0.

```sh
timeout 40 python3 -B "$independent_checkout/docs/research/evidence/independent/stage1-comparator-startup/check_snapshot.py" \
  "$locked_review_binary" "$comparator_replay" "$cold_start_replay" "$review_output"
```

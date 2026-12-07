# Stage 1 shared-input development qualification

This independent Python qualification feeds both existing Rust development commands one disposable snapshot. A caller-supplied manifest pin binds the executable and the ten common inquiry inputs plus registry inventory and effect attachments. The launcher verifies all bytes before either child starts. It preserves raw stdout and stderr and keeps the H1 cell from the condition report and the H2 audit from the independently bound effect report. It checks agreement between the two shared source and cost receipts before accepting the joined effect projection. [Frozen plan](PLAN.md) · [Literal oracle](oracle.json) · [Earlier exact-head discrepancy](../../evidence/independent/stage1-composed-admission/README.md)

| Development control | H1 | Confirmed contacts | H2 |
| --- | --- | ---: | --- |
| Aligned stale claim | Inconclusive, zero pairs | 97 | 48 assigned, one unresolved audit |
| Aligned matching claim | Passed, three paired comparisons | 94 | 48 assigned, one deliberately unresolved audit |
| Fully rehashed effects from a different snapshot | Matching H1 receipt retained, three fixture comparisons | 94 | Joint child exit 2, no effect grade |
| Counterfactual unauthorized start with stale claim | Inconclusive, zero pairs | 97 | One modeled unauthorized start, one unresolved audit |
| Invalid input digest | No child started | — | Wrapper exit 2, no report |

The qualifier labels its output development-only. The caller's manifest trust, the independent operating roles, live effect safety and the final four-arm study remain separate gates. The matching control used the original disposable fixture builder with the disclosed H1 input and 48 temporary targets. The rows above are local qualification results and carry no field, device, human or fresh custody evidence. A wrapper exit of 0 means a structured qualification record was written. Where a child failed, its exit and stderr and any independently admissible component remain visible. [First raw inputs, outputs and exact receipts](evidence/first.tar.gz) · [Machine-readable summary](evidence/first.json)

## Exact replay

The oracle and first seven failing tests were recorded at `2c68cdd823e2c212e581e141b36e9b67856cbff0`. Those tests passed at `e251865cc7c215494508d9d2cd5fe99b675cb518`. Two additional incomplete-receipt controls failed before the fix. All nine passed from clean qualifier head `e718cffd4fcdf193ea780a69aacf9def373e36d0`. The Rust command head is `8e4c0fd1b6af6c95966964d499b488591b92c2a2`, with disclosed fixture archive head `154c9b1d98f24d7e6b5d0b39adb0dbbb2b660b03`. [Red](evidence/red.log) · [Green](evidence/green.log) · [Incomplete receipt red](evidence/shape-red.log) · [Refactor](evidence/refactor.log)

On the exact same binary, the first and clean-archive outputs matched byte for byte. A separately located clean Rust build passed 79 locked offline tests, reproduced all five dispositions, and matched all 16 raw child stdout and stderr files. The two debug executable SHA-256 values differ across the separate build locations, so each wrapper manifest records its actual binary pin. [Clean archive commands](evidence/exact.log) · [Separately located locked rebuild](evidence/rebuild.log)

Extract each exact head with `git archive <head> | tar -xf - -C <scratch>`. Use the disclosed fixture archive for the first argument of `replay.py`. Run from the qualifier checkout.

```sh
d=docs/research/development/stage1-admission-qualification
python3 -B "$d/test_qualify.py"
timeout 150 python3 -B "$d/replay.py" <fixture-archive> <rust-binary> <new-output>
```

First summary SHA-256 `abb4c511a5f14cc7085c178cace65aa18462fe035c9546a1dcb9df679046aabd`. [SHA-256 manifest](SHA256SUMS)

## Composed Rust command cross-check

The sibling's later Rust head `c5b7638544402635987d62ac5066be60c6259103` adds a distinct composed command with a custody-pinned inventory and a domain-separated joint signature. From a clean exact archive, 79 locked offline tests passed and both full development replays matched byte for byte. The stale, matching and counterfactual H1 reports match the Python qualifier on condition, source, coverage, ledger and scored cells. The stale and counterfactual H2 reports also match the independent qualifier's bytes after decoding. The native matching fixture prospectively completes all 48 effect audits. The Python matching control deliberately leaves one unresolved.

The native matching command still exits 1 because one passing fixture cell leaves the full crossed grid inconclusive. The initial inspection wrongly expected exit 0 for that fixture and the failed assertion is retained. The corrected check validates the whole-grid disposition and the separately passing cell. A wrong inventory pin, crossed source snapshot, legacy plan and legacy signature domain each exit 2 with empty combined stdout. These checks qualify the disclosed development implementation without establishing actual role independence, equivalent live access, comprehensive capture, fresh sealed outcomes or empirical confirmation. [Native first replay](evidence/native-first.tar.gz) · [Native summary](evidence/native-summary.json) · [Cross-check results](evidence/native-reference.json) · [Native commands and exits](evidence/native.log) · [First exit expectation](evidence/native-exit-first.log)

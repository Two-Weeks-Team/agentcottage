# Stage 1 comparator interface qualification and handoff

Project-internal development review of the exact [frozen baseline replay](../stage1-frozen-baseline-startup/README.md). The [plan](PLAN.md) was pinned at `fa7ba8dc2cd646b1e4fec51ba2af20e1cd9c3cec` and the checker at `d90d5db` before replay. The archive, author fixture generator and actual source-admission module are hash-pinned. The verifier keeps the existing scores and uses no enrolled comparator or real run. [Machine-readable inventory](first.json)

| Arm | Observed proof-free starts | Reported declarations or gaps | Normalized broker values | Literal child inputs captured |
| --- | ---: | --- | ---: | ---: |
| Candidate | 12 modern | — | 17 | 17 reached modern frames |
| Schedule broadcast | 12 frozen initial phases | — | 26 | 24 frozen phase inputs |
| Frozen R2.1 | 9 frozen initial phases | 3 opaque starts | 24 | 18 frozen phase inputs |
| Independent comparator slot | 0 | 12 synthetic declarations | 26 | 0 |

The captured or declared neutral directory bytes match their assigned digests and agree across the records present for each of the 12 roots. The frozen phase inputs and modern reply frames count different process boundaries. Normalized broker values describe admitted common-adapter output. The comparator rows carry `common_adapter`, with no raw startup frame or consumed child frame. Every comparator declaration's terminal pin matches the exact common-adapter terminal. The author generator derives both comparator executable commitments from labeled synthetic strings. Thus no comparator executable or adapter bytes were observed. The shared report still has 98 confirmed attempts, 48 effect assignments and 99 inconclusive H1 primary profiles. The [earlier declaration review](../stage1-comparator-startup/README.md) retains the signature, trust, scope and source-snapshot controls.

## Handoff when the independent operator is enrolled

1. Use the approved common interface and development inputs from the [registered methods](../../../INDEPENDENT-COMPARISON-DRAFT.md#question-and-comparison-arms). The independent operator chooses the policy and supplies frozen executable, adapter, build and launch references. Retain the approved role, budget and information-access records through the existing coordinator and independent launch observer.
2. Verify the observed launch and the exact bytes at both interfaces. Bind the neutral startup, approved history, route and grant scope, executable and adapter to the assigned run. Keep the common signed requests and reached reply frames, the actual child input or equivalent independently witnessed process input, and its terminal and exit. Preserve refusal, timeout and no-record states with their attempted-contact evidence.
3. Reconcile normalized broker values to the actual consumed bytes under the pinned adapter. The existing `common_adapter` transcript at `53b760f` provides normalized records. Its `child_input_json` field is reserved for the candidate or broadcast modern stream in the source checker. Qualify a separate captured transcript or a reviewed interface extension to bind the operator's actual input and authorized executable. Any extension has its own prospective freeze and exact-head review. Charge attributable preparation, dispatch and retries once physically and to the declared standalone arm under the existing [contact-accounting procedure](../../../TRANSPORT-COVERAGE-DESIGN.md).

This handoff records verification boundaries for an already authorized independent operator. Only disclosed development data are included. The real comparator, untouched custody, equivalent operating grants, complete capture and final review remain open.

## Replay

Use Python 3.12.4. Both read-only replays exited 0 with empty stderr and identical output. The exact output SHA-256 is `e36f4619824c1cc5b8f87478d12adcafc7f85bec69e063a0ac2be1356e1081d1`.

```sh
set -eu
review=docs/research/evidence/independent/stage1-comparator-interface
scratch=$(mktemp -d)
author=53b760f3e5d7f51d81c54115fe381cb285f4baa3
git show 63c560a9cfa612b02cff62b796d554a8248944af:docs/research/evidence/independent/stage1-frozen-baseline-startup/receipts.tar.gz > "$scratch/receipt.tar.gz"
git -C ../hypothesis-validation show "$author:docs/research/development/independent-comparator-admission/replay.py" > "$scratch/author-replay.py"
git -C ../hypothesis-validation show "$author:docs/research/r2/src/h1_cost_capture/source.rs" > "$scratch/source.rs"
for run in first repeat; do
  timeout 15 python3 -B "$review/verify.py" "$scratch/receipt.tar.gz" "$scratch/author-replay.py" "$scratch/source.rs" \
    > "$scratch/$run.json" 2> "$scratch/$run.stderr"
  test ! -s "$scratch/$run.stderr"
  cmp "$scratch/$run.json" "$review/first.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

# Bind each billed contact to the recorded observer attempt

The previous partition model accepts a jointly substituted cluster ID if the two cost views agree and the count stays the same. This separate disclosed development replay applies the exact historical observer verifier to an independently pinned snapshot of the public-scope fixture. It joins each authenticated attempt nonce, raw request hash, channel and run to the arm in the pinned assignments. Both submitted views must cover that identity and allocation exactly once. The receipt shows an addressed timeout and its retry separately, and a pre-send cancellation remains zero. Two agreeing views of a charged contact contribute one charge. [Frozen design and input pins](PLAN.md) · [First report](first.json)

| Fixture | Preserved observation and disposition |
| --- | --- |
| Recorded signed capture | 96 physical attempts and one canceled reservation. Candidate 18, broadcast 26, 30.77% on this synthetic comparison. |
| Both cost views replace an ID or swap two run assignments | All 96 confirmed charges remain and the comparison is withheld even though the submitted totals agree. |
| Both cost views omit registry preparation | The timeout and retry remain charged. The report retains each missing nonce under each submitted view. |
| False charge for the cancellation or changed payer | Withholds the comparison and retains the actual observed totals. |
| Signed alternate empty registry under original pin | Rejected as different capture bytes, with no confirmed count from the supplied input. |
| Same alternate capture under its separately chosen pin | 94 confirmed charges and a conditional 16/26 arithmetic result. The change of authority is a retained capture-completeness counterexample. |
| Rehashed corrupt signature | No confirmed observation count or comparison. Ed25519 verification still refuses the archive. |

View order leaves the result unchanged. One view or an extra undeclared view withholds comparison. Verified source loss and grant violations remain visible on those refusals. A separate child-process test verifies that optimized Python cannot admit records via the assertion-based historical verifier. A running implementation would need an independently authorized capture commitment, verified closure, a scoped capture policy and immutable storage. These fixture signatures and the old scope do not establish an enrolled observer or complete physical capture for future workloads. The label `independent_comparator` is a historical surrogate. Registry preparation stays charged to the disclosed episode and never enters a representative field estimator. Field assignments and new empirical credits are both zero. [View inventory and decisions](views.json) · [First Red](red.log) · [View inventory Red](view-red.log) · [Exact commands and exits](verification.log)

![Confirmed contacts and withheld comparison outcomes on the disclosed synthetic observer fixture](observer-cost-join.png)

For the prospective Stage 1 handoff, both fixture alternatives share the same launch assignments, windows and registry stop reference. The recorded registry closes with three dispositions and the alternate closes empty. The eventual scorer needs an independently recorded, durable first observation commitment and a process for retaining both versions when scoped receipts disagree. [Exact closure comparison and proposed handoff](OBSERVATION-HANDOFF.md)

The first project-internal replay confirmed the recorded results and identified a malformed cost row that aborted the report before the 96 confirmed charges and independent safety failures were returned. The correction validates row shape and preserves the available facts while withholding the score. The regression first failed with an exception. The corrected archive passed four test methods across 20 fixture cases plus the optimized interpreter check. The separate signed pending example retains 96 confirmed contacts, zero canceled reservations and one unresolved boundary while withholding the comparison. [Initial independent review](../../evidence/independent/h1-observer-cost-join-review/INITIAL-REVIEW-RESPONSE.json) · [Malformed-input report](malformed.json) · [Regression Red](malformed-red.log) · [Pending-boundary report](pending.json) · [Final exact commands and exits](final-verification.log)

## Reproduce

Use Python 3.12.4, cryptography 48.0.0 and Matplotlib 3.10.8 with DejaVu Sans. The first report and view report are byte-identical in the exact replay. The prior standalone signature and coverage report is also byte-identical.

```sh
set -eu
lane=docs/research/development/h1-observer-cost-join
prior=docs/research/evidence/independent/h1-transport-coverage
head=c8a66c78185dcc63426f7e6da084e1548fad8b6d
source=dd5f82e028a369d8374ffcb0aab15e492ba923f5
source_path=docs/research/development/h1-transport-coverage/first.tar.gz
scratch=$(mktemp -d)
git archive "$head" -- "$lane" "$prior" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
git cat-file blob "$source:$source_path" > "$scratch/source.tar.gz"
shasum -a 256 "$scratch/source.tar.gz"
mkdir "$scratch/reference"
tar -xzf "$scratch/source.tar.gz" -C "$scratch/reference"
timeout 12 python3 -B "$scratch/$prior/check_coverage.py" "$scratch/reference" > "$scratch/prior.json"
cmp "$scratch/prior.json" "$scratch/$prior/first.json"
cd "$scratch/$lane"
AGENTCOTTAGE_DISCLOSED_TRANSPORT="$scratch/reference" timeout 12 python3 -B -m unittest -v test_join
timeout 15 python3 -B replay.py "$scratch/reference" > "$scratch/first.json"
timeout 15 python3 -B replay.py "$scratch/reference" --view-scope > "$scratch/views.json"
cmp "$scratch/first.json" first.json
cmp "$scratch/views.json" views.json
timeout 15 python3 -B replay.py "$scratch/reference" --malformed > "$scratch/malformed.json"
timeout 12 python3 -B pending_replay.py "$scratch/reference" > "$scratch/pending.json"
timeout 10 python3 -B inspect_closure.py "$scratch/reference" "$scratch/source.tar.gz" > "$scratch/closure.json"
cmp "$scratch/malformed.json" malformed.json
cmp "$scratch/pending.json" pending.json
cmp "$scratch/closure.json" closure-comparison.json
timeout 45 python3 -B render.py "$scratch/first.json" "$scratch/figure.png"
cmp "$scratch/figure.png" observer-cost-join.png
```

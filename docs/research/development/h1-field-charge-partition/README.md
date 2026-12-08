# Exact-once physical traffic before the H1 field estimate

The synthetic meter and the submitted partition carry the identity, endpoint, disposition, frame or sampled cluster, and standalone beneficiaries of each attempt. The reconciler admits weighted cluster costs plus separately counted frame preparation only when each captured attempt has one matching allocation, capture closes, and all ten preassigned preparation slots have explicit dispositions. The model groups preparation by its frame and uses a fixed known four-cluster size. Six of 17 controls admit the traffic calculation. Eleven withhold it, including one with a separately established grant violation that still fails the combined gate. [Design and literal first oracle](PLAN.md) · [Additional slot coverage](FOLLOWUP-PLAN.md)

| Synthetic control | Retained fact and disposition |
| --- | --- |
| Valid 8 and 10 preparation contacts | 72/104 gives 30.77% and meets. 74/104 gives 28.85% and misses. |
| Same endpoint retry | 73/104 gives 29.81% and misses. The additional physical contact stays charged. |
| One preparation contact serves both arms | 72/105 gives 31.43%. The event is one physical contact and two standalone allocations, regardless of order. |
| No proof | 104/104 misses. |
| Two charged contacts omitted by the submission | The independent meter retains 52 distinct addressed IDs, including the two missing entries. The submission alone gives 30.77%. |
| Matching capture and submission both omit two assigned slots | The roster refuses the projection whether the omitted slots were charged or explicitly canceled. An agreed extra slot is also refused. |
| A charge appears in both partitions | The naive duplicate allocation gives 26.92%. The reconciliation detects its ambiguous identity and withholds the comparison. |
| Same totals after a scope swap or a phantom replacement | Withholds the comparison. Identical arithmetic leaves the identity and scope disagreement visible. |

The first unreconciled Red failed eight adverse subcases. The second Red failed all three subcases of mutually consistent omissions or expansion. The revised archive passed two development test methods covering all 17 controls, plus the existing 3 preparation, 14 sampling and 4 bounded-cost tests. The 14-case JSON remained byte-identical across the second revision. No field assignments or primary empirical credits were observed. Capture authority, globally scoped identifiers, independently verified channel closure and a fixed non-overlapping preparation inventory remain prospective deployment requirements in an authorized representative population. [First report](first.json) · [Slot coverage report](inventory.json) · [First Red](red.log) · [Second Red](inventory-red.log) · [Exact commands, exits and digests](verification.log)

The initial internal review reproduced all seventeen controls and found an Important failure. Deleting the same sampled-cluster dispatch from both views raised during the fixed-support calculation and dropped a known grant violation. The corrected audit withholds numerical costs when the reconciled cluster count contradicts the frozen support. It retains proved grant or source failures and reports an inconclusive decision when neither is known. The four follow-up controls preserve all three findings and explicitly show that consistent identity substitution at the same cluster count still passes this numerical check. The original reports and figure remain byte-identical. [Initial review](../../evidence/independent/h1-field-charge-partition-review/INITIAL-REVIEW-RESPONSE.json) · [Follow-up plan](SUPPORT-FOLLOWUP.md) · [Support report](support.json) · [Regression Red](support-red.log) · [Final exact archive commands](final-verification.log)

The independent follow-up at `82742bbf5d3e131ce5171cea3ad0238a9c445c4c` closed the Important finding with 3 methods and all 21 controls. The reviewer found three stale checksum entries at that code head. The packaging update refreshed the index with all 21 files and retained the original index at `336783e2c67be30e4f0a4d602618653f6efecdf1`. [Final independent review](../../evidence/independent/h1-field-charge-partition-review/REVIEW-RESPONSE.json) · [Final checksums](SHA256SUMS)

![Seven synthetic field charge controls with admitted savings and withheld submitted arithmetic](charge-partition.png)

## Reproduce

Read the disclosed files from exact Git head `82742bbf5d3e131ce5171cea3ad0238a9c445c4c`. The command uses Python 3.12.4. The renderer uses Matplotlib 3.10.8 and DejaVu Sans.

```sh
set -eu
lane=docs/research/development/h1-field-charge-partition
shared=docs/research/development/h1-field-shared-cost
sampling=docs/research/development/h1-field-sampling
fixed=docs/research/development/h1-field-cost-bounds
head=82742bbf5d3e131ce5171cea3ad0238a9c445c4c
scratch=$(mktemp -d)
git archive "$head" -- "$lane" "$shared" "$sampling" "$fixed" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
cd "$scratch/$lane"
timeout 12 python3 -B -m unittest -v test_partition
timeout 15 python3 -B replay.py > "$scratch/first.json"
timeout 15 python3 -B replay.py --inventory > "$scratch/inventory.json"
timeout 15 python3 -B replay.py --support > "$scratch/support.json"
cmp "$scratch/first.json" first.json
cmp "$scratch/inventory.json" inventory.json
cmp "$scratch/support.json" support.json
timeout 45 python3 -B render.py "$scratch/first.json" "$scratch/inventory.json" "$scratch/figure.png"
cmp "$scratch/figure.png" charge-partition.png
```

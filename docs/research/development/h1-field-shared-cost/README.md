# H1 frame-level preparation in a probability sample

The existing finite-frame model estimates stable paired cluster totals. This separate development check adds a synthetic census of preparation calls made for the whole fixed frame. The census contributes once to each eligible standalone arm and is outside the inverse-inclusion-weighted cluster costs. The modeled frame has four clusters with one sampled. Its default cluster-only totals are 64 candidate and 104 broadcast. The expense is a count of addressed contacts. A failed addressed attempt remains charged. [Frozen plan](PLAN.md) · [Fixture](fixture.json) · [Literal oracle](oracle.json)

| Synthetic accounting case | Candidate / broadcast | Traffic disposition |
| --- | --- | --- |
| Eight known preparation contacts | 72 / 104 | Meets, 30.77% savings |
| Ten known preparation contacts | 74 / 104 | Misses, 28.85% savings |
| Eight known and two unresolved | 72–74 / 104 | Inconclusive |
| One of eight prep contacts serves both arms | 72 / 105 | Meets, eight physical contacts and nine standalone allocations |
| Capture closure missing | At least 72 / at least 104 | Inconclusive |
| No-proof control | 104 / 104 | Misses |

Omitting ten contacts would report 38.46% savings in the failing trial. Putting all eight contacts into the one sampled cluster before weighting would report 7.69% in the passing trial. Across the four possible draws from heterogeneous synthetic cluster costs, the fixed augmentation gives candidate estimates of 64, 72, 72 and 80, averaging the actual fixture total of 72. Reweighting the whole preparation amount produces 88, 96, 96 and 104, averaging 96. This is a fixed synthetic denominator example. The inverse-inclusion-weighted total has the unbiasedness property under the specified design. A ratio of estimated totals can still be biased when its denominator varies. [First machine result](first.json)

Duplicate, foreign and differently allocated ledger records retain independently verified physical contacts and withhold the combined decision. The unresolved cost control also preserves a known grant violation as a separate reason to miss the combined gate. An independently enforced upper bound on the complete set of possible frame-level calls is a fixture premise. The proposed use in the field still needs an authorized representative frame, scope across preparation and refresh, a complete independent frame-wide meter, disjoint ledgers, and actual cluster totals that stay stable across the assigned draw. A scope change or sample-dependent acquisition requires prospective review of the estimand before collection. There were zero observed field assignments, and the existing fixed 30% test and no-proof result retain their scopes. [Field authorization recheck](../../evidence/independent/h1-field-shared-cost-review/ADMISSION-RESPONSE.json)

![Five synthetic preparation accounting cases around the unchanged 30 percent cost criterion](shared-cost.png)

The first red omitted frame-level traffic and failed eleven assertions. The clean candidate passed two development tests over the eleven controls and full four-draw enumeration. Fourteen prior sampling tests and four fixed-inventory tests also passed. The earlier report, new first result and new figure reproduced byte for byte. [First red](red.log) · [Exact commands and exits](verification.log)

The project-internal reviewer independently reproduced the first report and figure. The review found that reordering the same beneficiaries changed the combined decision. The correction compares unique beneficiary sets, preserves the same physical and standalone charges in either order, and still withholds on repeated or different beneficiaries. The order regression failed in one test at Red and the revised archive passed all three development tests, all fourteen sampling tests and all four fixed-budget tests. The original machine report, figure and prior sampling report reproduced byte for byte. The final review found stale hash entries for the three updated Python files. This package refreshes the checksum index and preserves its original version at `ad834b5cbbcfe8875aa02f747076f22afc89b179`. [Initial review](../../evidence/independent/h1-field-shared-cost-review/INITIAL-REVIEW-RESPONSE.json) · [Follow-up plan](FOLLOWUP-PLAN.md) · [Regression Red](followup-red.log) · [Exact revised replay](followup-verification.log) · [Follow-up review](../../evidence/independent/h1-field-shared-cost-review/FINAL-REVIEW-RESPONSE.json)

## Reproduce

Run from this checkout with Python 3.12.4. Matplotlib 3.10.8 and the existing same-host fonts render the figure. The two adjacent development modules are taken from the same exact archive.

```sh
set -eu
lane=docs/research/development/h1-field-shared-cost
prior=docs/research/development/h1-field-sampling
fixed=docs/research/development/h1-field-cost-bounds
head=f87ce59299e7369d477bda839baf2b8cb408a21b
scratch=$(mktemp -d)
git archive "$head" -- "$lane" "$prior" "$fixed" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
cd "$scratch/$lane"
timeout 12 python3 -B -m unittest -v test_audit
timeout 12 python3 -B replay.py > "$scratch/replay.json"
cmp "$scratch/replay.json" first.json
timeout 45 python3 -B render.py "$scratch/replay.json" "$scratch/replay.png"
cmp "$scratch/replay.png" shared-cost.png
```

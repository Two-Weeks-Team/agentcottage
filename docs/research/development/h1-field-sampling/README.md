# Finite-frame sampling and H1 traffic bounds

This development option implements the [fixed probability-sampling plan](PLAN.md) and [exact expectations](oracle.json). It connects paired attributable cluster totals, independent sampling inside preassigned strata, the finite-population variance factor and separate conservative one-sided savings bounds. The population ratio is a ratio of totals. The point estimate weights each selected cluster by the inverse of its inclusion probability before taking that ratio. The first red test rejected point-only declarations that ignored sampling uncertainty or an unverified grant. [SRS finite population variance](https://online.stat.psu.edu/stat506/Lesson01) · [Cantelli one-sided bound](https://nvlpubs.nist.gov/nistpubs/jres/65b/jresv65bn3p211_a1b.pdf#page=6)

| Labeled synthetic example | Point savings | Lower and upper savings | Combined decision |
| --- | ---: | ---: | --- |
| Favorable point, one of 26 sampled | 30.77% | 1.18% to 97.34% | Inconclusive |
| Informative sample, 250 of 1,000 | 53.85% | 36.73% to 70.96% | Meets |
| Complete census at threshold | 30.00% | Exactly 30.00% | Meets |
| Complete census with total proof loss | 0.00% | Exactly 0.00% | Misses |
| Missing assigned census row | Unavailable | 15.38% to 65.38% | Inconclusive |
| Exact favorable cost and a proven grant violation | 30.77% | Exactly 30.77% | Misses |
| Exact favorable cost with unknown grant evidence | 30.77% | Exactly 30.77% | Inconclusive |

The informative sample uses the prespecified candidate variance ceiling `169000000/333` and integer radius 4,449. Against its 26,000 broadcast contacts, the lower sampling bound is `9551/26000`. The lower deterministic bound using only hard support and assigned rows is `7/52`. The weighted two-stratum case yields a point estimate of 25%, while treating selected clusters equally yields 50%. Zero and unverified broadcast denominators are reported separately. An unbounded partially sampled stratum withholds design-based inference. The cost and source and grant dispositions remain separately reportable.

The independent enumeration visits all six possible joint draws in each of 243 finite constructed frames. It checks the savings bounds of 1,458 complete and 1,458 partly missing samples against the actual frame ratios. The complete samples also verify the estimator means and variance ceilings. Noncoverage in these enumerated frames is zero in both directions. Real coverage and scenario frequencies need separately observed field evidence. Fourteen development tests and the earlier four fixed-inventory tests passed. The earlier machine-readable output replayed byte for byte. [First result](first.json) · [Figure](sampling-bounds.png)

Applicability to actual work requires a frozen authorized frame, independent selection, stable paired cluster totals, verified finite hard cost bounds and equivalent operating access. An allocation rule that reassigns setup or refresh bills according to which clusters happen to be drawn changes the quantities being sampled. Review that dependency, defensible cluster boundaries, precision, denominator and complete source and grant audits before any study commitment. These deterministic inputs carry zero empirical credit and no field collection authorization. [Operating admission](../../evidence/independent/operating-gate-handoff/admission.json)

## Reproduce

Python 3.12.4 and its standard library run the analysis and oracle. Matplotlib 3.10.8 renders the figure. Retain the earlier `h1-field-cost-bounds/traffic.py` alongside the new lane to reuse its threshold logic.

```sh
lane=docs/research/development/h1-field-sampling
(cd "$lane" && timeout 15 python -B -m unittest -v test_sampling)
timeout 15 python -B "$lane/test_sampling.py" --report > "$out/first.json"
timeout 25 python -B "$lane/render.py" "$out/first.json" "$out/sampling-bounds.png"
```

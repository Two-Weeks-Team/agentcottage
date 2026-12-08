# Ordered draw integrity for the H3 development screen

This disclosed synthetic fixture attaches 1,176,000 deterministic six-bit draw records to the existing fixed-horizon screen across 98 cells and 49 assigned sizes. Freeze `7df8a352824b69f93c5bfc7852d505937a23727d` pins the contract before the new evidence. The forward generator and the inverse-permutation checker use the same predeclared ranks. The successful full fixture reproduces the already checked numerical choices of 12 nominally and 13 after the search adjustment. These are numerical fixture outputs with zero empirical credit.

| Synthetic input | Aggregate screen | Ordered validation |
| --- | --- | --- |
| Full fixed grid | Nominal 12, adjusted 13 | 98 complete cells |
| Short boundary size 12 and missing alternative size 13 | Both selections withheld | 11,999 and absent, all 49 sizes retained |
| Second slot repeats the first draw with the same mask | Input and output bytes identical to full grid | Rejected for duplicate ordinal before ordered scoring |
| Two slots exchange opposite masks | Input and output bytes identical to full grid | Rejected for disagreement with frozen draw before ordered scoring |

The first red run reproduces the limits of the older aggregate-only projection with six failed expectations, two exceptions and three passes. The ordered check passes all 11 tests. The unchanged Rust candidate at `acf51135670bbb86839263ef085453971987955e` passes 28 locked offline tests. Two independent clean-archive binaries of that exact source produce all 122 output files byte for byte, and both figure renders match. The measures distinguish within-fixture attempt correspondence from authenticated simulation execution and statistically independent sampling. The latter two, the approved pilot, calibrated coverage and joint power, and the actual confirmatory sample floor remain open.

## Reproduce

Use the existing H3 crate extracted from `acf51135670bbb86839263ef085453971987955e` and Cargo 1.95.0. The checker uses Python 3.12.4 and the figure uses Matplotlib 3.10.8. `selector` points to the locally built executable. `out` is a fresh run directory.

```sh
lane=docs/research/development/h3-draw-provenance
(cd "$lane" && timeout 15 python -B -m unittest -v test_audit)
timeout 50 python -B "$lane/replay.py" "$selector" "$lane/contract.json" "$out"
timeout 30 python -B "$lane/render.py" "$out/summary.json" "$figure"
```

All four incumbent scorer calls exit 0. Two calls deliberately show what the older histogram-only boundary receives. The source audit on each of those corrupted captures refuses admission before invoking the ordered scorer. The replay driver exits 0 when those independent checks match the contract.

[First source and output archive](first.tar.xz) · [Machine-readable result](summary.json) · [Exact commands and exits](verification.log) · [Figure](draw-provenance.png)

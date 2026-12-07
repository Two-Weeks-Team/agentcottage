# H1 field traffic threshold with incomplete capture

This development check implements the [frozen arithmetic contract](PLAN.md) and [literal oracle](oracle.json) at `477b1043062b2c942787aea91bbcaf317db828a9`. For positive weighted broadcast cost, an exact 30% reduction corresponds to a nonnegative `7B − 10C` margin. The model brackets that margin over every allowed completion. A missing upper bound stays unbounded. Zero or unverified broadcast denominators withhold the ratio.

| Synthetic example | Allowed candidate / broadcast costs | Arithmetic disposition |
| --- | --- | --- |
| Verified bound despite incomplete preparation itemization | 16–18 / 26 | Meets in every completion |
| Additional charged preparation can cross the threshold | 18–20 / 26 | Inconclusive |
| Confirmed charges already exceed the budget | At least 19 / 26 | Misses in every completion |
| No-proof control | 26 / 26 | Misses |
| Candidate upper cost is unknown | At least 16 / 26 | Inconclusive |
| Possible zero broadcast | 0 / 0–26 | Positive denominator unverified |
| Known zero broadcast | 0 / 0 | Ratio undefined |
| Exact threshold | 7 / 10 | Meets at equality |

The independent exhaustive oracle checked 1,296 two-assignment cells by enumerating possible completed cost records and comparing their exact rational savings. It recorded 169 meets, 305 misses, 498 inconclusive, 288 unverified positive denominators and 36 known zero denominators. These are deterministic counts of a constructed grid. No probability weights were assigned to the grid cells. Four unit tests passed with 13 literal examples and 14 malformed or incomplete input rejections. [First machine-readable result](evidence/first.json)

The lower and upper limits characterize the assigned costs conditional on supplied valid bounds. The helper checks neither the validity of a ledger ceiling nor equivalence of two arms' available responses. Field inference needs positively identified broadcast cost, representative paired records, verified capture including attributable acquisition and refresh, a calibrated sampling procedure and independent source and grant audit. There were zero observed field assignments. The no-proof source-exactness bound and 30% gate retain their existing scope.

## Reproduce

The failing tracer at `d04508c8c32f27f90939e364500bc16afd361c4b` exited 1 because the entry point was absent. The first implementation passed the tracer. The refactored candidate at `3f8aee23a64c35434873751e2915db955465e431` passed all four tests from a clean exact archive. The report was byte-identical across original, repeat, refactor and clean archive runs. Python 3.12.4 and the standard library suffice. [First red](evidence/red.log) · [Green tracer](evidence/green-tracer.log) · [Full green](evidence/green.log) · [Refactor](evidence/refactor.log) · [Exact archive transcript](evidence/archive.log)

```sh
set -eu
lane=docs/research/development/h1-field-cost-bounds
scratch=$(mktemp -d)
git archive 3f8aee23a64c35434873751e2915db955465e431 -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
python3 -B "$scratch/$lane/test_audit.py" -v
python3 -B "$scratch/$lane/test_audit.py" --report > "$scratch/replay.json"
cmp "$scratch/replay.json" "$lane/evidence/first.json"
shasum -a 256 -c "$lane/SHA256SUMS"
```

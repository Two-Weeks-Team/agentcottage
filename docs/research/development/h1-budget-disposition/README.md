# H1 budget disposition development check

The [plan and literal oracle](FREEZE-SHA256SUMS) were fixed at `20a22e0b054ac714556774017f0020279daaac00`. Seven tests failed before implementation and pass through the new CLI. The first and clean replay results match at SHA-256 `a683bb10bad145f4638938e175fbd22440491aa5b88e90a85c99ee7be56963b3`. The 11 synthetic inputs produced two supported cost decisions, two rejected and seven inconclusive. [Red log](red.log) · [Verification](verification.log) · [Results](first.json)

With a verified complete 26-contact broadcast baseline, a known candidate lower bound of 19 fails the 18-contact cap even if the rest of the capture is missing. The incomplete 16–18 interval fits the cap arithmetically and stays inconclusive for cost qualification. The 18–19 interval crosses the cap. A stopped broadcast with 24 observed contacts keeps those observations and withholds the fixed-denominator budget verdict. The zero-charge control exercises the arithmetic only. All fixture classifications preserve the difference between observed or asserted bounds and a complete charge record.

This is an independent budget-only control. It uses fixed synthetic coverage inputs and adds no source, effect, authorization or field-efficiency evidence. Actual confirmed charges and the independently justified upper bound require the dispatch and coverage records in the prospective methods.

## Reproduce

Use Python 3.12.4. Original disposable copies are under `/private/tmp/agentcottage-h1-budget-disposition.6VEpiH`.

```sh
set -eu
cd docs/research/development/h1-budget-disposition
shasum -a 256 -c FREEZE-SHA256SUMS
timeout 60 python3 -B -m unittest -v test_budget
scratch=$(mktemp -d)
for pass in first replay; do
  mkdir "$scratch/$pass"
  cp budget.py "$scratch/$pass/"
  cp -R fixture "$scratch/$pass/"
  (cd "$scratch/$pass" && timeout 10 python3 -B budget.py fixture/cases.json \
    35a002519b48965b9f5837471f0eec999d5d8776798ac5001b17f6953889acb7) > "$scratch/$pass/output.json"
  cmp first.json "$scratch/$pass/output.json"
done
shasum -a 256 -c SHA256SUMS
```

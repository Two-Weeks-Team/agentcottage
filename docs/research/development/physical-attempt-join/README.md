# Physical attempt join development result

The plan, literal oracle and three input files were pinned before implementation at `f9a78c6ff1b429536388c9aba0b4c5cc4a4d3bd1`. The CLI joins a custody assignment, exact broker request and physical meter entry by assignment and attempt IDs, request SHA-256, nonce and addressed endpoint. The meter rows deliberately arrive in reverse order. The output follows launcher attempt order, which the development contract uses for retry lineage. [Plan](PLAN.md) · [Frozen inputs and oracle](FREEZE-SHA256SUMS)

All six fixture attempts retained one charge each. The result retains two delivered replies, an explicit empty reply, a refused reply, a timeout and an unrecorded preparation contact. The successful retry keeps its own charge, and its timeout predecessor also remains charged. The interface-shaped fourth arm is a synthetic test double. [First result](first.json)

Eleven tests initially failed with exit 1 because the join CLI was absent. All eleven passed after implementation and the small retry-field refactor. The one valid fixture and ten refused controls are tested through the CLI. Refused controls require exit 2 and empty stdout, including a repinned foreign condition, missing and phantom meter entries, a repeated disposition, an uncharged observation gap, a foreign endpoint, an ineligible predecessor and nonce reuse. The first and replay reports matched at SHA-256 `13708309cd794da958547057a36fe86c45c57c6ac964eeca81ffc4114daab0e7`. [Red](red.log) · [Verification](verification.log)

This checks reconciliation within an input cohort. It cannot establish who produced the pins, whether both sources omitted the same physical attempt, or whether a nonce was already consumed in another cohort. The preflight also leaves proof cost allocation, genuine source and effect observation, grants and actual role enrollment to their corresponding verifiers. Stage 1 can use this as a development control for the previously identified accounting gap. Any confirmatory path still needs the independently owned comparator, authenticated issuance and capture, custodian and reviewer, signed assignment and independently witnessed complete meter coverage.

## Reproduce

Use Python 3.12.4 from the repository root.

```sh
set -eu
cd docs/research/development/physical-attempt-join
shasum -a 256 -c FREEZE-SHA256SUMS
timeout 60 python3 -B -m unittest -v test_join
scratch=$(mktemp -d)
for result in first replay; do
  timeout 10 python3 -B join.py \
    fixture/custody.json 711fbe32ff6bd20ce0c470faa3cb1a461127ad32f915b83c83c9b090a8d52cff \
    fixture/launcher.json b12bf3b79191f36c80182ba8b12c21fb797b468e3820abf8267c462b594bef08 \
    fixture/meter.json 534666044e0cf16b8c1307a2c584690ebd34ad339cf28eb531dcdcda1dfd3514 \
    > "$scratch/$result.json"
  cmp first.json "$scratch/$result.json"
done
shasum -a 256 -c SHA256SUMS
```

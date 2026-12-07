# Development lower bound for the common execution ceiling

Recounted the public three-arm archive at `6616ab38299370fffebc54593db11694a288a920` under the local pre-run contract `b5f1e1f95c1f4db204d99cc85c9c038ff42e49a9`. All 144 cells and 99 primary cells matched the prior scored contact totals. The independent comparator remains absent from those development observations.

The frozen R2.1 arm in the unavailable-registry condition uses four registry requests and 26 schedule requests per cell. **30 contacts** is therefore the minimum ceiling that would preserve all the retained primary traces. The schedule-only arm uses 26, and the retained candidate primary totals range from 16 to 18. The archive contains zero separate `before_episode` requests.

| Hypothetical ceiling | Candidate primary traces over cap | Schedule primary traces over cap | R2.1 primary traces over cap | Affected primary profiles |
| ---: | ---: | ---: | ---: | ---: |
| 18 | 0 | 99 | 66 | 99 |
| 26 | 0 | 0 | 33 | 33 |
| 29 | 0 | 0 | 33 | 33 |
| 30 | 0 | 0 | 0 | 0 |

The table describes the preserved traces against hypothetical integer ceilings. Before the executable freeze, account for allowed retries, actual preparation and evidence-acquisition costs, the independent comparator's allowed execution path, and the approved resource envelope. The actual common ceiling remains unset. The **18/26** outcome threshold is unchanged. All 99 primary profiles remain inconclusive in the three-arm development record. [Machine-readable recount](first.json) · [Prospective comparison](../../INDEPENDENT-COMPARISON-DRAFT.md)

## Exact inputs and replay

The archive has SHA-256 `2640a33f6965cd879e978f50cdd6d63aa4e40685e38c1c7a832c63aabb608ce3`. The contract has SHA-256 `27eb96d16720d225f3f27082404eed6ff141ee818f15576f6e44ceceab64ac43`. The replay summary has SHA-256 `c8ff8e8148916cf2780774baa6b0b43a741d73313c6bd22e125788adab3d6ebb`. Both Python 3.12.4 runs and the byte comparisons exited 0. The checker verifies archived plan, oracle and run commitments and reconciles the meter and standalone allocation against all scored cells. Local logs and extracted evidence are in `/private/tmp/agentcottage-execution-envelope.0PAqgx`.

```sh
set -eu
scratch=$(mktemp -d)
review=docs/research/development/crossed-execution-envelope
git show 6616ab38299370fffebc54593db11694a288a920:docs/research/development/h1-crossed-integration/first.tar.gz > "$scratch/source.tar.gz"
for run in first replay; do
  timeout 60 python3 -B "$review/recount.py" "$review/contract.json" "$scratch/source.tar.gz" > "$scratch/$run.json"
  cmp "$scratch/$run.json" "$review/first.json"
done
cmp "$scratch/first.json" "$scratch/replay.json"
```

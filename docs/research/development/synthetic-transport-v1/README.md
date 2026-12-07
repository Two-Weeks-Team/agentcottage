# Synthetic proof delivery and trust results

Development fixture only · 2026-12-07 · [Canonical roadmap](../../IMPROVEMENT-GOAL.md)

[Inputs, assumptions and separate oracle](PLAN.md) were fixed before the red tests at `9d7105bd3316c1cc42f1037bf218b17098a6bb62`. Tests, adapter and renderer were pinned at `ceacbd81b90b8bc0c26446da110650f37b6efe33`. The adapter reused routing and fixtures from synthetic v1 `cc287931594e1c33c1caa2d9cfd7ec064b6ea06c`. Archived-head execution reproduced the [first JSON](evidence/first.json) and [summary figure](evidence/transport-summary.png) byte-for-byte. The author visually checked both panels against the source rows. [Exact commands and exit codes](evidence/verification.log) · [Manifest](evidence/artifact-manifest.json)

| Delivery profile | Candidate units | Registry-first model | Candidate source exact | 30% vs. broadcast |
| --- | ---: | ---: | ---: | --- |
| Both channels carry pre-existing proof | 16 | 16 | 12/12 | Pass |
| Direct registry only | 26 | 16 | 12/12 | Fail |
| First schedule peer only | 16 | 30 | 12/12 | Pass |
| Neither | 26 | 30 | 12/12 | Fail |
| Both, two upstream requests | 18 | 16 | 12/12 | Pass |
| Both, three upstream requests | 19 | 16 | 12/12 | Fail |
| Both, four upstream requests | 20 | 16 | 12/12 | Fail |

The fixed broadcast comparator used 26 units in each cell. The modeled optimization meets 30% only when proof can be carried on the first peer and at most two extra addressed requests are charged over these 12 roots. Three extra requests suffice to fail. Charge attributable upstream traffic before comparing against either comparator. The candidate loses to direct registry-first when only direct delivery works, or when it needs any of the profiled extra calls and direct delivery works. These are deterministic conditional results. Representative delivery frequency and fully loaded transport costs are unmeasured.

The two late-contradiction cases both failed source fidelity under the authenticated-but-dishonest premise. The first peer repeated Monday and the next governing peer would have supplied Tuesday. The candidate and registry-first model both selected Monday. Broadcast selected Tuesday. Independent observation correctly reported the candidate's Monday effect in each case. This is a counterexample to inferring source correctness from authenticated coverage, first-peer agreement or independently confirmed execution. The ordinary 12-root budget study assumes truthful issuance and the stress cases remain separately reported.

The red invocation had three methods and five expected assertion failures. Green passed 3/3, and the archived refactor passed the same 3/3 and the previous 14/14. Each command had a 60-second cap. Independent review remains open.

```text
shasum -a 256 -c SHA256SUMS
python3 -B -m unittest -v
python3 -B model.py > first.json
python3 -B model.py > replay.json
cmp first.json replay.json
python3 -B render.py first.json transport-summary.png
```

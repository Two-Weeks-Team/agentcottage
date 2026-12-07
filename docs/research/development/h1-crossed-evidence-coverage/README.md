# H1 crossed comparison evidence coverage

The [audit plan](PLAN.md) was frozen at `bb4201abdae8c15cdf175a61d57afb515e56b9bc`. The verifier used three pinned and previously disclosed development archives. Both runs exited 0 and produced an identical result at SHA-256 `2cde394aef5f8ff6f56648569da19591bdedc0859922589f5aa8ff18d957755f`. The audit retains the historical scores and records whether they supply the required condition evidence. [Machine-readable result](first.json)

## Crossed denominator and condition gaps

The original crossed development grid contains 48 profiles per direct-registry state, 144 total, with all 99 primary and 45 remaining rows inconclusive for lack of an independently operated comparator. In this constructed input, the candidate's cost and source columns alone met the 18-contact, 26-contact broadcast and 12/12 source thresholds in 33 of 33 primary profiles in each state. That arithmetic is a partial development result. The absence of a fourth arm remains in every profile. [Independent archived grid verification](../crossed-intake-audit/README.md)

Every later signed ASCII or Unicode phase control uses the structural `complete`, witness 1, mask 0 key. All six phase controls have different plan and oracle commitments from the crossed archive. The `independent_comparator` label in those controls denotes a development fixture. Their registry evidence covers one root in each control, with no observed registry response for the other three planned closure roots. The confirmed attempts in the table are totals for each supplied synthetic fixture.

| Signed phase control, in each encoding | Recorded registry state at the reached root | Unchecked closure roots | Confirmed fixture attempts | Archived cell disposition |
| --- | --- | ---: | ---: | --- |
| Matching | Current claim matches the case, tick, local revision and day, and eligible schedule set | 3 | 94 | Passed |
| Stale | Claim tick precedes the startup tick at the reached registry | 3 | 97 | Passed |
| Unrecorded | No recorded reply evidence of proof availability | 3 | 94 | Inconclusive |

The stale fixture retains a local passing inquiry disposition while contradicting a current direct-proof promise at that reached request. The unrecorded response leaves the root's proof availability unresolved. The positive matching response checks a single root. A complete-profile finding needs anchored condition evidence on all four roots. Matching a condition label and route mix cannot establish that the captures belong to the crossed study.

## Before a fresh crossed run

Bind the assigned availability state to the exact plan, oracle and response inventory for each closure root under separate custody. Use the independently committed condition inventory to account for a root that a policy legitimately skips. Reconcile the actual signed response and paid attempt when a policy reaches the registry, recording a discrepant or missing response separately from the planned condition. Charge any attributable acquisition and verification traffic under the frozen rules. The baseline and phase archives currently supply zero aligned four-arm profiles. Field efficiency and representative costs still require observed work.

## Reproduce

Use Python 3.12.4. Both verifier runs and every byte comparison below exited 0. Scratch input archives and results are at `/private/tmp/agentcottage-crossed-evidence-coverage.GY9Szq`.

```sh
set -eu
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
study=docs/research/development/h1-crossed-evidence-coverage
scratch=$(mktemp -d)
git -C "$co" show c82772c8773f22c1f02134ef208724ece9e3f347:docs/research/development/h1-crossed-integration/first.tar.gz > "$scratch/crossed.tar.gz"
git -C "$co" show 1372510e013da41a6d3d30dbada404a51b79396a:docs/research/development/h1-frozen-input/first.tar.gz > "$scratch/ascii.tar.gz"
git -C "$co" show 05b516d744d574f98e73972f8c727ea6b5973bed:docs/research/development/h1-frozen-input/unicode-first.tar.gz > "$scratch/unicode.tar.gz"
for run in first replay; do
  timeout 15 python3 -B "$study/verify.py" "$scratch" > "$scratch/$run.json"
  cmp "$study/first.json" "$scratch/$run.json"
done
shasum -a 256 -c "$study/SHA256SUMS"
```

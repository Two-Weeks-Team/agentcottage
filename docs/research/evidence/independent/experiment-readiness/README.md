# Independent experiment admission review

Project-internal review of author readiness heads `8200e351445e6b3306101a17a97810b6093f6d6f` and corrected `986a3661dbf7abd3c5bfa24c5a7a15b7e53d4714`. Both descend from `53869076d5574b736337c8114c9dd68e657d883b` and the kickoff merge. The wording correction requires four distinct authenticated M2 roles. Only the readiness document and its manifest changed between the two evidence heads. The prior protocol and historical first-score files match their parent, and the original manuscript PDFs are unchanged in this revision. Both manifests had 13 authorized files verified by SHA-256. The two earlier development case and oracle objects were checked by equality to the kickoff Git blob IDs, without reproducing their contents. [Exact-head audit record](first.json)

The registered private methods reference still points to `d54d8a9736b106cf8db53d9ca88387e7996ff225` and `main` to `1460755873575c1ef73734065f27cad6402078ad`. That authenticated registration records the file commitment and time. The separate external-review requirement remains open. The M2 pilot inventory returned the kickoff HEAD, zero attached agents and zero matching agents in the complete environment listing. The author worktree had 36 repository PR references and the authenticated project issue listing returned zero. These are scoped registry observations. In the prior M2 release report, the paired README check established that path and the reported host. Actual receiver startup and the full checkout remain separate checks. [Filtered current metadata](live-metadata.json) · [Methods registration receipt](../../../methods-commitment/REGISTRATION-RECEIPT.md) · [Release review](../release-preflights/README.md)

The existing project-internal coordinator checked the records after the readiness and independent release checkpoints. Its reply substantiated no new approved operating reference across Stage 1, M2 or H3. The exact request and answer were read in the original coordinator session with the turn in state `done`. The metadata observation and project response establish the result within the records consulted. [Coordinator response](coordinator-response.json)

| Scope | Verified outcome or current admission |
| --- | --- |
| Historical H1 and H2 | The two sealed H1 gates remain unmet on their scored populations. Historical H2 supports the matched source and attribution contrasts within the fixtures. The corrected readiness record preserves their denominators and separates source hold, confirmation and grant. |
| Fresh Stage 1 and field H1 | Complete prospective freeze, distinct authorized comparator and launch witness, equal rights and charged capture, untouched custodian and the live comparison are still due. The 99 primary profiles remain inconclusive. Representative field work and measured attributable costs are needed for the separate field estimate. |
| Paired M2 | Actual signed scopes for distinct owner, executor, observer and successor, enrolled route and journals, operating interval and receiver execution are still due. The real offline disposition, single effect, independent reading and returned successor receipt remain open. |
| H3 | The six real feasibility triples need the approved qualified and consented operators, coordinator, evaluator, work and history scope, independent time and cost sources, and approved bounds. Pilot-calibrated coverage and power, confirmatory freeze and empirical H3 outcomes remain open. |

## Reproduce

This exact-head verification and the six read-only metadata queries exited 0. The metadata script emits only filtered records for the local checkpoint. Its output can change as authorized registrations change. [Traced read-only commands](metadata.log)

```sh
set -eu
review=docs/research/evidence/independent/experiment-readiness
author=$(cd ../hypothesis-validation && pwd -P)
scratch=$(mktemp -d)
python3 -B "$review/verify_readiness.py" "$author" > "$scratch/first.json"
cmp "$scratch/first.json" "$review/first.json"
bash -x "$review/read_live_metadata.sh" "$scratch" > "$scratch/metadata.log" 2>&1
```

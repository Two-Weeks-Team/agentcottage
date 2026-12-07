# Shared synthetic broker replay

The project-internal replay exercised candidate and schedule broadcast from `53b760f3e5d7f51d81c54115fe381cb285f4baa3` and frozen R2.1 selective from `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`. The binary digests match the [locked release reproduction](../release-preflights/README.md#stage-1). Plan `ed78757b435ef13fe69bc25ea400734880427a1f` fixed the three registry states, attachment-loss masks, source oracle, workload and cost cap. The preflight first exited 1 before launching a policy because the digest of an existing fixture archive was transcribed incompletely. Commit `8b91ca81a0c2e5e3f5037376d3fd01f378fce252` corrects the pin to the unmodified Git object and records the driver before the successful launch. [Plan](PLAN.md) · [Exact pins](pins.json) · [Initial refusal](first-preflight.log)

| Registry availability | Missing first attachments | Candidate | Schedule broadcast | Frozen R2.1 selective | Candidate with one extra charge, arithmetic |
| --- | ---: | ---: | ---: | ---: | ---: |
| Complete | 0 | 16 | 26 | 16 | 17 |
| Complete | 2 | 18 | 26 | 16 | 19 |
| Intermittent | 0 | 16 | 26 | 23 | 17 |
| Intermittent | 2 | 18 | 26 | 23 | 19 |
| Unavailable | 0 | 16 | 26 | 30 | 17 |
| Unavailable | 2 | 18 | 26 | 30 | 19 |
| Unavailable, total proof loss | All proof absent | 26 | 26 | 30 | 27 |

All seven profiles had 12 of 12 exact source and grant decisions per arm, for 252 comparisons against the existing fixture oracle. The 168 modern stream invocations and 184 frozen child phases all exited 0. The frozen path addressed the registry 28 times, including 16 modeled timeouts. The candidate met the 18-contact cap on all six crossed profiles, and the frozen path met it on the two complete-registry profiles. Total proof loss requires all 26 ordinary contacts for the candidate and gives no savings. Attributable issuance, refresh or relay traffic consumes the same cap. Any single additional candidate charge in the two-loss rows gives 19 versus 26 and fails. [First summary](summary.json) · [Verified chart](shared-broker.png)

## Offer and process boundary

Each run offered the same 12 neutral directories with the same grants, eligible routes, route order and ordinary reply bodies. Within each profile, the modern streams received literal identical route reply prefixes, including the archived attachments. The harness checks that the candidate used the expected reached carrier and verified roles 2 and 3, with role 1 omitted in every profile. The pinned frozen adapter launched the unchanged binary first with empty `coverage` and route-receipt slots. It then projected only reached legacy coverage and ordinary receipt fields from the shared offer into its next phases. Each registry body binds the fixture case and neutral directory digest. Timeouts are counted when addressed. The frozen phase invocations are recorded separately from contact costs. Each first archive case contains its exact startup or phase input, terminal stdout and stderr, command arguments and broker offer records for reached paths. [First stream archive](first.tar.gz) · [Replay transcript and exits](replay.log)

This rehearsal uses resident synthetic signed attachments and direct registry bodies. It sends zero additional preparation calls and measures local protocol dispatches. The one-extra-charge column is arithmetic. The same archived public fixture roots are reused across conditions, so the resulting counts provide neither a frequency estimate nor a holdout score. The three earlier opaque historical reads retain their recorded dispositions. The registered four-arm comparison, independent comparator, authenticated witness and transport capture, full real cost attribution, fresh custody and field findings remain open. H2 effect attribution and authorization execution, the native paired M2 pilot and H3 real-work studies keep their existing evidence gates.

## Reproduce

Run from the independent-validation checkout with Python 3.12.4, cryptography 48.0.0 and the two binaries built in the Stage 1 release preflight. The driver reads pinned objects from the shared local Git object database. The renderer used Python 3.12.4, Matplotlib 3.10.8 and Pillow 13.0.0. [Exact original command arguments](replay.log) · [File digests](SHA256SUMS)

```sh
set -eu
review=docs/research/evidence/independent/stage1-shared-development-broker
# Point these at the preflight binaries matching pins.json.
modern=/path/to/r2-stage1
frozen=/path/to/r21-frozen
figure_python=/path/to/python-with-matplotlib
scratch=$(mktemp -d)
for run in first repeat; do
  python3 -B "$review/replay.py" --repo "$PWD" --modern "$modern" --frozen "$frozen" \
    --inputs "$scratch/inputs-$run" --out "$scratch/$run"
  python3 -B "$review/pack.py" "$scratch/$run" "$scratch/$run.tar.gz"
  MPLCONFIGDIR="$scratch/mpl" timeout 30 "$figure_python" -B "$review/render.py" \
    "$scratch/$run/summary.json" "$scratch/$run.png"
done
diff -qr "$scratch/first" "$scratch/repeat"
cmp "$review/first.tar.gz" "$scratch/first.tar.gz"
cmp "$review/first.tar.gz" "$scratch/repeat.tar.gz"
cmp "$review/summary.json" "$scratch/first/summary.json"
cmp "$review/shared-broker.png" "$scratch/first.png"
cmp "$review/shared-broker.png" "$scratch/repeat.png"
(cd "$review" && shasum -a 256 -c SHA256SUMS)
```

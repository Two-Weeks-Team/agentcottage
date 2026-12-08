# Frozen policies across signed synthetic registry availability

The same fixed 12-root, 26-unit workload is compared under three direct registry conditions. Both frozen arms use the actual signed R2.1 executable. The first relay misses on closure root 0, witness 1 is omitted, and the other reached witnesses remain available. The candidate pays for its one preparation. Every registry request is charged, including each signed timeout.

| Direct registry | Candidate | Frozen schedule | Frozen selective | Modeled fourth arm | Matched physical charges | Admitted comparisons |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Complete | 18 | 26 | 16 | 26 | 86 | 3 |
| Intermittent | 18 | 26 | 23 | 26 | 93 | 3 |
| Unavailable | 18 | 26 | 30 | 26 | 100 | 3 |
| Unavailable offers relabeled intermittent | 18 | 26 | 30 | 26 | 100 | 0 |

All four arms in every row have 12/12 exact source decisions and zero grant errors. The three valid profiles meet the integer cap of 18 against frozen schedule, a reduction of 8/26 (30.77%). The candidate costs two contacts more than frozen selective with a complete registry, five fewer with intermittent registry, and 12 fewer with unavailable registry. Each frozen selective run set includes four registry requests. The fallback adds seven route contacts in the intermittent profile and 14 in the unavailable profile relative to complete. The adverse fixture uses the same signed requests and responses as unavailable, with the declared assignment and corresponding role and custody pins rebound to intermittent. The two expected registry claim roots produce `registry_reply_mismatch`. All 100 charges remain and all three H1 comparisons are withheld. The H2 audit stays identical after normalizing the profile identifier, including 48 assigned, one unresolved, and an independently attributed wrong-day fixture effect on day 79 without confirmation.

The fixed [development plan](PLAN.md) and [comparison oracle](oracle.json) were committed before the new execution. The prior complete input and scorer output replay byte for byte. Unavailable direct registry retains reachable relay evidence in this test. The [separate total-proof-loss control](../h1-full-shared-broker/README.md) keeps its original failure. The synthetic trust keys, timeouts and costs establish zero empirical primary endpoints. Independent fourth-arm operation, field transport and upstream capture, fresh paired custody, actual M2/H3 and final external review remain open. This run has a same-checkout replay verification.

## Reproduce

Start from the locked [frozen schedule scorer materials](../h1-crossed-frozen-schedule/qualification/README.md). Use the exact frozen signed executable and projection there. Run the replay below from the patched source archive root with Python 3.12.4 and cryptography 48.0.0. `review` is this checkout and `out` is a new replay directory.

```sh
timeout 55 python -B "$review/docs/research/development/h1-signed-registry-cross/replay.py" \
  "$scorer" "$frozen" "$projection" \
  "$review/docs/research/development/h1-frozen-selective-crossed/first.tar.gz" \
  "$review/docs/research/evidence/independent/stage1-registry-claim-reconstruction/argv-and-streams.jsonl" "$out"
```

Each combined scorer exits 1 and produces structured output because the overall study remains inconclusive. The replay driver validates those exits and exits 0. Both pinned scorer builds produce 1,162 byte-identical files. The source, exact subprocess commands, signatures, accounting and scorer traces are in the archive. The image derives from the summary, with the negative control reported separately in the table.

[First-run source archive](first.tar.gz) · [Summary](summary.json) · [Exact replay record](verification.log) · [Figure](registry-cross.png)

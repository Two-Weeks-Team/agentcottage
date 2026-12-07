# Stage 1 replay of the frozen baseline launches

Project-internal review of one disclosed synthetic complete-registry profile. The [plan](PLAN.md) is pinned at `771bd813f3180fb9504102d33d7bdb2f97c74bd6`. The profile is from `53b760f3e5d7f51d81c54115fe381cb285f4baa3`, scored by `1b4ec9f52c4af4f22e9290743fe6b8bab2d70e2c`. The replay uses the actual unchanged R2.1 executable from `4a54d16c42006f2ffdcbcfb36e419efa0b325f38` and the pinned bridge from `6a0da4f98276dcc64c026fad01b49fcc2a5c9997`. The historical Ed25519 tag `c5bff0b55be6e37261740082b231c78c7b152300` verified and resolves to the frozen source. The reconstructed frozen executable SHA-256 is `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83` and the bridge SHA-256 is `c5a959ecf2d45f0e7468644a724823a67c9937cf70f306263dadc6e92f4e2dbe`. [Earlier frozen reconstruction](../stage1-release-reproduction/README.md)

## Observed archived-response replay

The actual signed frozen binary ran 45 child invocations across 24 assigned control launches. Each of the 24 directory inputs carried null coverage, no route receipts and neutral modeled observation fields. The adapter received only the corresponding archived, already reached reply when the child requested it. The scheduled control used its directory and route phases on all roots. The frozen selective control completed eight ordinary or held runs through the directory and route phases, and closure root 0 through the directory and registry phases. Those 21 completed runs matched the original source, grants and reached routes. The two prior exact phase transcripts, both on closure root 0, also reproduced byte for byte.

| Control arm | Full phase sequence reproduced | Missing first reply in the recorded sequence | Archived contacts covered by completed replays |
| --- | ---: | ---: | ---: |
| Schedule broadcast | 12/12 | 0 | 26 |
| Frozen R2.1 selective | 9/12 | 3 | 13 |

For closure roots 1, 2 and 3, the actual frozen selective policy requested the registry first. The archived first contacts were ordinary routes. The replay stopped on each mismatch and retained the actual emitted directory stdout, the attempted request and the next archived request. All 11 archived schedule contacts across those three roots remain behind the missing registry boundary. The complete-registry inventory has a SHA-256 commitment for each of those roots' available claims. An inventory commitment supplies no captured reply to the missing request. The corresponding observed dispatch, delivery or failure, and the policy's subsequently reached or skipped routes still need their own evidence and attributable charges. The fixture's archived 24 frozen-arm units remain as submitted in the historical dossier. The isolated replay made no new physical registry contacts and supplies no adjusted full-arm budget.

The composite scorer admitted 33 supported launches, consisting of 12 modern and 21 frozen-directory starts. It retained 12 comparator attestations under synthetic keys and three opaque frozen rows. The CLI exited 1 with zero H1 comparisons and all 99 primary profiles inconclusive. All 98 originally confirmed attempts and all 48 independent H2 effect rows remained identical. The study still needs an actual operator and observed isolation for the independent comparator, complete authenticated transport and charge records, and fresh protected assignments. [Machine-readable review](first.json) · [Per-process evidence](receipts.tar.gz)

## Exact replay

Use Python 3.12.4, cryptography 48.0.0 and the signed frozen arm64 executable reconstructed as described above. Run from a clean `1b4ec9f` source archive with the developer's comparator replay available. The [check log](checks.log) records all invocations, tag verification, exit codes and SHA-256 checks. The additional replay matched across the exact debug and release scorers apart from invocation paths. The unchanged inputs come from the developer replay's `signed-fixture-declarations/` directory. The new receipt archive retains the full phase transcripts, exact command, changed synthetic source and joint files, scores and both process streams.

```sh
timeout 50 python3 -B "$independent_checkout/docs/research/evidence/independent/stage1-frozen-baseline-startup/replay_baselines.py" \
  "$locked_joint_scorer" "$signed_frozen_r21" "$pinned_projection" \
  "$comparator_replay/signed-fixture-declarations" "$review_output"
```

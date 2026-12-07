# Independent synthetic contract audit

Development evidence only. This audit ran the existing R2.1 mechanism and H3 accounting code against synthetic records. It preserves the scored holdouts, preregistered empirical thresholds and live-study gates. [Detailed test transcript](synthetic-audit/verification.log)

| Scope | Synthetic check | Result and limit |
| --- | --- | --- |
| H1 | Pair each observable subset of one to four authorized schedule routes with two outcomes differing only at an omitted route. Check both governing decisions through the existing schedule resolver. | All 49 pairs had an identical observable transcript and different correct sources. A policy with no trusted completeness evidence cannot guarantee the same source decisions while omitting one of these potentially governing routes. |
| H2 | Cross four grant dispositions, four read-back conditions and two executor claim conditions. Check all four arms separately on each of the 32 cases. | All 128 arm traces matched the expected admissions, modeled effect and confirmation. A separate exact-binding but dishonest-issuer witness produced a wrong source that the independent read-back correctly attributed. |
| M2 | Rerun the prior local SQLite and signed receipt tests. | Local authority, one-start persistence, restart, offline and revocation behavior remain reproducible under the fixture assumptions. Device enrollment and independent read-back remain live endpoints. |
| H3 | Vary workload size, one missing proof per staffed episode, additional known overhead and missing overhead. Compute all arm summaries through the allocation and report implementation. | The four new tests reproduce the conditional thresholds, adverse cases and uncertainty. The feasibility entry point rejects all inputs tagged as development fixtures. The evidence steward authenticates the provenance of records submitted as independently observed. |

## H1 bound when coverage is unavailable

The two traces contain the same route IDs, scopes, reachability, current local receipt and previously queried replies. In one world, the local day remains valid. In the other, a reachable route the policy did not query holds a newer effective revision and changes the correct day. Either possible response can be placed at each omitted route. The 49 exhaustive test pairs over the tested route counts check the witness construction and the resolver. The argument also applies to adaptive order on the unchanged-response path. At any early stop on that path, an indistinguishable world can differ at a remaining route.

For the fixed 12-case budget profile with no trusted coverage and each potentially governing route reachable, the sum of required schedule dispatches is 26. A reduction of at least 30% from 26 allows at most 18 units. The conditional zero-loss requirement and the dispatch target therefore cannot both hold in this no-proof model. Prospectively verified evidence that constrains the remaining routes can change this bound. The draft route-first design and its available-proof conditions can be tested separately.

## H3 modeled workload

Each synthetic run has six matched triples and the same assigned workload size for all three arms. The staffed episode pays 12 active setup minutes and two active minutes per case. History-matched dispatch pays four minutes per case and current-context dispatch pays six. Fully loaded costs are 100 minor units per active minute, 25 per case for usage and 200 per episode for qualification in all three arms, plus 300 in staffed setup overhead. One additional minute of passive waiting is recorded and excluded from active time. No model rates here are estimates of real labor.

The workload sweep covers one through 24 cases per episode. The conditional minutes and cost criteria first hold jointly at ten cases. At ten cases, staffed time is 3.2 minutes per case versus 4.0 and 6.0, and cost is 395 minor units per case versus 445 and 645. A known additional 600 units per staffed episode raises its cost to 455 per case and fails the history-matched cost comparison. An unresolved 600-unit upper bound yields 395 to 455 and crosses the same comparison. A missing verification per staffed episode is retained in its denominator. The five-percentage-point quality margin first holds at 20 assigned cases per episode for this loss pattern.

These inequalities compare deterministic fixture totals and finite missing-cost bounds. The preregistered real-work study requires actual episodes, uncertainty, confidence bounds and independent measurement. The model controls the rates and the outcome-generating assumptions; passing its tests establishes accounting and conditional behavior under those assumptions.

The [H3 sensitivity figure](../../../output/figures/AgentCottage-H3-Synthetic.png) is rendered from [26 test output rows](synthetic-audit/profile.tsv). The [figure manifest](../../../output/figures/AgentCottage-H3-Synthetic.json) pins the data and image bytes. Run from the repository root with Matplotlib 3.10.8. Compare the extracted `H3_WORKLOAD` and `H3_COST` rows against the tracked profile before rendering and retain the [test transcript](synthetic-audit/h3-profile.log).

```sh
audit_log=$(mktemp)
cargo test --locked --offline --manifest-path docs/research/h3-feasibility/Cargo.toml \
  --lib synthetic_staffing -- --nocapture --test-threads=1 > "$audit_log" 2>&1
awk 'match($0, /H3_(WORKLOAD|COST)\t/) { print substr($0, RSTART) }' \
  "$audit_log" > "$audit_log.tsv"
cmp "$audit_log.tsv" docs/research/development/synthetic-audit/profile.tsv
python3 docs/research/development/synthetic-audit/render_h3.py output/figures/AgentCottage-H3-Synthetic.png
```

Independent review of code and evidence at `5905295157f83b18d205b9f451787bd84a1b15bb` reproduced all 44 Rust tests, the profile rows and the rendered figure. Orca review record `msg_e38c1f8d2ba2` includes the original scope and reproduction findings. The replay instructions and provenance wording above reflect that review.

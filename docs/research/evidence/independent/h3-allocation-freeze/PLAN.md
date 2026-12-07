# H3 feasibility allocation and freeze boundary

Development-only exact-head review of the documented [`allocate` and `verify-plan` contract](../../../H3-FEASIBILITY-INPUT.md) and its implementation at `aee851c8e3a3714a056a48d5325200a960f596fc`, H3 crate tree `f8302431b3fece456e556f51b4af8511df66f835`. Use a clean locked offline build. The test compares only assignment structures and uses neither the observations CLI nor any actual roster or outcomes.

Freeze the synthetic fixture, reference outputs and independent check before invoking the candidate. The 18 stable synthetic operator aliases are `development-op-<block suffix>-<a,b,c>`. Each of six blocks has one common acceptable case at deadline 1900, window 1000–2000, one synthetic history, three bounded episodes and one case per arm. All names, clock ticks, cost limits and references are fabricated. Input order changes do not change the named operator-to-arm mapping. The literal [oracle](oracle.json) gives each sorted mapping and accepted draw. Block 5 exercises rejection of the first byte and uses counter 1. Invoke the real binary across the six operator orders per block and retain all 36 invocations.

For the prospective receipt check, the synthetic preallocation roster is the candidate plan with only per-episode `arm` and derived delivery-to-arm `history`, `assignment_seed`, `seed_sha256` and `assignment_commitment_ref` removed. Preserve block, episode and case order. Compare the literal canonical JSON SHA-256 against the separately pinned roster snapshot. Bind the seed through its independently recorded digest of 32 raw bytes. Model the two retained preallocation pins as trusted inputs in this review. This shows the join needed by the existing protocol's pre-seed roster and seed commitments. It supplies no signed or timestamped role or consent evidence and does not establish that an actual actor committed the files in order.

| Control | Frozen structural CLI expectation | Frozen separate receipt check |
| --- | --- | --- |
| Complete agreed plan | Exit 0, 6 blocks and 18 episodes | Matches both pinned inputs |
| Five-block version, separately pinned structure | Exit 0, 5 blocks and 15 episodes, minimum reported as 6 | Roster differs and minimum is unmet |
| Renamed last block with arms recomputed from the same seed | Exit 0 | Roster differs |
| Recomputed plan with reverse seed | Exit 0 | Seed differs |
| Original plan with one arm altered without recomputing its binding | Exit 2, no score stdout | Never admits structural plan |
| Complete plan with changed seed pin passed to `allocate` | Exit 2, no stdout | Never allocates |
| Renamed plan with original file digest reused | Exit 2, no stdout | Never admits structural plan |

The grouping, scope and existing six-triple threshold stay fixed. Genuine role, consent, timing, evidence custody and independent field measurement remain separate from each check. No real feasibility or confirmation endpoint is exercised.

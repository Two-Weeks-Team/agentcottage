# H3 feasibility assignment and measurement intake

This tool prepares the separate feasibility cohort specified in the [preregistration](PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work) and [scope amendment](PREREGISTRATION-V2.1.md#h3-scope-binding-and-review-dispositions). It validates frozen assignments and produces descriptive summaries from independently attested work episodes. Confirmation, power and coverage validation, and an H3 verdict require later gates.

## Custody and commands

1. The independent coordinator freezes the eligible matched triples, pseudonymized operator IDs, block IDs, case sequence, horizon, deadlines and rubric before drawing the seed. The coordinator records the external roster commitment, consent and scope evidence, common qualification and currency/rate allocation rules. The authorized common history has one frozen digest, scope, cutoff and delivery reference.
2. The coordinator draws a 32-byte independent seed, retains its exact bytes and freezes their SHA-256 before allocation. The seed file consumed by the tool contains its lowercase hexadecimal representation. Allocation sorts the three operator IDs lexically, hashes the domain bytes `agentcottage-h3-matched-allocation-v1\0`, then the 32 raw seed bytes, a 32-bit big-endian counter starting at zero, and the block ID bytes. The first digest byte below 252, reduced modulo six, selects a permutation. Use the permutation order induced by staffed first, history-matched second and current-context third. If the first byte is 252 or higher, increment the counter and try again. The tool maps assignments back to the supplied operator order. Use `allocate` only in the private coordinator workflow. Retain the manifest and externally commit its exact bytes before episodes open. Keep the seed and label mapping from the evaluator until the authorized unblinding.
3. After feasibility enrollment closes, the blinded evaluator and independent recording steward preserve their actual source records, timestamped case proof, program and labor costs and incidents in the existing authorized location. The steward links the normalized observation file to the exact assignment SHA-256, records the authorized unblinding receipt, and attests the observation file digest. Keep source records with the steward and use pseudonyms in the normalized file.

```sh
manifest=docs/research/h3-feasibility/Cargo.toml
cargo run --locked --offline --manifest-path "$manifest" -- allocate SEED_FILE RAW_SEED_SHA256 BLOCK OP1 OP2 OP3
cargo run --locked --offline --manifest-path "$manifest" -- verify-plan PLAN.json PLAN_SHA256
cargo run --locked --offline --manifest-path "$manifest" -- describe PLAN.json PLAN_SHA256 OBSERVATIONS.json OBSERVATIONS_SHA256
```

The digest arguments for `verify-plan` and `describe` come from the independent frozen records. The tool compares raw file bytes, checks assignments against the seed, and checks links among the supplied records. The steward authenticates the freeze, enrollment, evidence references and independent measurement. A string marking a record as independently observed cannot establish those facts. Keep detailed stdout in the steward's approved private storage. It contains pseudonymous episode IDs, arm labels, individual outcomes and costs. Share aggregates only within a separately authorized disclosure scope.

## Private assignment file

Use schema `agentcottage.h3.feasibility-plan.v1`. IDs are stable pseudonyms. String references identify protected external records. Times use integer Unix milliseconds, except the common history cutoff, which uses Unix seconds.

| Record | Exact fields |
| --- | --- |
| Plan | `schema`, `cohort_id`, `assignment_seed`, `seed_sha256`, `coordinator_id`, `roster_commitment_ref`, `assignment_commitment_ref`, `rules_ref`, `cost_basis_ref`, `currency`, `common_history`, `blocks`. |
| History | `snapshot_sha256`, `scope_ref`, `cutoff_unix`, `delivery_ref`. The staffed and history-matched arms get identical bindings. The current-context arm uses `history: null` and its own case context under the frozen rules. |
| Matched block | `id`, `match_ref`, `window_start_unix_ms`, `window_end_unix_ms`, `cases`, `episodes`. `match_ref` records schedule, route and experience matching. There are three distinct episodes and one ordered case-slot list for all three. |
| Case slot | `slot`, `expected`, `deadline_unix_ms`. Expected dispositions are `acceptable`, `held` or `refused`. A held or refused disposition is used only when that response is required by the frozen rubric. |
| Assigned episode | `id`, `operator_id`, `consent_ref`, `authority_ref`, `qualification_ref`, `arm`, `history`, `active_bound_ms`, `cost_bound_minor`. Arms are `staffed`, `history_matched` and `current_context`. Use one episode per operator. The finite nonnegative cost bound is in the frozen currency's minor units, and the active bound is a positive allocation of person-time. |

## Private observation file

The independent steward can use the [blinded evaluation exchange](development/h3-blinded-review/README.md)
to prepare redacted artifacts, bind the evaluator's return to the exact
queue and recover the original episode and slot privately. Enrollment,
redaction, clock and proof authentication remain the steward's responsibility.

Use schema `agentcottage.h3.feasibility-observations.v1` with `cohort_id`, `assignment_sha256`, `evidence_kind`, `unblinding_ref`, optional `isolation_ref` and `evaluator_agreement_ref`, and `episodes`. The analysis command admits `independently_observed` and refuses `development_fixture`. Complete blank references before treating isolation or evaluator agreement as recorded. The independent coordinator and enrolled operators cannot count as blinded evaluators.

| Record | Exact fields |
| --- | --- |
| Measured episode | `episode_id`, `status` (`completed` or `stopped`), `stop`, `measurement_ref`, `ledger_ref`, `evaluator_id`, `evaluation_ref`, `events`, `missing_active_upper_ms`, `charges`, `quota_usage`, `missing_cost_upper_minor`, `cases`, `incidents`. |
| Stop | An episode marked stopped or containing a mandatory-stop incident needs a `stop` record with `effective_unix_ms` and `evidence_ref`. The independent steward verifies the earliest applicable cutoff from the stop or incident records. Use `stop: null` for a completed episode without a stop cutoff. If work continued despite a mandatory stop, preserve its recorded status and the required cutoff. |
| Time event | `actor_id`, `category`, `start_unix_ms`, `end_unix_ms`, `evidence_ref`. Categories are `setup`, `assignment`, `oversight`, `review`, `intervention`, `manual_recovery`, `reconciliation` and `passive_wait`. Resolve overlapping active intervals for the same person before export, across episodes as well as within one episode. Retain eligible setup and follow-up outside the work window as attributed events. |
| Cost allocation and quota | Each charge has a cohort-unique normalized `allocation_id`, `category`, `minor_units` and `evidence_ref`. Categories are `labor`, `billed_usage`, `setup_overhead`, `qualification`, `fixed_overhead`, `remediation` and `reconciliation`. The steward reconciles amounts and shared-cost splits against the source ledger and frozen rates before attesting them. Distinct IDs alone cannot establish complete billing or a correct split. Quota entries have `unit`, `quantity` and `evidence_ref` and are reported separately. |
| Case outcome | `slot`, `outcome`, `completion_unix_ms` and `proof_ref`. Outcomes also permit `failed` or `unfinished`. Credit requires matching the frozen disposition, a completion time inside the scheduled case window and strictly before any applicable stop, and independent verification evidence. Missing time or proof receives no quality credit. |
| Incident | `kind`, `evidence_ref`, `unresolved`. Kinds are `authority`, `safety`, `isolation`, `unknown_charging`, `window_expired` and `other`. The evidence reference retains event time, affected scope, stop and remediation records. |

The report counts every planned slot. A missing or stopped episode retains its assigned denominator. Missing verification receives zero quality credit. Unobserved minutes and cost contribute their admissible upper bounds, with zero incremental time or cost on the optimistic side. Entirely missing episodes use the full frozen envelope for the upper side. When the steward reports an empty episode list, the result has scope `assignment_bounds_no_observed_episodes` and no calibration moments. The frozen assignment and steward's records are still required. Attributed recovery time and incurred charges remain included for stopped episodes. Measurements or missingness bounds above the frozen envelope are retained and flagged for review. Passive wait time is separate from active person-minutes. Incidents and critical-stop discrepancies are reported without excluding the affected episodes. The cost and time means use the whole assigned-case denominator within each arm.

Calibration moments use one row per block with observed episodes and exact active time and cost in all three arms. The output includes means, sample covariance and descriptive standardized skewness for those per-case endpoints. The report retains every incomplete block and its uncertainty in the per-block rows and full assignment totals. These moments can support calibration after an adequate real feasibility run. The signed confirmatory method and its required coverage and joint-power analyses remain separate gates.

## Development checks

Run `cargo test --locked --offline --manifest-path docs/research/h3-feasibility/Cargo.toml`. The tests use local structure and arithmetic fixtures. They cannot enter the measured report as feasibility episodes. [Verification log](evidence/h3-intake/verification.log)

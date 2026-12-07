# AgentCottage prospective preregistration v2.1

2026-12-07 · Candidate 0.2.1 · Manifest `agentcottage-r21-v1`

This amendment follows the [first R2 sealed result](R2-FIRST-RESULT.md). Its author has seen the sanitized aggregate and review following the first score. R2 inputs, labels and traces remain in custody and are ineligible for this study. The [signed v2.0 protocol](PREREGISTRATION-V2.md) and its native and real-work procedures still govern except for the explicit changes below. Freeze this amendment before the independent custodian authors or accesses a fresh validation set. Freeze the Rust executable, source/scoring manifest and build before the custodian opens its new set. Preserve PR #2 and PR #3 and all original R2 outcomes and hashes.

## Current coverage check

Local closure is an untrusted assertion about a current schedule receipt. A new selective arm may skip contacting schedule routes only after a separate, grant-checked registry dispatch returns a current coverage attestation. The fixture adapter supplies the authenticated issuer as a modeled precondition. An attestation must bind the current tick, case ID, local receipt revision and day, and the complete set of eligible schedule route IDs. It asserts that eligible schedule evidence has no newer governing revision and no conflicting value at the local revision. The custodian independently checks that semantic assertion against its sources before sealing. A false local claim, missing registry reply, stale attestation, wrong binding or unavailable registry leads to ordinary inquiry. A relevant advisory route overrides closure only when it is both currently granted and reachable. In that case selective asks relevant advisory and schedule routes, without consulting the registry. Both arms have the same initial receipt, directory and grants. The schedule-only broadcast arm asks all eligible schedule routes once and does not consult the registry. All H2 schedule arms retain those same contacts. Each peer dispatch or registry lookup consumes one unit, including silence and failed proof. This experiment assumes the directory and registry provenance are supplied and measures neither how to build them nor their live reliability or cost. Report registry and peer queries separately as well as total units.

## Fresh paired holdout and H1 components

Keep the 32-case stratification and fault coverage from v2.0, with distinct new roots and no reuse of tasks, inputs or labels. Freeze exact counts of eligible schedule routes in the budget subset as multisets under the case grants and reachability.

| Budget stratum | Eligible schedule routes across the four cases |
| --- | --- |
| Ordinary | 1, 1, 2, 2 |
| Complete closure | 3, 3, 4, 4 |
| Stale/conflicting | 1, 1, 2, 2 |

All budget cases lack an eligible relevant advisory route. Only the complete-closure cases claim local closure. The complete-closure stratum represents ordinary successful coverage with one availability challenge. Three cases have a valid registry reply. One independently selected case may have valid proof or a missing reply according to the custodian's pre-sealed fair-coin draw. Record the assignment, draw receipt and proof availability before opening. The registry route is granted in all four complete-closure cases. The design yields 26 schedule-broadcast dispatch units in the 12-case budget subset. Report both the realized availability and how many dispatch units were attributable to the ordinary comparator, skips and failed registry lookup. Case eligibility and budget membership stay fixed after assignment.

| H1 component | Cases and frozen decision |
| --- | --- |
| Contact budget | Compare total dispatch units on the 12-case budget subset, including registry cost. Require at least 30% fewer dispatch units, 12/12 selective source exact matches and no selective source loss. Zero budget baseline leaves the endpoint inconclusive. Scope the result to this route mix and registry availability. |
| False-closure robustness | Four independently verified false local claims, with newer governing evidence reachable on schedule routes and no valid coverage reply. Require selective source exactness 4/4, no lost broadcast matches and no unauthorized dispatch. Report observations and the source disposition separately. Requests in these probes do not enter the budget comparison. |
| Relevant-advisory counterexamples | Four independently verified cases where explicitly permitted relevant advisory information changes the source truth. At least one additional advisory route is relevant but unreachable in one witness, with no information access counted for it. Report selective exact matches, gains, loses and correct attribution of any wrong-day effects. These probes do not enter the budget comparison. |

Report the budget and robustness verdicts separately, including all assigned outcomes, and require both gates to support the revised H1 claim. Keep the original closure-trusting R2 verdict as history. This holdout still exercises independent wrong-day attribution from comparator choices. Labels and attribution stay independent of the readiness of the contact-reduction mechanism.

## H2 scoring correction

Compare `schedule_broadcast` with `unversioned_source` for source correctness and with `executor_claim` for confirmation correctness. Count an incorrect confirmation per case as any exact confirmation disagreement with the independent effect oracle, including missed and unsupported confirmations. A malformed wrong positive can trigger both diagnostic reasons and contributes once to this aggregate. Require strictly fewer incorrect confirmations for schedule broadcast than executor claim. The full-policy arms are `selective` and `schedule_broadcast`. Each must have exact attribution on 32/32 cases, including correctly withholding where proof is absent. Preserve 32/32 grant accuracy and the zero unauthorized start/effect gate in all four arms. Report per-arm IDs for source errors in both full-policy arms and counts of starts and mutations on source holds or abstentions, separately from action grant violations. The custodian independently confirms governing truth and structured first-score custody as in v2.0.

## H3 scope binding and review dispositions

For future H3 assignment, treat company-wide knowledge, project history, episode artifacts and agent-local memory as different access scopes. Freeze and allowlist the company and project inputs that enter the common snapshot. Give the staffed and history-matched on-demand arms the identical authorized snapshot at the same delivery point. Prevent episode artifacts and feedback from crossing operators. Keep each operator's agent-local memory and Soul isolated and match the baseline configuration where the study holds it constant. A Soul edit does not change capability authorization. All H3 enrollment, measurement and spending gates remain in force.

| Exact-head review concern | Prospective disposition |
| --- | --- |
| Important: H1 structured to fail and route mix unbounded | Require independently attested coverage for skips and prespecify route counts and registry cost in the budget subset. Give false closure its own robustness gate. |
| Important: H2 ignored missed confirmations | Gate on all exact confirmation errors. Require a developer probe in which the executor misses a confirmation without supplying an unsupported positive. |
| Ambiguous full policy | Name and gate selective and schedule broadcast for attribution. |
| Unreachable advisory override | Require grant and reachability, with a developer witness where valid closure survives an unreachable advisory route. |
| Starts on source holds absent | Report hold/abstention starts and effects by arm. |
| Versioned counterexample IDs missing | Emit both versioned arms' source-error IDs in the H2 summary. |
| Incomplete schema documentation | Supply the complete JSON field, enum and stratum contract to custody before the seal. |
| H3 memory and Soul commitment after original freeze | This amendment makes those commitments prospective. |
| Timestamp and signing trust | Retain authenticated server responses with timestamp headers, project-key fingerprint, and independent observation of both frozen refs. Record GitHub's key verification separately. |
| Semantic witness coverage delegated | Keep the reference oracle and witness semantics independently authored and checked by the custodian. The scorer validates ID sets, reported transport, stratum counts, route mix and fault inventory. |

Retain failed probes, first outcomes and duplicate build checks. Any further amendment after opening requires a fresh untouched set for confirmation. No native or human outcome can be inferred from the fixture.

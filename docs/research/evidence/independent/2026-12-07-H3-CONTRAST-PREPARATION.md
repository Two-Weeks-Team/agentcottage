# H3 paired contrast preparation checkpoint

2026-12-07 · Development evidence only · Stage 5 live-study gate remains open.

The exact candidate is `4bca61c1503f87e24d6cb08c22c6dc27e9d5f284` and the owner evidence head is `d0ce9b05248de426f832662284ae4e2b1d0e28bc`, recorded in the existing checkout at `/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation`. The evidence register at `docs/research/development/h3-contrasts/SHA256SUMS` resolved at that head with 12 matching digests. The owner transcript records a clean locked-offline archive run of 56 Rust tests, broken down as 18 R2, 18 M2 rehearsal and 20 H3. The independent-validation lane replayed all five targeted H3 calibration-input tests and exactly reproduced both rare-cost rows. [Focused replay and source hashes](h3-4bca61c/verification.json) · [Machine-readable rows](h3-4bca61c/rare-cost-profile.tsv)

`prepare-contrasts PLAN PLAN_SHA256 OBSERVATIONS OBSERVATIONS_SHA256` uses the existing hash-checked intake. Its detailed output stays with the authorized steward. It retains all-assigned matched-block arm totals and common assigned counts per triple, allowing the later analyst to account for unequal workload weights across blocks. It also preserves active time and cost bounds, independent quality credit, zero-control flags, stopped or missing episodes, and authority or safety incidents. The command prepares analysis inputs and leaves the effect verdict pending. The recorded probe rejected an assignment hash mismatch with exit 2 and empty standard output.

| Stress witness | Development result |
| --- | --- |
| Rare recovery cost, boundary-null mean exactly zero | One-sided nominal t falsely accepted the cost margin in **9,062/10,000** at 12 blocks and **6,144/10,000** at 60 blocks. The assumed spike probability is 1/128, and `(127/128)^n` is a theoretical lower bound on the population false-positive rate under the stress distribution. The simulation fractions are finite realizations. Neither characterizes the real cohort. |
| Mixed time or cost bounds | All-low and all-high endpoint substitutions can both imply acceptance while a mixed corner defeats it. The development enclosure covered all 4,096 endpoint corners of the frozen 12-block example. Its coverage in the real H3 study and the final inference method remain open. |
| Unequal block workloads | Averages of block-level per-case contrasts and the pooled per-case contrast can differ in sign. Retain the assigned totals and block sizes until the intended estimator is reviewed and frozen. |

The coverage stress figure separates the two replayed false-positive counts from the conditional endpoint arithmetic. Its mixed endpoint upper bound is +0.59, while the two uniform corners are −25 and −1. This lane visually checked the figure against the source and reproduced its PNG byte-for-byte. [Figure](h3-4bca61c/AgentCottage-H3-Coverage-Stress.png) · [Figure manifest and renderer provenance](h3-4bca61c/figure-manifest.json)

The focused command below used the exact candidate from a fresh archive, Rust and Cargo 1.95.0, a separate temporary target directory, and a 60-second cap. It exited 0. The Rust test harness prefixed the first output row with the test name. The replay log records the initial extraction mismatch and the matching tagged fragments.

```sh
cargo test --locked --offline --manifest-path docs/research/h3-feasibility/Cargo.toml \
  calibration_inputs -- --nocapture --test-threads=1
```

The read-only live check at 12:52 UTC is retained in the owner evidence head. `orca worktree ps --environment MacMiniHome --limit 100 --json`, `orca agent list --environment MacMiniHome --json`, and `orca worktree show --environment MacMiniHome --worktree identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0 --json` each exited 0. The isolated pilot remained at kickoff `1460755873575c1ef73734065f27cad6402078ad` with zero attached agents and zero match in the relevant actor listing. `gh issue list --repo Two-Weeks-Team/agentcottage --state all --limit 100 --json number,title,state,labels` exited 0 with an empty list. The tracked research-path search for roster or consent evidence exited 1 without matches. These observations are scoped to those sources and that time.

The approved real feasibility pilot still needs six independent matched triples, consented qualified actors, independent evaluation and verifiable elapsed and active time, fully loaded cost, quality and safety records. The pilot must calibrate plausible tails and missingness for coverage and joint power. Confirmatory enrollment, a privately anchored frozen analysis and the later real outcome are open. These scope conditions are separate from the H1 exact-head review. [Live prerequisites](../../2026-12-07-LIVE-GATE-CHECKPOINT.md#inputs-that-allow-resumption) · [H3 preregistration](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work)

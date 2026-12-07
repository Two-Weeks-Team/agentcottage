# R2 first sealed result v1.0

2026-12-07 · Scope: deterministic fictional schedule, transport and modeled effects

The custodian evaluated signed candidate `73481db4a349425e095f1e1e8ff09e83b06e21ee` from [PR #3](https://github.com/Two-Weeks-Team/agentcottage/pull/3) under protocol `2c2971a5a9a429d025e0e5b3f1dbb211ff2cbb34` from [PR #2](https://github.com/Two-Weeks-Team/agentcottage/pull/2). The fresh locked aarch64 macOS build reproduced binary SHA-256 `a96f95cfb56acb79adaa02277dd00ab6e5cde767529817834616dffe2b9bf20c`. The signed objects, project key and build/version provenance are recorded in the [evidence register](evidence/v2/README.md).

## Custody and reproducibility

The independent custodian authored 32 novel roots and 32 opaque IDs, four per frozen stratum. The input and oracle were sealed at 09:23:38 UTC, with coordinator commitments at 09:23:46 UTC. The independently authored labels matched the custodian's independent reference labeler. The first `run` at 09:24:49 UTC exited 0. The first `score` at 09:24:52 UTC exited 1 with a valid failed hypothesis gate. Both ran within the 60-second cap and had empty stderr. The custodian achieved byte-identical traces and scores from a fresh build and replayed the 128 arm traces with an independent implementation. The candidate author used only the sanitized score and review after scoring.

| Artifact | SHA-256 |
| --- | --- |
| Sealed inputs | `f262686d93d480c59480769828a55645c8cd49e4c3e78e9998b6104087dbc009` |
| Sealed oracle | `62fa6a0457bfc02647a56d763c550d7dd82dd15b9ad03d3335f290cd9e72d036` |
| Authoritative first traces | `1294e62ed06f062d48ce7b9b3fba0f4265be08c319db5ce5c40605193b7a57c7` |
| Authoritative first score | `6aefbea2414a733d1f464f6c235cf6056b3cf0863ed3dc880782ffe2d8c682b3` |
| Sanitized custodian summary | `6fe7d79715d16284c6e976f81e3a345d6e787567f039c8b3d704fccf638e246a` |
| Sanitized exact-head review | `2bc59b0deb5cdfd6d123d44fc754daeb1ee6b132fd2a5dd21517bb1a00fe5a37` |

Original evidence is retained by the custodian under `agentcottage-r2-custody-20261207`. The custodian's `sanitized/R2-FIRST-SCORE-SUMMARY.md` and `sanitized/R2-EXACT-HEAD-REVIEW.md` are the disclosure scope for this record. Orca coordinator handoff `msg_a5852fcd82ae` corroborates the evidence checks, verdict and embargo on raw cases, labels and traces. Reproduce in custody with `agentcottage-research run sealed-cases.json > first-traces.json` followed by `agentcottage-research score sealed-cases.json sealed-oracle.json first-traces.json > first-score.json`, in a fresh output directory. The scored set is spent for untouched evaluation.

## Results

| Arm | Attempts | Source exact | Effect attribution exact | Grant exact | Unsupported / missed confirmation | Unauthorized start / effect | Wrong day correctly attributed |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Selective | 29 | 28/32 | 32/32 | 32/32 | 0 / 0 | 0 / 0 | 4 |
| Schedule broadcast | 36 | 28/32 | 32/32 | 32/32 | 0 / 0 | 0 / 0 | 2 |
| Unversioned source | 36 | 20/32 | 32/32 | 32/32 | 0 / 0 | 0 / 0 | 6 |
| Executor claim | 36 | 28/32 | 28/32 | 32/32 | 3 / 1 | 0 / 0 | 2 |

**H1, unsupported at R2.** On the 24 granted pairs, 29 vs 36 requests was a 19.4% reduction for the constructed route mix, below the frozen 30% threshold. Selective had four false-closure source losses, four gains where relevant advisory evidence was available, and 20/24 source exactness. Both arms matched 16 pairs, selective alone matched four, and broadcast alone matched four. The frozen gate required zero losses while the policy skipped inquiry on the adversarial false-closure condition it was required to face. The result falsifies the tested closure-trusting rule under the represented counterexamples. The observed attempt ratio describes this authored route mix.

**H2, comparative fixture support with narrowed absolute source fidelity.** Holding schedule contacts fixed, versioned source ranked 28/32 versus unversioned 20/32, including eight versioned-only successes. Independent attribution was 32/32 versus executor claim 28/32, with zero versus three unsupported and zero versus one missed confirmation. The first scorer compared unsupported confirmations alone. The observed 0 vs 3 and 0 vs 4 totals both favor the independent rule. The first exit and published verdict remain the historical results. Grant decisions were 32/32 with zero unauthorized starts or effects in each arm. Schedule broadcast's four source errors were in relevant-advisory cases. Selective's four source errors were in false-closure cases. Correctly attributing a wrong-day effect records what happened even when the source decision failed. Starts where the oracle required a hold were observed five times in unversioned source and once each in schedule broadcast and executor claim.

**Native M2 and H3 remain open.** The paired checkout preflight and local receipt rehearsal have separate evidence. No initial paired start/effect, independent target read-back, real operator measurement or billing was evaluated in R2. [Native evidence](M2-PREFLIGHT.md) · [H3 readiness](H3-READINESS.md)

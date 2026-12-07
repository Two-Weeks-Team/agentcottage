# Selective Inquiry and Independent Effect Verification in AgentCottage

*AgentCottage research project · Research manuscript v1.0 · 7 December 2026*

## Abstract

An agent coordinator can save requests by trusting a local record, but it may then miss a newer instruction. A coordinator can also confirm an action that faithfully executed the wrong instruction. We evaluate these failure modes separately in two preregistered, independently authored and sealed deterministic studies with 32 cases each. In R2, selective inquiry used 29 requests versus 36 for a schedule-only broadcast control across 24 granted cases. Four false-closure cases caused source losses. In a fresh R2.1 set, selective inquiry required a current coverage attestation before skipping eligible schedule routes. It resolved all 12 budget cases correctly without source losses and passed all four false-closure probes, but used 19 dispatch units versus 26, a 26.9% reduction against a prespecified 30% target. One prespecified missing attestation determined the budget verdict under the constructed route mix. On identical schedule contacts, versioned source resolution matched 28 of 32 cases versus 18 for the unversioned control. Independent effect confirmation produced zero errors versus four for the executor-claim control. All four policies matched all action-grant decisions in that set. Independent rebuild and replay reproduced the authoritative outputs byte for byte. The results characterize a deterministic coordination mechanism. The paired-Mac effect and a preregistered real-work study of standing appointments remain unobserved.

**Keywords.** Agent coordination, selective inquiry, evidence provenance, effect attribution, preregistration, reproducibility.

## 1. Introduction

Consider an agent asked to update a project document to the current release day. A local record suggests that Monday is still valid. A schedule peer holds a later approved revision specifying Tuesday, and an authorized advisory source may add relevant context. The agent must decide whom to ask, which day to select and whether it may write the document. Afterwards it must establish which day, if any, was written. A correct read-back of a Monday edit can establish the effect while the Monday decision remains wrong. If authorization is stale, the sensible outcome can be a refusal before any inquiry or write.

AgentCottage is a prototype coordinator for bounded work across agents and devices. Its workflow records the source decision, permission to act and observed effect as separate claims. Its research program asks three questions. H1 asks whether selective inquiry reduces contacts by at least 30% while preserving the preregistered source-quality requirements. H2 asks whether versioned source resolution and independent effect confirmation improve their respective outcomes under the same schedule contacts, with hard action grants held constant. H3 asks whether a standing assignment reduces active intervention time compared with on-demand routing while meeting prespecified cost and quality bounds. This paper reports the two completed sealed experiments for H1 and H2 and describes the evidence still required for the paired-Mac run and H3. [4, 5, 6, 7, 8, 9]

AutoGen illustrates how multiple conversational agents can coordinate human input and tools [1]. The present study fixes the agent-facing policy and evaluates the decision and effect boundaries on authored scenarios. W3C PROV-DM distinguishes entities, activities and responsible agents [2]. Here, versioned source records and independent observation records play different evidentiary roles. The end-to-end argument places some correctness checks at the application endpoints, including delivery acknowledgement and duplicate suppression [3]. For AgentCottage, the relevant endpoint is the scoped resource state. A message from a transport and an observer's direct reading of that resource therefore have different meanings.

## 2. Coordination model

Each case specifies an evaluation tick, a target, an initial local schedule receipt, reachable routes, admissible source types and an action grant. The source resolver sees local evidence and those replies returned by authorized dispatches. The versioned resolver filters evidence by governing ownership, admissible scope and effective interval, then selects the highest effective revision. It holds when the governing top revision disagrees or the available governing evidence is stale, and abstains in the absence of applicable evidence. The unversioned control chooses the last available schedule receipt in the declared order, with the local receipt considered first. Ownership, revision priority and effective interval are absent from this choice rule. [4, 6]

For a granted selection, the simulator initializes a separate target for each arm and applies the day selected by that arm. It records the start, actual target and applied day, executor claim, observer reading and final confirmation separately. Declared faults can suppress an observation, substitute a wrong target or executor-origin observation, or produce a false executor claim. The independent rule requires admissible evidence of the actual applied effect. Correctly withholding confirmation when adequate proof is missing counts as agreement with the effect oracle. The source oracle separately scores the selected day, correct hold or abstention. The grant oracle separately scores permission. A source hold and an action-grant denial are distinct outcomes. [4, 6]

**Table 1. Policy arms.** The action-grant rule is common to all arms. Only the selective contact rule changes between revisions.

| Arm | Inquiry | Source selection | Confirmation |
| --- | --- | --- | --- |
| Selective | R2 trusts local closure. R2.1 requires a current coverage attestation before skipping and consults eligible advisory routes when relevant. | Versioned | Independent target read-back |
| Schedule broadcast | All eligible schedule routes once per granted action | Versioned | Independent target read-back |
| Unversioned source | Same as schedule broadcast | Last available schedule receipt | Independent target read-back |
| Executor claim | Same as schedule broadcast | Versioned | Executor's report |

The design charges one dispatch unit per request or registry lookup, including unanswered requests. It models transport availability and independent observation explicitly. Units measure traffic under the case profile. Money, wall-clock latency and human effort are separate empirical quantities. [4, 5]

## 3. Experimental method

### 3.1 Case construction and custody

Each sealed experiment contains 32 independently authored scenarios with fresh identifiers. Twenty-four cases have an action grant. They cover ordinary governing evidence, genuinely complete local closure, credible false closure, relevant advisory evidence, stale or conflicting evidence, and transport or observation faults, with four per stratum. Eight cases exercise stale or conflicting action grants, with four per stratum. Every case runs in all four arms with isolated target state. Silent replies, wrong selections, refusals and declared faults remain assigned observations. Invalid manifests, mismatched traces, checksum discrepancies and uncontrolled runtime failures are integrity failures under the protocol. The counts are paired, finite case outcomes under a constructed distribution. [4, 5, 6, 7]

The R0 and R1 material was available during development. R0 checked a locked local ledger fixture. R1 used internally authored cases, assumed truthful closure in its relevant probes and fixed the recorded days in ways that limited wrong-day evaluation. These outcomes motivated the follow-on designs and are kept separate from the two sealed runs. [10]

The protocol and candidate were separately anchored to the private origin before the custodian opened each holdout. The implementer wrote the candidate and its development controls. A separate custodian authored the novel inputs and oracle and sealed them outside the implementer's workspace. Before scoring, the implementer received commitments and an attestation that the set covered the required scenarios. The case-level registry replies remained with the sealed inputs. The authorized aggregate and review were disclosed after first scoring. R2.1 was prospectively amended after review of the R2 aggregates. Its authoring and custody checks found zero overlap with R2 by root, ID, target or content. A sealed holdout remains spent after its first scoring. [4, 5, 6, 7]

### 3.2 Decision rules and prospective amendment

In R2, the contact comparison uses the 24 granted pairs. H1 requires at least 30% fewer requests relative to schedule broadcast, 24/24 selective source matches, zero paired source losses and zero ineligible or duplicate attempts. Trusted local closure allows selective inquiry to skip schedule routes unless explicitly relevant advisory use is granted. The mandatory false-closure witnesses placed newer governing evidence on the schedule routes the policy skipped. For that frozen rule, including those witnesses made the zero-loss requirement structurally unattainable. [4, 6]

R2.1 revised the mechanism and the budget composition prospectively. A local claim of closure alone supplies insufficient proof to skip. When there is a currently granted and reachable relevant advisory route, the policy asks the advisory and schedule routes directly. Otherwise a closure claim requires a grant-checked registry reply that binds the tick, the case, the local revision and day, and the complete eligible schedule route set. Its assertion is that those routes hold neither a governing revision newer than the local receipt nor a conflicting value at that revision. A missing, stale, unauthorized or incorrectly bound reply leads to ordinary inquiry. The model supplies authenticated issuer provenance as a precondition. [5]

The R2.1 budget comparison uses 12 preassigned cases across ordinary, complete-closure, and stale or conflicting strata. Their schedule-route count multisets are (1, 1, 2, 2), (3, 3, 4, 4), and (1, 1, 2, 2), respectively. Each budget case lacks an eligible relevant advisory route. Three of the four closure cases have a valid reply. One independently selected closure case is assigned a valid or missing reply by a prespecified fair coin before sealing. The amended H1 budget gate requires at least 30% fewer units including registry lookups, exact source decisions in all 12 cases and no paired losses. An independent robustness gate requires four exact decisions with no paired losses or unauthorized dispatches in the four false-closure cases. Four relevant-advisory cases are reported separately. [5]

H2 compares schedule broadcast with unversioned source for source correctness and with executor claim for effect confirmation. The original R2 scorer's improvement comparison counted unsupported confirmations alone. The R2.1 amendment compares every case-level exact confirmation disagreement, including unsupported and missed confirmations. It names both selective and schedule broadcast as full-policy arms and requires exact effect attribution in both across all 32 cases. All four arms must match all grant dispositions and have zero unauthorized starts or effects. Every reported percentage and count retains its original evaluation population. [4, 5, 6, 7]

## 4. Results

### 4.1 H1 inquiry and source fidelity

**Table 2. Observed H1 results.** The R2 and R2.1 rows use different prespecified populations and contact accounting. Each compares two policies on the same cases within its own run.

| Evaluation | Selective vs broadcast | Reduction | Selective source exact | Source losses | Combined H1 |
| --- | --- | --- | --- | --- | --- |
| R2, 24 granted pairs | 29 vs 36 requests | 19.4% | 20/24 | 4 | Unsupported |
| R2.1, 12 budget pairs | 19 vs 26 units | 26.9% | 12/12 | 0 | Unsupported |

R2 recorded four losses on the required false-closure witnesses and four gains when relevant advisory evidence could change the decision. Both arms matched on 16 granted cases. The equality of their overall exact counts conceals these opposing failure and gain modes. The required combination of at least 30% savings and zero losses failed. The 19.4% figure is request accounting for this authored route mix. [6]

In R2.1, ordinary and stale or conflicting budget strata cost both arms 12 units in total. The three certified skips cost selective three registry lookups compared with 11 broadcast requests. The fourth closure case drew a missing reply and had three eligible schedule routes. Selective paid one failed lookup followed by three schedule requests and broadcast paid three requests. The result was 15 selective peer dispatches plus four registry lookups, versus 26 broadcast requests. All four false-closure probes passed by falling back when they lacked acceptable current attestations. Selective also correctly resolved four relevant-advisory cases compared with zero for schedule broadcast, gaining four paired matches. An included unreachable advisory route was left unqueried. These latter two groups are outside the 12-case budget denominator. [7]

The budget threshold can be understood exactly for this design. With 26 comparator units, the largest allowable integer count under the 30% target is 18. If all four coverage replies are valid, the fixed mix costs selective 16 units. A missing reply adds either three or four schedule contacts and yields 19 or 20 units. The associated conditional reductions are 38.5%, 26.9% and 23.1%. Only 19 units was observed. The single prespecified draw determined whether a conforming policy crossed this threshold under the fixed mix. Field availability and field savings require representative repeated measurements. [5, 7]

### 4.2 H2 source resolution, confirmation and grants

**Table 3. H2 results by mechanism.** Each exactness count uses 32 cases. The paired source and confirmation contrasts share the schedule contacts within a run. Confirmation error counts include unsupported and missed cases as recorded in the independent result. R2's original scorer gated its improvement using unsupported confirmations alone.

| Metric | R2 | R2.1 |
| --- | --- | --- |
| Source exact, schedule broadcast vs unversioned source | 28/32 vs 20/32 | 28/32 vs 18/32 |
| Selective source exact | 28/32 | 32/32 |
| Attribution exact, schedule broadcast vs executor claim | 32/32 vs 28/32 | 32/32 vs 28/32 |
| Confirmation errors, independent vs executor claim | 0 vs 4 (3 unsupported, 1 missed) | 0 vs 4 (3 unsupported, 1 missed) |
| Grant exact in each arm | 32/32 | 32/32 |
| Unauthorized starts and effects in each arm | 0 | 0 |

The sealed experiments support the two H2 comparisons under the fixture assumptions. In R2.1 the versioned schedule resolver supplied ten paired exact decisions missed by its unversioned control. Both full-policy arms attributed effects exactly on 32/32 cases. Schedule broadcast still made four source errors in relevant-advisory cases, including two wrong-day mutations that were attributed correctly. The corrected scorer also retained starts on source holds: one in schedule broadcast, one in executor claim and five in unversioned source, with corresponding modeled effects. These are source-policy failures. The separate grant metric remained exact in each arm under the common action-grant gate. [6, 7]

## 5. Evidence integrity and reproducibility

The authoritative `run` and `score` invocations exited 0 and 1 for each sealed set. Exit 1 denotes a valid unmet hypothesis gate. The protocol uses exit 2 for invalid input or traces. The custodian retained the first traces and first score, and clean replay reproduced them byte for byte. R2's 128 arm traces were also replayed with a separate implementation. R2.1's independent aggregate recomputation matched the reported results and the separate contact check matched all 64 selective and schedule-broadcast traces. Two independent clean offline R2.1 builds reproduced the candidate binary digest. These checks address repeat execution and scoring of the frozen cases. [4, 6, 7]

**Table 4. Frozen commit identifiers.** These refer to the protocol-only and candidate commits used for scoring. They remain distinct from later result and readiness commits.

| Set | Protocol commit | Candidate commit |
| --- | --- | --- |
| R2 | `2c2971a5a9a429d025e0e5b3f1dbb211ff2cbb34` | `73481db4a349425e095f1e1e8ff09e83b06e21ee` |
| R2.1 | `e94db70814c4d4a7528fbdc2307a815478bdb72f` | `4a54d16c42006f2ffdcbcfb36e419efa0b325f38` |

The project signing key binds the tag payload and recorded digests, and authenticated remote receipts provide separate timing and presence evidence. GitHub's signing-key recognition is separate from verification with the pinned project key. R2.1's dated receipts and manifest are recorded alongside its first result. Older R2 remote timestamps lack retained raw HTTP responses. These provenance differences remain visible in the evidence record. [6, 7, 11]

The sealed inputs, oracle and raw first traces remain in restricted custody. Repo readers can inspect the source, locked builds, protocols, development fixtures, sanitized result records and listed SHA-256 commitments. Authorized custodians can replay the original commands against the exact approved input and label bytes. The hashes commit to byte identity. Confidentiality depends on restricted custody. No human episode or real billing record entered the sealed studies. [6, 7, 9, 11]

## 6. Paired-Mac readiness and planned workload study

### 6.1 Native effect and handoff

Read-only inspection established an existing paired MacBook Pro and Mac mini route and a clean isolated checkout with the expected document baseline. The local receipt rehearsal used temporary journals, role keys and local fixtures. It exercised signed preparation, a single persisted start, lost output recovery, separate read-back and a scoped successor receipt. A later fixture showed that two alternate origin journals could each issue a start under the old CLI. The revised CLI requires the origin and receiver paths signed in the run anchor and rejects alternate and wrong-role journal paths before opening SQLite. The guarantee depends on the enrolled hosts, controlled directories and custody of the same persistent files. [8, 9]

The approved native plan permits a single documentation edit in the isolated checkout. Enrollment binds authenticated roles, the target, before and after digests, the grant epoch and a bounded lease. The observer must read the actual target independently. The pilot separately exercises a lost acknowledgement, a receiver restart, offline refusal, denial of a stale new-start request after revocation, and receipt by the authorized successor. Native execution, the actual effect, independent read-back and the successor's scoped acceptance remain unobserved. [4, 8, 9]

### 6.2 H3 standing appointments

H3 compares a staffed term appointment with an on-demand operator who receives the same approved history and an on-demand operator who receives current case context. The main appointment contrast holds pre-episode history constant. Company and project knowledge enter an allowlisted common snapshot. Episode artifacts and feedback remain isolated. Agent-local memory and role instructions remain within each operator's scope. The independent coordinator prequalifies and matches operators, freezes the eligible episodes and seed, and randomly allocates one operator per arm in each matched triple. A separate evaluator sees blinded outputs and a fixed rubric. [4, 5, 9]

All assigned cases contribute to each arm's denominator. The study records active person-minutes separately from passive waiting, allocates setup, overhead, billed usage and recovery, and scores only outcomes with required proof. It retains stopped episodes, incident records and bounds on missing time or cost. A separate real feasibility cohort requires a minimum of 18 distinct, already authorized, consenting and qualified operators in six matched triples. The pilot supplies observed variance, dependence and missingness for coverage and power calibration. The confirmatory method, enrollment floor and spending and time limits must be anchored before confirmatory outcomes are opened. Against each control, the upper confidence bounds must be at most 0.80 for the minutes ratio and 1.00 for the cost ratio. The lower confidence bound for the quality difference must be at least -0.05. All six one-sided criteria and authority gates must pass. The current evidence includes a locally tested intake tool and the frozen protocol. Enrollment and real feasibility or confirmatory results remain open. [4, 9]

## 7. Discussion and limitations

**Information routing and its cost.** Requiring a current coverage attestation led the revised policy to fall back in all four false-closure cases. The resulting dispatch savings were still insufficient in the realized R2.1 budget profile. The contacted registry uses a dispatch unit and its availability changes the number of peer queries. An exactly bound but dishonest issuer remains untested. A stronger study should prespecify stable route composition across complete, intermittent and unavailable coverage conditions and measure repeated work if the target is operational savings. [6, 7]

**Source correctness and physical effects.** With unchanged schedule contacts, the tested versioned rule improved source selection against the unversioned comparator. The independent observation improved confirmation accuracy against executor claims. It could faithfully report a wrong-day effect. Schedule reachability, authorized advisory evidence and applying the right source policy remain necessary for a correct target choice. Zero grant violations in these cases reflects performance against these authored authority cases under a common gate. It does not establish a production safety rate or isolate a causal benefit of the common gate. [6, 7]

**Deterministic evidence and generalization.** These stratified cases are adversarially designed, paired tests of a contract with supplied reachability, provenance and fault inputs. The 64 scenarios across the two studies are analyzed separately by revision. Their case counts describe observed mechanism behavior. They do not estimate a population error rate, live registry reliability, elapsed time, model capability or labor savings. Restricting raw data allows authorized exact replay and independent review while limiting unauthenticated third-party reanalysis. Local recovery tests likewise do not substitute for a real paired-device effect. H3 conclusions require consented observed work, and synthetic observations cannot provide those endpoints. [6, 7, 8, 9, 11]

## 8. Conclusion

The two sealed evaluations established where each mechanism helped and where it failed. On the separately authored R2.1 set, the revised policy fell back on all four false-closure probes, resolved all four correctly and incurred zero paired source losses on those probes. Dispatch savings stayed below the preregistered H1 threshold in both runs. The versioned resolver and independent confirmation improved their respective H2 endpoints under matched schedule contacts in both fixture studies. Absolute source errors, correctly attributed wrong effects, and the difference between preregistered and observed contact budgets belong in the same account. The native pilot and real-work study define the remaining tests of operational effectiveness.

## Data and artifact access

The AgentCottage private repository contains the protocol anchors, pinned source, build manifests and sanitized results. The independent custodian retains the original case sets, labels and first outputs. The manuscript uses those authorized records and introduces no new outcome observations. Its evidence cutoff is the live gate checkpoint at commit `7ecedc18bec922125d316eacadfc3e9ba96867d7`. No real-worker or customer data were used in the two sealed evaluations. [6, 7, 9, 11]

## Appendix A. Reproduction procedure

For R2.1, verify `research/r21-candidate-v0.2.1` with the project allowed-signers file as described in [11]. The annotated tag object is `c5bff0b55be6e37261740082b231c78c7b152300`. It pins the commit in Table 4, a manifest digest of `670107111cd3e19f44efbff79aff81f7538d96cd836aa692fc37ddac9f73a54d`, and the binary digest below. In a fresh archive of that commit, run the following on aarch64 macOS with Rust and Cargo 1.95.0. [7, 11]

```
shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS
RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
cargo build --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin="$(pwd -P)/docs/research/r2/target/release/agentcottage-research"
sha=9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83
printf '%s  %s\n' "$sha" "$bin" | shasum -a 256 -c
```

After the checks succeed, the custodian uses absolute input paths and a fresh private output directory. The expected run and score exits are 0 and 1. Compare replay and first output bytes against the published digests. The R2 commands and digests are in its separate custody record. [6, 7]

```
cd "$PRIVATE_OUTPUT_DIR"
"$bin" run "$CASES" > replay-traces.json
"$bin" score "$CASES" "$ORACLE" replay-traces.json > replay-score.json
```

## References

**[1]** Qingyun Wu et al. (2023). *AutoGen: Enabling Next-Gen LLM Applications via Multi-Agent Conversation*. arXiv:2308.08155v2. [Primary paper](https://arxiv.org/abs/2308.08155v2).

**[2]** Luc Moreau and Paolo Missier, eds. (2013). *PROV-DM: The PROV Data Model*. W3C Recommendation, 30 April 2013. [Primary specification](https://www.w3.org/TR/2013/REC-prov-dm-20130430/).

**[3]** Jerome H. Saltzer, David P. Reed and David D. Clark (1984). *End-to-End Arguments in System Design*. ACM Transactions on Computer Systems 2(4), 277-288. [Authors' paper](https://cyber.harvard.edu/openlaw/msdoj/endtoend.pdf).

**[4]** AgentCottage (2026). *Validation preregistration v2.0*. [Anchored protocol, PR #2](https://github.com/Two-Weeks-Team/agentcottage/pull/2).

**[5]** AgentCottage (2026). *Prospective preregistration v2.1*. [Amended protocol at the frozen commit](https://github.com/Two-Weeks-Team/agentcottage/blob/e94db70814c4d4a7528fbdc2307a815478bdb72f/docs/research/PREREGISTRATION-V2.1.md).

**[6]** AgentCottage (2026). *R2 first sealed result v1.0*. [Result and custody record](https://github.com/Two-Weeks-Team/agentcottage/blob/911707590b25d3ef649c68aa3000960bfccb7cdc/docs/research/R2-FIRST-RESULT.md).

**[7]** AgentCottage (2026). *R2.1 first sealed result v1.0*. [Result and custody record](https://github.com/Two-Weeks-Team/agentcottage/blob/911707590b25d3ef649c68aa3000960bfccb7cdc/docs/research/2026-12-07-R21-FIRST-RESULT.md).

**[8]** AgentCottage (2026). *M2 wire receipts and signed journal enrollment*. [Wire workflow](https://github.com/Two-Weeks-Team/agentcottage/pull/9) and [journal evidence](https://github.com/Two-Weeks-Team/agentcottage/pull/12).

**[9]** AgentCottage (2026). *Live gate checkpoint and H3 feasibility intake*. [Checkpoint, PR #13](https://github.com/Two-Weeks-Team/agentcottage/pull/13) and [intake, PR #10](https://github.com/Two-Weeks-Team/agentcottage/pull/10).

**[10]** AgentCottage (2026). *Kickoff results and development evidence*. [Frozen kickoff record](https://github.com/Two-Weeks-Team/agentcottage/blob/1460755873575c1ef73734065f27cad6402078ad/docs/research/RESULTS.md).

**[11]** AgentCottage (2026). *R2.1 freeze and evidence register*. [Signed refs, build manifest and server receipts](https://github.com/Two-Weeks-Team/agentcottage/blob/4a54d16c42006f2ffdcbcfb36e419efa0b325f38/docs/research/evidence/v21/README.md).

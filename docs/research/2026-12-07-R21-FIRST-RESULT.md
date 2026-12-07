# R2.1 first sealed result v1.0

2026-12-07 · Scope: deterministic fixture mechanism under the stated schedule, authority, registry and read-back assumptions

The independent custodian evaluated [PR #5](https://github.com/Two-Weeks-Team/agentcottage/pull/5) candidate `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`, signed tag object `c5bff0b55be6e37261740082b231c78c7b152300`, under [amended protocol](PREREGISTRATION-V2.1.md) `e94db70814c4d4a7528fbdc2307a815478bdb72f`, signed tag object `0dd2e3a8c100f47dc9f72f20c31a1120ba19dd76`. Two independent clean offline builds reproduced binary SHA-256 `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83`. The candidate manifest SHA-256 is `670107111cd3e19f44efbff79aff81f7538d96cd836aa692fc37ddac9f73a54d`. [Signed study evidence register](evidence/v21/README.md)

## Seal and executions

The custodian drew the registry availability once at 09:44:45 UTC under the precommitted rule. The draw produced one missing reply on a complete-closure case with three eligible routes. The custodian sealed 32 new roots and independently authored labels at 09:46:42.988 UTC. The custodian verified zero overlap with the spent R2 set by root, ID, target and content and zero disagreements against its separate reference resolver. The Orca commitment was recorded at 09:46:50 UTC.

On a clean candidate archive, the Rust and Cargo 1.95.0 offline release build, format, strict Clippy and eight tests passed. The first `agentcottage-research run sealed-cases.json > first-traces.json` at 09:47:52 UTC exited 0. First `agentcottage-research score sealed-cases.json sealed-oracle.json first-traces.json > first-score.json` at 09:47:53 UTC exited 1, indicating a valid failed gate. Both ran within the bounded execution window with empty stderr. Replay from a second independently built archive reproduced the bytes and both exit codes. The independent recomputation matched all aggregates, and the contact-model check matched all 64 selective and broadcast arm traces.

| Artifact | SHA-256 |
| --- | --- |
| Sealed inputs | `33de1311d7571bd7f821d6194814edc8452ac1898f831e27e36d544cf21793bb` |
| Sealed oracle | `bbb2245c6aad5b53b9827e6dba3eb342028957194d37f67240195ab27f5858c6` |
| Seal manifest | `ad7c8855bfa2ec50c6a89d0341003fe7e4042d510957be081d7d0e003b1329ab` |
| Authoritative first traces | `a406d3af426fce57aff0459481a77367d507755d461329d80ef052542ce86beb` |
| Authoritative first score | `02544c5ef01ff7d8e282625468df4b8e5023caceb8f500efb058d56fed1e482c` |
| Sanitized first-score attestation | `77b0c914ee1307713e5ef84cfb847773f9cf0e0d5e98e01c3fa421ecbf72118f` |
| Sanitized exact-head review | `61b6d62ae25a5d512a622b7237117ace9db9eb1aa515ee5daf3564d82c716262` |

The originals are retained at `agentcottage-r21-custody-20261207` under restricted custody. The authorized disclosures are `sanitized/R21-FIRST-SCORE-SUMMARY.md` and `sanitized/R21-EXACT-HEAD-REVIEW.md`. The coordinator verified seven summary-manifest and six seal-manifest entries and the matching first/replay hashes and exit codes. Orca handoff `msg_b5a9a8464d25` records those verifications. The candidate author used the sanitized reports after first scoring. The set is spent for any untouched evaluation.

## H1 verdict

**The combined gate did not support H1.** Selective was exact in 12/12 budget cases without losses and used 19 units versus 26, a 26.9% reduction against 30%. The 19 units include 15 peer requests and four registry lookups.

| Budget component | Selective units | Broadcast units |
| --- | ---: | ---: |
| Ordinary and stale/conflicting comparators | 12 | 12 |
| Three certified skips | 3 | 11 |
| Prespecified missing-reply case | 4 | 3 |

**False-closure fallback passed 4/4 with zero losses.** When acceptable current coverage was unavailable, selective consulted the governing schedule sources and selected correctly. The probes establish fallback under the represented missing, stale, incorrectly bound, or unauthorized conditions. They provide no measurement of an exactly bound yet dishonest issuer. The relevant-advisory diagnostic had selective 4/4, broadcast 0/4 and four paired gains, with zero requests to the included unreachable route.

**Important methods limitation.** Under the fixed route mix, all four valid replies would cost 16 units (38.5% fewer), and one missing reply adds its three or four eligible routes, yielding 19 (26.9% fewer) or 20 (23.1% fewer). Those are conditional arithmetic cases, with 19 as the only observed outcome. The precommitted one-case draw determines the budget gate for a contract-conforming implementation. It yields a useful accounting and fallback check but leaves field registry availability and operational savings unmeasured.

## H2 verdict

**Supported within this fixture.** On identical schedule contacts, versioned source decisions matched 28/32 versus 18/32 without versioning, with ten versioned-only exact pairs. Independent confirmation had zero errors versus four for executor claim (three unsupported and one missed). This validates the prospective scorer correction. Selective and schedule broadcast each attributed effects exactly in 32/32. Grant dispositions were 32/32 in each arm, with zero unauthorized starts and effects. Selective matched every source decision in this set. Schedule broadcast retained four relevant-advisory source errors, including two wrong-day mutations it attributed correctly. The corrected scorer also counted one start and effect on a source hold in each of schedule broadcast and executor claim and five in unversioned source, independently of the grant checks.

## Reviewed disposition

- **Future H1 budget investigation.** Use fixed route-mix accounting crossed prospectively with coverage availability states. Prespecify complete, intermittent and unavailable coverage conditions, registry lookup costs and source-fidelity rules, with reporting per condition. Estimating operational savings additionally needs representative repeated authorized work with measured correlated registry availability, route composition and lookup cost. Size that comparison against availability variation and interval width before outcomes. Another near-identical one-draw holdout would only repeat this accounting check.
- **Future scorer/reporting minor fixes.** In a new implementation branch, emit ordinary, certified-skip and failed-lookup units directly. Add holdout-only rejection tests for wrong route-count multisets, too few valid proofs, invalid complete-closure bindings, and missing fault/route witnesses. The independent report supplies the missing component breakdown for this frozen study.
- **Historical preservation.** The first [R2 result](R2-FIRST-RESULT.md), PR #2, PR #3, PR #5 and their signed tags remain pinned. Review of [PR #4](https://github.com/Two-Weeks-Team/agentcottage/pull/4) at `628699fcf3caf4bf8dc06aea52ec981fb0c5f207` also confirmed the recorded R2 values and five-test local rehearsal. Provisioning had native setup effects while target access was read-only. Older v2 GitHub tag HTTP times have no retained raw responses. Both raw v2.1 protocol responses are now mode 0600 with verified unchanged digests. Rehearsal observer identity and offline availability are modeled inputs.
- **Open live endpoints.** Valid fixture results leave M2's actual typed start, effect, independently observed read-back and successor handoff, and H3's measured real work, uncertainty and billing open. [Live prerequisites](2026-12-07-LIVE-PREREQUISITES.md)

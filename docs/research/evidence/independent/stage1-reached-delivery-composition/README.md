# Stage 1 no-preload delivery through the combined scorer

Project-internal review of a disclosed development case. The [review plan](PLAN.md) was pinned at `b312d3daddb377893f1eeeba4c9564461af3506d`. The exact Rust source is `34a23939d65a78d6e4cbc30fb3e6b670e487e259`, with developer evidence `6e71ac4db68131c0d287991e8e0c5009efee95a9`. The [earlier composition review](../stage1-batch-composition/README.md) covers the same implementation with two startup proofs. The reviewed methods require empty startup proof lists for the primary crossed comparison.

The two-arm process receipts come from the original `1/01-route` profile, complete registry with first-attachment mask 1 and witness 1 erased. The checker verified literal empty proofs and equal startup bytes for both arms on all 12 roots. All four candidate proof uses came after an ordinary reply. For the affected closure root, the first reply contained no proof attachments and the second carried the two needed witness signatures. Receipt replay verified these attachments and the originating settled source. The combined scorer retained the preparation as one charged unit independently from the 17 inquiries. All 12 source decisions in each arm matched the oracle and both arms had zero inquiry-grant errors. The public one-batch dossier supplies the signed development source, effect and meter records for the four columns. The fourth column is a modeled companion.

| Fixture | Exit | Confirmed / matched physical attempts | Cost totals | Comparative score and independent effects |
| --- | ---: | ---: | --- | --- |
| Assigned mask 1, no startup proofs | 1 | 94 / 94 | 18 candidate, 26 schedule, 24 R2.1, 26 modeled companion | Three fixture comparisons and budget pass. H2 keeps 48 assigned and one unresolved audit. |
| Re-pinned mask 3 delivery under the original mask 1 source and cost assignment | 1 | 94 / 94 | Same totals | Zero comparative scores. The H2 result is identical. |

The 18/26 result reduces charged contacts by 30.77%. One additional attributable charged request would make the same profile 19/26 and below the 30% target. The accepted fixture contributes one passing profile and leaves 98 of 99 primary profiles inconclusive. In the substituted-delivery control the program detects that the reached terminal or reply differs from the admitted source. All 99 primary profiles stay inconclusive. This substitution does not grade mask 3 as a separate cell. The original [two-arm delivery review](../stage1-batch-delivery/README.md) retains its actual higher-cost profiles and the failure counts.

In both runs the candidate selected day 80. Its executor claimed the same day. The independent read-back found day 79 and the observer attributed that write while withholding intended confirmation. The matched physical counts, source assignment and H2 evidence remained fixed across the wrong-profile control. The CLI exits 1 because the overall trial stays inconclusive.

## Reproduction and remaining gates

The [first result](first.json) pins both sets of input bytes, the outcomes and exit codes. The [receipt archive](receipts.tar.gz) includes all 42 CLI transcript and input files, including the literal invocation and hashes. The [check log](checks.log) records the exact source and fixture archives, two byte-identical locked ARM64 release executables and the repeated byte-identical artifact trees apart from command paths. The [preceding build log](../stage1-batch-composition/release.log) records how those executables were built. Run the new replay from the clean candidate archive with a fresh output directory.

```sh
timeout 30 python3 -B "$independent_checkout/docs/research/evidence/independent/stage1-reached-delivery-composition/replay.py" "$locked_review_binary" "$review_output"
```

This establishes an executable no-preload fixture for one profile under the registered delivery regime. The reviewed private operating freeze still needs a distinct fourth arm, independently enrolled witnesses and custodian, invocation-specific transport and preparation observations, complete costs and actual evidence across the prespecified registry and relay conditions. External review, field efficiency, actual H2 effect and grant verification, live M2 and human H3 remain open.

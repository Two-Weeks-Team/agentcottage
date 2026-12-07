# Working supplement v0.7 evidence package

The working supplement and its new figure are pinned at `e3d39da93af74110d91f8e838f8b3e16cefc0648`. The data cutoff for this supplement is the independently reviewed delivery sensitivity matrix at `6e09045d81d2c361aa8b639b736ea31868d0162e`. The last reviewed v0.6 text is pinned at `2c2d8e771cf701e3cb58d92cf09bfdf118bc54df` with SHA-256 `678b27c7fae92ecd72d51ab3fcb1c90e226184f93eab762f684a317bc8a759aa`. The research manuscript v1.0, PDF, historical R2 and R2.1 materials and private methods registration retain their prior contents and scope.

| Artifact | SHA-256 |
| --- | --- |
| Working manuscript supplement v0.7 | `71672c63eb39542f3e86ef74d7cdc80d6ca209aabe67476206c880231175d16f` |
| New H1/H2 and M2 figure | `2368694b300f1c4d954d16b0000a3c3f5ef720aa8809b007a2ce72284d0c2a8a` |
| Displayed values and source digests | `cfd796c4224c696d314951f658afd86f053d440a6b1d4ab3b59965b27aa9ca73` |

The [supplement](../../../manuscript/INDEPENDENT-EVIDENCE-UPDATE.md) ties the H1 sensitivity and reached-only comparison to the first receipts, distinguishes held H1 comparisons from held shared grading, records the separate M2 local CLI recovery, and scopes the H3 rare-tail upper bound to its synthetic model. The [figure](../../../../../output/figures/AgentCottage-Evidence-Boundaries.png) depicts two development fixtures. The paired-Mac target and actual successor delivery require the enrolled actors and independent read-back. The figure's [manifest](../image-manifest.evidence-boundaries.json) identifies the exact sources, commands, outputs and verification. The [full manuscript manifest](../../../manuscript/INDEPENDENT-EVIDENCE-UPDATE-SHA256SUMS) preserves both historical and new source pins.

Run the source and figure checks from the independent validation checkout.

```sh
shasum -a 256 -c docs/research/manuscript/INDEPENDENT-EVIDENCE-UPDATE-SHA256SUMS
python3 -B docs/research/evidence/independent/supplement-v07/verify_panels.py
```

The [render log](render.log) records the exact two render invocations from the same four input files, Python 3.12.4, Matplotlib 3.10.8, timestamps, exits and byte comparisons. The [verification log](verification.log) records the 140 draft source pins, all 64 manuscript links, the preserved historical snapshots and the raw receipt reconciliation. The primary H1/H2 evaluations, field-efficiency sampling, actual M2 and human H3 investigations and external review remain open.

The project-internal kickoff reviewer passed the figure and numeric claims on the first pass and held the supplement because the referenced image manifest was absent from that Git head. The follow-up review passed at `60100d9885f93b1493aab747e674b6a8822c9cd3` after the manifest was linked, with identical manuscript, PNG and sidecar bytes. The reviewer opened the figure, checked all seven rows and confirmed all 16 changed manuscript links, 12 direct pins, 22 nested checksums and both render commands. [First review](INITIAL-REVIEW-RESPONSE.json) · [Passing follow-up](REVIEW-RESPONSE.json)

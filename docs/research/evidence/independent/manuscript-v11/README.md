# AgentCottage manuscript v1.1 exact-head review

Project-internal review of `58ddc90ec981ae02ff7a96cb6bda7eb8d9159793`, with evidence through `aa65608db1d0cf4f9555a5027b1f3a995f4e25db`. The [review criteria](PLAN.md) are pinned at `d38f5ac76c354da809b912f1a6d7bbefc5d448fa`. This review substantiates the versioned historical and development record and leaves two presentation clarifications open. It supplies no new sealed comparison or final external review.

## Rebuild and visual inspection

All 12 manuscript manifest entries verified. Both clean PDF builds matched the committed bytes using Python 3.12.4, Markdown 3.10.2, ReportLab 4.4.7, Pillow 13.0.0 and the documented macOS fonts. The v1.0 Markdown and PDF are byte-identical to their objects at `cc68212672b6daa7d9d12aa8f1f775d2b7b62b54`. The R2 and R2.1 protocols, sanitized first reports and evidence registers match the v1.1 parent. No sealed record was opened.

Poppler rendered all ten v1.1 pages. The layout, the four tables, the reproduction code on page 9 and Figure 1 with its caption on page 6 were inspected. All 1,046,784 decoded RGBA pixels of the embedded 1,392 × 752 chart matched the independently verified [development figure](../h1-inline-relay/h1-inline-relay.png). The chart and tables are readable, including contact units, the 26-contact schedule reference, threshold and loss shading. [Exact commands and exits](replay.log) · [Verified chart values](../h1-inline-relay/figure-values.json)

| Artifact | SHA-256 |
| --- | --- |
| Author manuscript manifest | `d2c95641a1e04e519966af93a1a143b14a8fa54162cf40b60b43c0207fc25d84` |
| v1.1 Markdown | `c97bd7d965f73fb97855bbebbbb40e2a794a3ed9db3024f48d1196fde55738d6` |
| v1.1 PDF | `778e24e8b87aef785686fe7ba131e2680d446633f54b7494cc941ec8702c1e4a` |
| v1.0 PDF | `d6830d113fe5376306694ee2c22694ab63da8be1d02e13c8db8f19a34218bab0` |
| Source PNG embedded on page 6 | `5c62ccb8f6861a9ec2a3f4a92f9cd379e8fe0e38b9d2cfa326b035d3e934448e` |

## Claim checks and findings

| Claim | Reviewed scope and result |
| --- | --- |
| R2 and R2.1 | The sanitized sources reproduce 29/36 and 19/26 contacts on their separate denominators, with four and zero paired source losses, respectively. Both combined H1 gates failed. The paired H2 fixture results match. R2.1 retained 28/32 versus 18/32 source decisions and 0 versus 4 confirmation errors. [R2 first result](../../../R2-FIRST-RESULT.md) · [R2.1 first result](../../../2026-12-07-R21-FIRST-RESULT.md) |
| H1 Figure 1 | All 33 in-envelope profiles used 16–18 versus 26 contacts with exact sources and grants. Fifteen stress profiles used 19–20 and missed the gate. The separate extra-call control used 19. Total proof loss used 26. The orange series comes from prior separate preparation. Explicitly naming it as the historical series in the caption would distinguish it from the one separately addressed control rerun in this study. There is zero credit on the 99 primary profiles. [Independent H1 replay](../h1-inline-relay/README.md) |
| H2 development, page 6 | The admitted output has 48 assignments, comprising 29 verified writes, 18 verified absences and one unresolved observation. Exactly one write was independently attributed to day 79 after the correct source decision selected day 80. Independent confirmation of the intended day is null. The counterfactual retains its one unauthorized start, zero unauthorized effects and the unresolved observation. Rewrite the sentence beginning “The 48 assignments retained” to make clear that the wrong-day write is one of the 48 and the unresolved observation is another. [Machine-readable extraction](first.json) |
| M2 | The offline probe is done on an unused reservation, its terminal disposition is established before restoring access, the same reservation is checked again and successor acceptance precedes revocation. The record supplies local fixture recovery only. Authentic delivery, actor grants, the single live effect, independent observation and successor return remain open. [Independent native run-order check](../m2-native-run-order/README.md) |
| H3 | The boundary-null expected cost is exactly 100. At 60 triples, the no-spike probability is 0.6246332212 and the level-0.05 power ceiling is 0.0800469753 for this specific model pair. The 147 synthetic cells contain 1,470,000 trials and both screens selected no size. The six-triple feasibility pilot, pilot-calibrated coverage and power, final sample-size selection and real outcomes remain open. [Independent rare-tail check](../h3-rare-tail-witness/README.md) |

The manuscript has an explicit evidence cutoff. The independently reviewed archived-response replay later traced 21 of 24 frozen control starts and reported three absent registry-first replies. It remains a separate development checkpoint. The manuscript does not grant primary credit for those comparisons. [Frozen control replay](../stage1-frozen-baseline-startup/README.md)

## Reproduction

Run from the independent validation worktree with the adjacent author checkout. Set `python` to the documented PDF-capable Python interpreter. The rebuild, extraction and byte comparison exited 0. The initial H2 ad hoc extraction exited 1 when it indexed a wrong-day flag absent on the unresolved row. The retained extraction checks the row disposition and preserves the unresolved denominator.

```sh
review=docs/research/evidence/independent/manuscript-v11
author=$(cd ../hypothesis-validation && pwd -P)
scratch=$(mktemp -d)
bash "$review/replay.sh" "$author" "$scratch" "$python"
python3 -B "$review/check_results.py" "$author" > "$scratch/first.json"
cmp "$scratch/first.json" "$review/first.json"
```

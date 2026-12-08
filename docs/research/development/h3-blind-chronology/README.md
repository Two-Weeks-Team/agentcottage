# H3 blinded-assessment chronology rehearsal

The unchanged locked H3 workflow reproduces the disclosed observation-composition result over the same 18 synthetic episodes and 36 assigned slots. It joins one evaluation, leaves one submitted artifact pending and retains 34 unsubmitted slots. The normalized observation, time and cost bounds, stopped episode and unresolved critical incident retain their original bytes. The supplemental check adds separately pinned synthetic recorder events to the same assignment. [Original fixture and replay](../h3-observation-composition/README.md) · [New frozen plan](PLAN.md) · [Timeline inputs](timelines.json)

| Synthetic chronology | Supplemental result | Reason |
| --- | --- | --- |
| Ordered assignment, blinded queue, sealed assessment and reveal | Qualified fixture | All prescribed relations are established and one reveal is observed. |
| Early unblinding | Failed | Reveal precedes both assessment sealing and enrollment close. |
| Assignment commitment after scheduled start | Failed | Commitment is later than the opening of work. |
| Overlapping time bounds | Inconclusive | Seal and reveal order is unresolved. |
| Missing enrollment close record | Inconclusive | Close and reveal order is unresolved. |
| Two distinct unblinding occurrences | Failed | The evidence records two occurrences. |
| Seal and reveal at the same clock tick | Inconclusive | Equal timestamps supply no event order in this fixture. |
| Early reveal with missing close record | Failed | Early reveal is established relative to sealing. The close remains unresolved. |

The supplemental checker binds each occurrence to the assignment, expected artifact and fixture recorder. It distinguishes duplicate copies of the same record from evidence of two separate reveals. It certifies a strict order only when the observation intervals establish it. It treats coincident and overlapping intervals as unresolved. The raw evaluation and time and cost histories remain available in every alternative. Source record agreement supports the original projection. The chronology check concerns what was fixed before reveal. The same locked release continues to refuse `describe` and `prepare-contrasts` on the disclosed development inputs, each with exit 2 and empty stdout. The check validates no real consent, custody, identity, evaluator independence or clock records and contributes zero empirical episodes. [First machine-readable output and event inputs](first.json) · [Rendered result](blind-chronology.png)

## Exact replay

The [timeline and oracle](oracle.json) were frozen at `9c2782ba89144de5d6f37e6530a733181e57a267`. The [red test](red.log) at `cb4ae5a652f99462505e17238e734c16341a8e42` ran one test and exited 1 when byte agreement alone classified an early reveal as qualified. The unchanged former composition replay and each supplemental clean replay passed 32 locked offline Rust tests with the same original outputs. The supplemental replay passed five Python tests, including all eight frozen alternatives and refusal controls for invalid or replayed events. The first result at `2bba0cdfb1ca717909ce3a63046bf6a89d41eb20` matched the replay at `5ce595722afb0d0a485eb4ab55acbd12d6caeed9`. Both final rendered figures matched byte for byte. The final renderer puts the two failed checks of the early-reveal control on separate lines. [Original clean replay](original-replay.log) · [First supplemental replay](first-run.log) · [Final verification](verification.log) · [SHA-256 manifest](SHA256SUMS)

```sh
lane=docs/research/development/h3-blind-chronology
head=5ce595722afb0d0a485eb4ab55acbd12d6caeed9
repo="$PWD"
release=/path/to/verified/agentcottage-h3-feasibility
plot_python=/path/to/matplotlib-venv/bin/python
scratch=$(mktemp -d)
git archive "$head" -- "$lane" | tar -xf - -C "$scratch"
exact="$scratch/$lane"
bash -x "$exact/replay.sh" "$repo" "$release" "$scratch/replay"
cmp "$lane/first.json" "$scratch/replay/first.json"
timeout 25 "$plot_python" -B "$exact/render.py" "$scratch/replay/first.json" "$scratch/replay.png"
cmp "$lane/blind-chronology.png" "$scratch/replay.png"
```

The native replay uses Rust/Cargo 1.95.0 and the [verified H3 release](../../evidence/independent/h3-allocation-freeze/README.md), Python 3.12.4 and Matplotlib 3.10.8. The synthetic timestamps and recorder pins model distinct trusted sources. A prospective pilot still needs the authorized actors and source custody, authenticated closure and assessment timestamps or causal order evidence, valid unblinding, complete observation and the preregistered pilot-calibrated coverage and power work.

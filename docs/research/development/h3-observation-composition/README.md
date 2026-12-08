# H3 observation composition rehearsal

This development run ties a single disclosed six-block assignment to the actual locked blinded-evaluation output and separately pinned synthetic clock, ledger, completion and safety records. The existing `prepare-blinded-evaluation` and `reconcile-blinded-evaluation` commands reproduced their archived bytes. The resulting observation projection carries two captured fixture episodes, one joined evaluation and one pending evaluation across 36 assigned slots. It admits zero empirical episodes. [Freeze](PLAN.md) · [Exact pins](contract.json) · [Fixture sources](sources.json) · [Blind CLI record](evidence/blind-commands.json) · [Projection report](evidence/first-admission.json)

| First block | Active ms | Passive ms | Cost, minor units | Quality credit |
| --- | ---: | ---: | ---: | ---: |
| Staffed | 40,000 | 20,000 | 0–0 | 1 of 2 |
| History-matched, absent | 0–600,000 | 0 observed | 0–2,000 | 0 of 2 |
| Current-context, stopped | 50,000 | 80,000 | 40–60 | 0 of 2 |

The stopped row retains its 10,000 ms recovery, separate synthetic quota, unresolved unknown-charging incident and pending evaluation. The staffed cost zero is tied to a distinct closed-empty ledger. All 36 slots and six paired blocks survive projection, including 16 absent episodes and all 12 slots per arm. There are zero complete calibration blocks. The first-block time and cost bounds and both quality contrast numerators appear in the test output. These deterministic fixture results establish projection behavior and supply no staffing effect estimate. [Literal oracle](oracle.json) · [Raw Rust test output](evidence/first-probe.json) · [Checked summary](evidence/first-result.json)

The public projection checker passed two test methods, including 11 independently rehashed controls. A missing recovery row, passive time treated as active, erased cost ceiling, fabricated exact episode, invented pending assessment, changed proof, changed completion timestamp, erased stop, erased incident, omitted source episode and altered evidence scope each exited 2 with empty stdout. The real `describe` and `prepare-contrasts` commands also each refused the original properly labeled `development_fixture` with exit 2 and empty stdout. Only the scratch test module invokes the internal report and contrast functions on the fixture. All 32 locked offline Rust tests passed, including 31 existing tests and the composition probe. [Red](evidence/red.log) · [Green](evidence/green.log) · [Release refusals](evidence/release-refusals.log) · [Rust tests](evidence/first-rust.log)

## Reproduce

The assignment, source records and initial oracle were frozen at `bdd3a01866c5a1a19135f49b1675d7b0f94b7982`. The failing test was preserved at `eca3713`. The literal contrast numerators and scratch probe were added at `8a5e3f4` before running the report. The final clean test driver and first evidence are at `d701deee02a36795933a0f851d1a03bd1f81844a`. The clean replay reproduced the blinded commands, observation, projection report, full Rust test report and checked summary byte for byte. The command logs retain exact arguments and exits with trailing display whitespace trimmed. [First replay](evidence/first-run.log) · [Clean archive replay](evidence/archive.log) · [Checksums](SHA256SUMS) · [Pinned H3 release preparation](../../evidence/independent/h3-allocation-freeze/README.md)

```sh
set -eu
lane=docs/research/development/h3-observation-composition
repo="$PWD"
h3_release=/path/to/agentcottage-h3-feasibility
scratch=$(mktemp -d)
git archive d701deee02a36795933a0f851d1a03bd1f81844a -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
exact="$scratch/$lane"
bash -x "$exact/replay.sh" "$repo" "$h3_release" "$scratch/replay"
cmp "$exact/evidence/blind-commands.json" "$scratch/replay/fixture/blind-commands.json"
cmp "$exact/evidence/observations.json" "$scratch/replay/fixture/observations.json"
cmp "$exact/evidence/first-admission.json" "$scratch/replay/admission.json"
cmp "$exact/evidence/first-probe.json" "$scratch/replay/first-probe.json"
cmp "$exact/evidence/first-result.json" "$scratch/replay/result.json"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

Actual source custody, recorder and evaluator independence, closure and unblinding authority, real measurements, pilot-calibrated coverage, joint power and confirmation retain the [existing H3 gates](../../H3-FEASIBILITY-INPUT.md). The frozen H3 intake and historic study artifacts retain their original versions.

# Independent Rust audit and Python cross-check

Development evidence only · 2026-12-07.

Audit checkpoint `5905295157f83b18d205b9f451787bd84a1b15bb` put its extra tests on a separate branch. The exact archive reproduced 44 Rust tests (11 R2, 18 local M2, 15 H3), the 26 H3 profile rows and both figure files. All 11 paths in the published manifest matched. The existing Python model and scored R2/R2.1 history stayed untouched. [Rust commands and hashes](evidence/audit-replay.json) · [Scoped H3 figure](evidence/AgentCottage-H3-Synthetic.png) · [Figure sidecar](evidence/AgentCottage-H3-Synthetic.json)

The [shared-input contract](PLAN.md) was frozen at `6af15e06d7cfd8663b308416363d8bb3a51e34c0` before comparing outputs, with the published audit already visible. Python cross-check code `7af333b7d04456c8267efd020cafe2ca4235a4dc` reused the pinned Python v1 routing and accounting logic. Five new tests passed, as did all 17 prior Python development tests. The first red cycle recorded six missing-behavior failures. A separate red probe caught duplicate case IDs being silently overwritten, and the final harness now rejects duplicate or missing trace rows and mismatched arm inventories. [Red tests](evidence/red.log) · [Duplicate-trace red test](evidence/index-red.log) · [Green tests](evidence/green.log)

| Agreement check | Scope and outcome |
| --- | --- |
| H1 | Both schedule resolvers agreed in 49 indistinguishable receipt pairs using route widths one through four. The observation is identical before contacting the decisive omitted route. Full inquiry selected day 80 in one world and 81 in the other. On the fixed 12-root mix, universal source exactness without trusted proof still requires 26 contacts under the stated premise. The 30% gate still permits at most 18. |
| H2 | 128 normalized shared traces agreed, covering 32 grant, observation and claim combinations across all four policy arms. The exact-binding dishonest-issuer fixture added four traces. Both registry-first models selected day 80 when truth was day 81 and independently attributed the actual day-80 effect. Raw Rust traces retain target strings. The comparison uses target admissibility and origin, allowing Rust and Python to use different synthetic wrong-target suffixes. |
| H3 | The 24 time rows and two overhead rows matched the actual Rust intake test output. Under the assumed rates, time and cost first passed jointly at 10 cases per episode. Known overhead raised staff cost to 455 against history-matched 445. Missing overhead widened it to 395–455 and left that comparison inconclusive. Removing one proof per staffed episode failed quality at 19 cases and passed at 20 and 21. |

The same fixture input and raw Rust trace files and the full normalized comparison report matched across first and archived replay, seven files total. The [machine-readable first report](evidence/first/result.json) and [verification manifest](evidence/verification.json) retain paired witnesses, individual arm traces, exact commands, mismatches and digests. The audited Rust CLI was built with Cargo/Rust 1.95.0, using locked offline dependencies. Python 3.12.4 ran the adapter and existing model. Matplotlib 3.10.8 reproduced the audited profile picture byte-for-byte.

```sh
python3 -B -m unittest -v
python3 -B crosscheck.py --rust-binary /path/to/exact/audit/agentcottage-research \
  --rust-profile /path/to/exact/audit/profile.tsv --output /path/to/new/output
```

These comparisons check mechanism scope and the model translation. They leave the later signed candidate, real authenticated snapshots, independently captured charges, untouched confirmation, the paired-Mac live effect and all real H3 evidence gates separate. The Rust test still rejects synthetic records on the feasibility interface.

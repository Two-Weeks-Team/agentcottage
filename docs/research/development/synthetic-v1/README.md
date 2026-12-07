# Synthetic development v1 results

Development fixtures only · 2026-12-07 · Native Goal `01a25063-44f1-7083-ade7-18d8ea2f5c0a`

Fixture inputs, assumptions, thresholds and the separate hand-derived oracle were fixed in local commit `6bce467b0b95d60188b2ecfb3c331e67f2f985ad` before any comparisons. The executed model and tests are pinned at `cc287931594e1c33c1caa2d9cfd7ec064b6ea06c`. The implementation and oracle were developed within the project. The oracle does not import the implementation. The [artifact manifest](evidence/artifact-manifest.json) records file digests, exact command logs and each figure panel's source. The [first JSON](evidence/first.json), separately generated [replay JSON](evidence/replay.json), and an archived-head execution produced the same bytes. The [summary figure](evidence/synthetic-summary.png) was visually checked against the first JSON by the development author and reproduced byte-for-byte. Independent audit and external confirmation remain open.

## H1 · fixed route mix

| Coverage | Candidate | Registry-first model | Schedule-only model | Candidate source exact | Reduction vs. broadcast | 30% criterion |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Complete | 16 | 16 | 26 | 12/12 | 38.5% | Pass |
| Intermittent | 21 | 23 | 26 | 12/12 | 19.2% | Fail |
| Unavailable | 26 | 30 | 26 | 12/12 | 0% | Fail |

The candidate saved two units against the registry-first model under intermittent coverage and four under unavailable coverage. All three cells had zero lost broadcast source matches. Both delivery channels expose the same proof-availability assignment in this cross. The first peer responds on each eligible closure root and can carry already-available evidence at the cost of one peer request. Cost to build, deliver and renew that evidence is outside the model. These controls are development representations. Exact-binary R2.1 parity and independent comparator ownership remain formal review items.

The candidate fell back and selected the newer source in all five false-closure cases. In the contradictory-proof witness it detected a newer governing receipt on its first contact. The registry-first model accepted the exactly bound false proof and selected Monday. Historical R2.1 exercised four invalid or missing proof conditions and did not measure a dishonest issuer. The new witness does not certify safety when the first response agrees with the local receipt and decisive contrary evidence is elsewhere.

Without trusted coverage or other independently justified information, omitting a potentially decisive route leaves two admissible worlds with identical contacted responses and different correct outcomes. A universally source-exact decision must query every such route. The test enumerated 14 omissions across the four closure roots and preserved the alternate worlds. Those 14 contacts plus 12 contacts held fixed outside the closure stratum give a floor of 26 units against 26 broadcast units. Safe reduction is at most 0% under those conditions. The 30% threshold remained fixed. The historical and new fixture results leave field traffic and costs open.

## H2 · source, effect and grants

Versioned resolution made 0 errors in six enumerated receipt orders. The unversioned control made 4 with identical schedule attempts. Independent observation made 0 confirmation errors in 16 combinations of observer state, claimed day and actual write. The executor-claim control made 8 with identical schedule attempts, including unsupported confirmations when the write failed. Across six stale or conflicting authority cases and five policies, 30 out of 30 grant dispositions matched, with zero attempts, zero starts and zero effects. Separate tests retain decisions held on stale or conflicting source despite a current action grant, and a wrong-day broadcast effect that the independent observation attributes correctly. These are fixture mechanism checks. A live effect assurance claim remains open.

## M2 · local fixtures

Separate temporary SQLite journals and a temporary README exercised five scenarios. The lost-start and lost-effect-ack case restored the exact committed start digest after reopening, confirmed replay was already applied, and left one append and a settled authority state. Offline and revocation each left zero starts and zero writes. A wrong observer held the journal after the existing effect. An altered receipt was refused before changing the target. The actual unchanged Rust rehearsal also passed 18 local tests including recovery of the persisted signed start bytes and signed role-specific journals. The development model treats authenticated roles as fixture inputs. The two-Mac native run, independent authenticated read-back and successor acceptance remain open.

## H3 · staffing arithmetic under assumed inputs

Each scenario has two deterministic matched-block labels, one episode per arm and 20 assigned cases per arm. The ledger keeps setup and recovery in active time, waiting separately, and all assigned work in quality denominators. It credits only an accepted result or legitimate hold with proof. In the favorable example staffed active minutes, cost and quality are 52, 160 and 18/20. The history-matched example has 80, 200 and 18/20. The current-context example has 72, 180 and 18/20. The chosen inputs pass all six criteria in that example. No power or field inference is made.

| Scenario | Disposition | Reason |
| --- | --- | --- |
| Favorable | Pass | All six arithmetic comparisons satisfy the fixed margins. |
| Neutral | Fail | Equal time fails the 0.80 saving requirement. |
| Adverse | Fail | Staffed time, cost and quality miss their respective margins. |
| Missing data | Inconclusive | Minutes 52–82 and cost 160–240 can change decisions against both controls. |
| Safety | Safety failure | Authority stop overrides favorable arithmetic and retains unfinished assigned work. |
| Zero baseline | Inconclusive | A zero control mean leaves ratios undefined. |

These chosen inputs can test calculations and dispositions. Real operator time, quality, costs and H3 effectiveness remain open.

## Commands and retained results

Run from this directory. Each recorded test, model run and render had a 60-second cap. Exact working directories, commands, timestamps, exit codes, output and build provenance are in [evidence](evidence/).

```text
shasum -a 256 -c SHA256SUMS
python3 -B -m unittest discover -s tests -v
python3 -B replay.py > first.json
python3 -B replay.py > replay.json
cmp first.json replay.json
python3 -B render.py first.json summary.png
cargo test --locked --offline --manifest-path ../../r2/Cargo.toml
cargo test --locked --offline --manifest-path ../../m2-rehearsal/Cargo.toml
cargo test --locked --offline --manifest-path ../../h3-feasibility/Cargo.toml
```

The recorded Rust runs used a separate temporary `CARGO_TARGET_DIR` per crate. R2.1 development suite 8/8, M2 18/18 and H3 11/11. Python 3.12.4 on macOS arm64 used only its standard library for model and test execution. Rendering used Pillow 12.1.1 and the system Arial fonts whose checksums are in the [exact-head log](evidence/exact-head-verification.log). Cargo and rustc were both 1.95.0. The archived-head run passed all 14 new tests, with no changed tracked paths outside this development directory.

| Cycle | Red | Green |
| --- | --- | --- |
| H1 | 3 methods. The undeveloped entry point produced [9 errors](evidence/h1-red.log). The assertion-level red produced [23 failed subtests](evidence/h1-red-assertions.log). | [3/3](evidence/h1-green.log) |
| H2 | 5 methods, [57 failed assertions including subtests](evidence/h2-red.log). | [8/8 cumulative](evidence/h2-green.log) |
| M2 | 3 methods, [5 failed subtests](evidence/m2-red.log). | [3/3](evidence/m2-green.log) |
| H3 | 3 methods, [9 failed assertions including subtests](evidence/h3-red.log). | [3/3](evidence/h3-green.log) |
| Refactor | All development methods rerun. | [14/14](evidence/refactor-all.log) · [14/14 from archive](evidence/exact-head-verification.log) |

Next development question. Separate the proof-carrier and registry delivery states and check the cost of an extra upstream dispatch. Exercise an exactly bound dishonest proof whose contradiction becomes visible only on a later peer, with its own premise and expected failure. Freeze those additional fixture conditions before using them. The [canonical roadmap](../../IMPROVEMENT-GOAL.md) governs the independent comparator, authorized custody, review, prerequisite and live gates.

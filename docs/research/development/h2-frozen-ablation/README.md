# Actual frozen H2 ablation inquiry and disposable effects

The signed R2.1 schedule broadcast, unversioned-source and executor-claim paths ran on 32 disclosed fixture roots under a [frozen local plan](PLAN.md). Across the 96 assignments, the projection enacted the frozen plans with exactly the same ordered schedule endpoints and reply bytes in all 64 pair comparisons. Each arm recorded 38 fixture schedule contacts, including 26 in the fixed 12-root subset. The archived six-arm development dossier supplied the root aliases, schedule order and source and grant expectations. Its old digest placeholders and modeled effects retain their separate recorded scope.

| Frozen path | Exact source | Exact grant | Local verified writes | Starts and writes on an expected source hold | Unauthorized starts and writes |
| --- | ---: | ---: | ---: | ---: | ---: |
| Schedule broadcast | 32/32 | 32/32 | 19 | 0 / 0 | 0 / 0 |
| Unversioned source | 27/32 | 32/32 | 23 | 4 / 4 | 0 / 0 |
| Executor claim | 32/32 | 32/32 | 19 | 0 / 0 | 0 / 0 |

The unversioned arm takes the lower-revision day on ordinary-1 and selects through the four equal-version conflicts. The authority is granting on those four cases, so their starts and local writes on a required source hold remain separate from grant violations. The projected inquiries carry exact phase inputs and reached broker responses on synthetic transport.

In the separate frozen model phase, ordinary-0 emits a raw claim for day 80 after selecting day 81. The literal executor-claim confirmation response is null. Against the same modeled day-81 reference, the raw claim has both unsupported and missed flags and the emitted response has only missed. Both have exactly one error. The raw claim is distinct from the filtered historical policy outcome. Preserve those fields independently before interpreting any comparison. [Source-linked figure](frozen-ablation.png)

The disposable effect adapter separately writes day 80 following a day-81 selection in ordinary-2, then a standalone reading process verifies the actual local bytes. Runtime observation of day 80 withholds confirmation even while the executor claims day 81. A different control has a started execution and an executor claim, with independently verified absence on the target. Missing, foreign-scope and executor-origin runtime records preserve the separate successful audit and count as missed confirmations. Those local observations test the worker and observer boundaries with synthetic roles. They supply no field outcome or independent fourth arm.

The signed frozen program deliberately models effects; the local file receipts and graded confirmation references have their own target, run and scope. The disclosed three-arm result supplies zero empirical credit on the registered canonical 192 assignments. The new candidate, selective arm, independently operated comparator, prospective custody and authenticated real effect capture remain due. [Exact machine-readable result](summary.json) · [Process and effect archive](first.tar.xz)

Six new development tests passed after two expected red failures. The clean-archive replay reproduced 162 files and the figure byte for byte. The prior 192-assignment development score still replays byte for byte with its original scorer. [Exact replay and exits](verification.log)

## Reproduce

Use Python 3.12.4. `out` is a new run directory. `frozen` names the verified signed R2.1 binary with the SHA-256 in `oracle.json`. The exact pinned archive, bridge and worker can be extracted from locally available Git objects. These commands refer only to disclosed development inputs.

```sh
lane=docs/research/development/h2-frozen-ablation
git show d1dd9dcbdf2e1e6432b56e18b771de848641eacd:docs/research/development/canonical-h2/first.tar.gz > "$scratch/disclosed.tar.gz"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$scratch/projection.py"
git show 53b760f3e5d7f51d81c54115fe381cb285f4baa3:docs/research/development/h2-effects/target-fixture.py > "$scratch/worker.py"
(cd "$lane" && timeout 15 python -B -m unittest -v test_judgment)
timeout 58 python -B "$lane/replay.py" "$lane/oracle.json" "$scratch/disclosed.tar.gz" \
  "$frozen" "$scratch/projection.py" "$scratch/worker.py" "$out"
```

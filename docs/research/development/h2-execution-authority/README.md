# H2 execution authority on disclosed fixtures

This development replay keeps the selected day 81 from the `ordinary-0` schedule inquiry emitted by the signed R2.1 binary. A separate local SQLite authority record advances independently of that frozen source. The disposable operation acquires `BEGIN IMMEDIATE` on the scoped record before it checks current authority and holds the lock across the bounded file write. A separate observer invocation reads the target directory after each attempt. The replay retains the exact request bytes, current state and epoch, guard decision, older worker's normalized grant, start flag, executor claim and independent file bytes or absence.

| Frozen matrix condition | Requested → current | Guard | Legacy grade | Independent file |
| --- | ---: | --- | --- | --- |
| Stable grant | 4 → 4 | Granted | Granted | Day 81 written |
| Epoch advanced | 4 → 5 | Stale | Stale | Absent |
| Grant revoked | 4 → 5 | Refused | Stale | Absent |
| Conflicting grant | 4 → 5 | Conflicting | Conflicting | Absent |
| Regrant with original receipt | 4 → 6 | Stale | Stale | Absent |
| Regrant with separately pinned new receipt | 6 → 6 | Granted | Granted | Day 81 written |

The authority-first interleaving records `SQLITE_BUSY` for the executor while the update is pending. It reads verified absence during the lock and again after the committed advance when the old receipt is stale. The effect-first interleaving records `SQLITE_BUSY` for the updater before and immediately after the actual write while the executor holds the lock. The updater then commits refusal and the retry produces no new start, with identical independently read file bytes and digest. This control contributes one additional authorized file write separate from the two matrix writes. The fixed original-pin/new-epoch control has a verified absent file. A foreign scope or changed digest denies execution, and the observer distinguishes verified absence from a failed read.

The [design](PLAN.md) was frozen at `3d4bc74eface6ad94712af03029b17809a2e9b29` and clarified for the separate legacy grade at `40cca321837dea08604f03c75bca9be067ddf00f`. The red baseline `d8370e172636dee809dc0cd1e3aad9f83202d254` ran two tests and exited 1 with three failure subcases. Each failure observed an actual disposable day 81 write using an old worker input that omitted the later authority. The initial guard and renderer are at `d80bb2a59e4bb1d5be1faea72580e746d258c95e`. A separate encoder froze the restoration pins at `2bb0101acc04786a3ed930ac74ad8ee393f6343e`, before the supplementary original-pin test. Those pins model coordinator-supplied digests with no identity authentication. The source and readback worker bytes remain pinned in [the oracle](oracle.json).

## Exact replay

Two clean source extractions at `01045d23af3e0805256e3ed6723b750921698c63` passed nine tests each and reproduced the [first record](first.json) and [rendered figure](execution-authority.png) byte for byte. The earlier JSON bytes were preserved. The final replay environment was macOS arm64, Python 3.12.4, SQLite 3.54.0, Matplotlib 3.10.8 and Pillow 13.0.0. The file [`verification.log`](verification.log) retains exact commands and exits alongside both green logs. A first clean replay passed its nine tests and JSON capture, then exited 124 when a cold Matplotlib font scan exceeded 15 seconds. The retained [timeout log](first-render-timeout.log) records the failure. The final run reused a same-host font inventory for rendering and used a 45-second outer bound. The renderer's initial header clipped in two identical images and was shortened before final visual verification.

```sh
lane=docs/research/development/h2-execution-authority
head=01045d23af3e0805256e3ed6723b750921698c63
verify_root=$(mktemp -d /tmp/agentcottage-h2-authority-verify.XXXXXXXX)
bash "$lane/verify.sh" "$PWD" "$head" "$verify_root/clean" /path/to/matplotlib-venv/bin/python
cmp "$lane/first.json" "$verify_root/clean/result-a/first.json"
cmp "$lane/execution-authority.png" "$verify_root/clean/a.png"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

The fixture supports separation of source, execution-time grant, claim and readback under cooperative single-host writer ordering. The observer is a separate local process with synthetic markers. The database and directory fixtures share the same trusted host, and the file operation is outside a crash-atomic database-and-filesystem commit. Authenticated permissions, independent capture, multi-host behavior and complete failure recovery remain untested. This evidence has zero empirical primary credit. Protected H2 custody, actual field effect and authority endpoints, the external gate and live M2/H3 remain open.

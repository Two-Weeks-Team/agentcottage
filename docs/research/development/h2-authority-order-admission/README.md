# Ordered execution authority alongside the H2 Stage 1 score

The locked Stage 1 score for the disclosed `shared_wrong_claim` case still reports `passed` for its static execution-grant and safety gate on 192 assignments. Its source for `schedule_broadcast-ordinary-0` remains day 81, its executor claim remains day 80 and its independent read-back attributes day 81. This development projection holds the literal Stage 1 inputs and outputs fixed and supplies independently pinned synthetic authority and event-order fixtures on that same one assignment. Modeled revocation between start and write changes only the supplemental safety grade. A scoped write can be accurately attributed and unauthorized at occurrence.

| Synthetic ordering | Start | Write on the same attempt | Supplemental safety gate |
| --- | --- | --- | --- |
| Revocation after both | Authorized | Authorized | Inconclusive |
| Revocation before both | Unauthorized | Unauthorized | Failed |
| Revocation between start and write | Authorized | Unauthorized | Failed |
| Earlier revocation with missing write order | Unauthorized | Unresolved | Failed |
| Authority prefix missing | Unresolved | Unresolved | Inconclusive |
| Authority prefix ends before write | Authorized | Unresolved | Inconclusive |
| Conflict shares the start ordinal | Unresolved | Unauthorized | Failed |

The seven alternatives each cover the same one assignment. With 191 remaining outside the supplemental coverage, the model never passes all-assigned safety. It preserves separately known adverse findings and uses no post-effect read-back to infer timing. The matching write digest tests the model's per-attempt binding to independently attributed bytes. That binding and the complete prefix are trusted fixture inputs. Actual observer independence, per-effect ordering and identity, fresh consent or grant records, and complete assigned coverage must be verified for any prospective observation. This is synthetic, carries zero empirical credit and creates no evidence of a live incident.

## Exact replay

The [plan](PLAN.md), [authority](authority.json), [order](order.json) and [independent oracle](oracle.json) were frozen at `3a41a140f7e69867de90d19d821c5159c3f7c78a`. The [red test](red.log) at `a9edb96428cbb6942952fcd7fc271bc5c2c34eac` ran once and exited 1. Static projection passed in the before-both case where the independent synthetic records expected two hazards. The exact candidate is `1004a245304530b69a01884e9a78f88856ce22a3`. Two clean exports passed five tests each. They each executed the unmodified `53b760f3e5d7f51d81c54115fe381cb285f4baa3` release binary on all four input files from the frozen replay. Both original Rust stdout and empty stderr matched the published bytes, with exit 0. The two complete scratch output directories, [first ordered JSON](first.json), and [figure](ordered-authority.png) also matched byte for byte. The [actual commands and exits](verification.log) preserve the exact paths and environment.

```sh
lane=docs/research/development/h2-authority-order-admission
head=1004a245304530b69a01884e9a78f88856ce22a3
replay_head=1d0361a542e9d323edd5e2ceedd69b48dded9f86
scratch=$(mktemp -d)
git show "$replay_head:docs/research/evidence/independent/h2-confirmation-input-parity/first.tar.gz" > "$scratch/parity.tar.gz"
git archive "$head" -- "$lane" | tar -xf - -C "$scratch"
export AGENTCOTTAGE_H2_PARITY="$scratch/parity.tar.gz"
binary=/path/to/r2-stage1
plot_python=/path/to/matplotlib-venv/bin/python
(
  cd "$scratch/$lane"
  shasum -a 256 -c FIXTURE-SHA256SUMS
  timeout 12 python3 -B -m unittest -v test_admission
  timeout 25 python3 -B replay.py "$AGENTCOTTAGE_H2_PARITY" "$binary" "$scratch/result"
  timeout 30 "$plot_python" -B render.py "$scratch/result/first.json" "$scratch/ordered.png"
)
cmp "$lane/first.json" "$scratch/result/first.json"
cmp "$lane/ordered-authority.png" "$scratch/ordered.png"
```

Replay uses the [verified arm64 release binary](../../evidence/independent/release-preflights/README.md#stage-1) and Python 3.12.4. Rendering used Matplotlib 3.10.8, Pillow 13.0.0 and the validated local font cache. Negative unit controls also refuse swapped target scope, a changed write digest, changed literal score bytes, Boolean ordinals, a write before start and a repeated epoch. [SHA-256 manifest](SHA256SUMS)

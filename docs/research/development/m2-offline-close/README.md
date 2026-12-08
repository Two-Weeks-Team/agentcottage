# M2 offline request closure before route restoration

This development check qualifies evidence for the existing proposed M2 run order. It uses sixteen synthetic records and emits no start. The [frozen plan](PLAN.md), [fixture](fixture.json) and [literal oracle](oracle.json) were pinned at `fe4f26ce3a52cd9b393f70b3d64a4a0695621de2` before comparison. The exact [result](first.json) and figure come from `aba805c4bacfe4f47ff754330efee06ee4b20cb3`. Source digests and original actor and device gates remain separate. [Native run-order draft](../../M2-RUN-ORDER-AMENDMENT-DRAFT.md)

| Fixture result | Count | Preserved distinction |
| --- | ---: | --- |
| Qualified fixture | 3 | Independently modeled definitive non-delivery, durable cancellation, or terminal transport expiry; each precedes route restoration and has a fresh unused-journal observation. |
| Await reconciliation | 12 | Missing or insufficient closure, wrong request or recorder, restoration before proven closure, an interval touching restoration, or a fresh-journal check that fails scope or baseline. |
| Halt with a committed start | 1 | The same journal reports a committed start while closure is pending. The start digest stays in the result. |

The first red treated a transport timeout and an apparently reserved journal as sufficient. It failed fourteen test assertions. The final archive passed three unit tests, including all sixteen frozen outcomes and an independent pointwise comparison of 100 inclusive interval pairs. The first JSON and PNG reproduced byte for byte. [First red](red.log) · [Exact commands and exits](verification.log)

The project-internal reviewer reproduced the frozen outcomes, interval comparison and first figure at `2026-12-08T05:20:01Z`. It independently counted 15 strict interval relations and 85 unresolved or reversed relations in the `before` check. The review found zero Critical, Important or Minor issues in the modeled scope. [Exact independent review](../../evidence/independent/m2-offline-close-review/REVIEW-RESPONSE.json)

![Synthetic M2 submission, terminal, restoration and journal intervals show qualification, reconciliation, or halt](offline-close.png)

Terminal status applies to the exact offline request and must be observed independently before restoration. A local wall-clock reading or control mutation receipt leaves the transport question unresolved. The fresh journal observation is a separate requirement, and a stored start has a distinct halt disposition. The fixture assumes a common clock and modeled recorder identities and durable no-later-delivery coverage. The paired run would still need independent authentication and real route coverage, actual enrolled journals, the active signed epoch and lease, authenticated receiver startup, and the one-effect, recovery and successor evidence. The existing coordinator verified no new usable paired-M2 authorization reference in the records consulted at `2026-12-08T05:16:10Z`. No remote device state, real role or operation is represented in the synthetic results. [Admission scope](../../evidence/independent/m2-offline-close-review/ADMISSION-RESPONSE.json) · [Prior delayed-processing evidence](../../evidence/independent/m2-native-run-order/README.md)

## Exact replay

Run from this repository with Python 3.12.4. The renderer uses Matplotlib 3.10.8 and the existing local font inventory.

```sh
set -eu
lane=docs/research/development/m2-offline-close
head=aba805c4bacfe4f47ff754330efee06ee4b20cb3
scratch=$(mktemp -d)
git archive "$head" -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
cd "$scratch/$lane"
timeout 12 python3 -B -m unittest -v test_audit
timeout 12 python3 -B replay.py > "$scratch/replay.json"
cmp "$scratch/replay.json" first.json
timeout 45 python3 -B render.py "$scratch/replay.json" "$scratch/replay.png"
cmp "$scratch/replay.png" offline-close.png
```

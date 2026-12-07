# H1 consumed response and terminal admission

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) is `f48b7c8`. The public test
definition is `612eb49` with the broker signature serializer
correction at `bed2008`. Implementation
`f6b3b69b5f45b1e0b01bae5126b89b63317d4c81` follows the reviewed
[transport gate](../h1-transport-coverage/DISPATCH-ORDER.md) at
`243eefdf685aa60286eedc59ba8f45d40f1b287b`.

The new entry point requires transport coverage and the independently
signed source transcript. The source scope commits to the assigned run
matrix, broker roster and transport scope. The verifier checks each
authorized in-episode request against the exact endpoint reply, normalized
input at the common adapter boundary, and terminal scoped to the source
and grant decision. The successful terminal requires an observed zero exit
and empty stderr. An authenticated unrecorded reply stops the inquiry and
requires an observed failed process without a terminal or source credit.
The [modern wire disposition](MODERN-WIRE.md) also checks the exact raw
startup and projected child input for the two current Rust stream arms.

| Control | Observed result |
| --- | --- |
| Complete public four-arm intake | 96 physical attempts, 94 authenticated policy replies and 48 admitted process transcripts. The generated candidate outcomes were 12/12 exact. The other 143 assigned profiles lack measurements. |
| Re-signed submitted source substitution | The prior transport-only command reported 11/12. The new gate retained all 96 attempts and withheld the score with a terminal mismatch. Both independent source and transport evidence stayed byte-identical. |
| Signed transcript substitutions | Altered consumed bytes, moved endpoint reply, foreign terminal case, terminal from a failed process, and absent process record each withheld the score with a separate finding. An observer identity reused from the meter refused with exit 2 and empty stdout. |
| Empty, timeout and an unrecorded reply | All 96 attempts were retained. The empty and timeout normalized through the existing decoder. The candidate's stopped inquiry retained its unresolved source, with no paired comparison. |
| Two disposable Rust processes | The candidate and schedule broadcast each emitted one scheduled dispatch and selected day 80 after the authenticated response passed through the adapter. The current intake accepted their raw startup, child input and terminals alongside 46 generated companion transcripts. Changing the projected child input alone withheld the score. |

The [source fixture archive](first.tar.gz) retains the input and result
bytes and the [process archive](actual.tar.gz) includes exact child
startup, dispatch, adapter input, projected child input, terminal and
stderr. [Verification transcript](verification.log) · [Old gate observation](red.log)

These records use public routes and fixture keys. The two subprocesses
establish that the added common adapter boundary works on a disposable
one-route case. The independently operated comparator, exact executable
and adapter capture provenance across all arms, trusted real route and
nonce custody, startup proof inventory, sealed evaluation, native M2
receipts and live H3 measurements remain open. The source join adds
inquiry evidence. Execution authorization and the target's effect still
require their separate receipts.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0. Run from
the exact evidence archive with the pinned public transport fixture.

```sh
study=docs/research/development/h1-source-admission
archive=docs/research/development/h1-transport-coverage/dispatch-first.tar.gz
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/source-reference" "$out/process-reference"
tar -xzf "$study/first.tar.gz" -C "$out/source-reference"
tar -xzf "$study/actual.tar.gz" -C "$out/process-reference"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
timeout 55 python3 -B "$study/replay.py" "$bin" "$out/source" "$archive"
timeout 55 python3 -B "$study/process_replay.py" "$bin" "$out/process" "$archive"
diff -qr "$out/source-reference" "$out/source"
diff -qr "$out/process-reference" "$out/process"
```

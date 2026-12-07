# Streamed H1 budget with preparation charges

Development evidence · 2026-12-07

The [protocol](PLAN.md) and [upstream fixture](upstream.fixture.json)
were registered at `283bb8f`. The clean implementation was
`d8a14e4cdfff4c8864ababcd9362a76966a15d63`.

The compiled candidate and schedule-broadcast control ran in separate
processes using the same pinned authorized directory, trust document and
broker replies. Each role block ran all sixteen relay placement masks
and one no-proof control. A full repetition comprised 51 paired cells
and 1,224 scoped child invocations. The broker supplied the observed
dispatches and the policy supplied its own ordered attempts. The Rust
auditor matched their request IDs, resolved allocations, and separately
charged the assigned preparation and relay events.

Both arms made 12/12 exact source decisions in every one of the 51 cells.
With two missing first proofs and valid second-route proofs, the
candidate used 18 contacts against 26, a 30.8% reduction. A separately
charged preparation contact took that same result to 19 contacts and
26.9%. With no proof on any relay, full inquiry used 26 and preserved
12/12 accuracy.

| Assigned preparation contacts | Largest count of first proof misses that met the gate | Passed of 51 paired cells |
| ---: | --- | ---: |
| 0 | 2 | 33 |
| 1 | 1 | 15 |
| 2 | 0 | 3 |
| 3 | No passing cell | 0 |

The first added contact is a timed-out acquisition. The next is its
successful retry. The last is a separate relay. These are assigned
synthetic charges and the experiment varies them over the same transport
captures. All 204 profiles are retained, including 153 budget misses.
Dropping a metered dispatch or a retry allocation caused exit 2 and
empty stdout. [Raw inputs, captures and accounting](first.tar.gz)

![H1 charged contacts by missing first proof replies and preparation charges](charged-contacts.png)

The scoped result supports the 30% budget only within the measured
combination of proof availability and preparation charges. It assumes
current authority and full delivery of the ordinary route receipts in
this public fixture. Fresh sealed cases, separately authenticated
capture, the remaining comparison arms, native M2 and real H3 remain
open. The exact H1 response correction and earlier H2 snapshot were
independently reviewed at
`f8d2b92:docs/research/evidence/independent/h1h2-correction/README.md`.
This new metered replay has its own evidence head.

## Reproduce

Run from the exact evidence archive on macOS with the installed process
sandbox, Rust and Cargo 1.95.0, Python, cryptography 48.0.0 and `jq`.
Use Matplotlib 3.10.8 for the plot.

```sh
study=docs/research/development/h1-stream-ledger
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
sh "$study/replay.sh" "$out/first" "$out/target/debug/agentcottage-research"
diff -qr "$out/first" "$out/reference"
python3 "$study/render.py" "$out/first" "$out/charged-contacts.png"
cmp "$out/charged-contacts.png" "$study/charged-contacts.png"
cmp "$out/charged-contacts.tsv" "$study/charged-contacts.tsv"
```

The exact archive passed 42 locked R2 tests, Rust format and strict
offline Clippy. All first and repeated captures and accounting files
matched byte-for-byte. The plot and the table also matched independently
rendered repeats. [Red test](red.log) · [Verification](verification.log)

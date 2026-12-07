# H1 transport dispatch order and ledger integrity

Prospective review disposition · 2026-12-08

Exact-head review of `dd5f82e028a369d8374ffcb0aab15e492ba923f5`
found that independently signed streams could order a request and
its retry differently while the nonce and raw bytes still matched.
Keep that implementation and first evidence reproducible in its
original version.

In the new transport format, an attempted observation binds its
independently observed dispatch ordinal and phase. The observer
records the ordinal at the addressed send boundary, across both
channels for the same run and phase. The observation timestamp is
the boundary timestamp for that disposition. The stream index
orders the observer entries within one channel. Verify increasing
per-run, per-phase ordinals in each signed channel stream and
time consistency across the streams. Match each ordinal and phase
to the authenticated request and cost row. An order discrepancy
retains the authenticated addressed attempt and blocks comparative
output. A cancellation or pending disposition has no dispatch
ordinal. The current public fixture uses generated observations.

If a signed bundle has a transport discrepancy and an independent
semantic policy or ledger defect, keep both findings. Validate the
submitted ledger even when it cannot produce a comparative report.
Retain the transport observations and a separately typed invalid
ledger disposition. The historical command and a structurally invalid
bundle with otherwise matching observations keep their prior refusal
classification.

Exercise signed observer reordering, an independently stated ordinal
that contradicts the launched sequence, and a jointly omitted charge
bundle with invalid allocation. Preserve the matched, joint omission,
pending and closed-empty results and replay all historical controls.

## Corrected public fixture result

Implementation `bed94e2088b5730acd093f1caa6a8fae71ed94be` uses v2
transport observations and the v2 observer signature domain. The
same closed-stream commitments now include phase and a separate
dispatch ordinal. Dispatch timestamps can tie. The ordinal orders
those attempts. The verifier checks each channel's stream order
and compares neighboring observed times across channels in the
same run and phase.

The original scorer emitted a partial score when the two preparation
contacts appeared reversed. The corrected control preserves all 96
independently observed attempts and reports a dispatch-order conflict.
The replaced ordinal and replaced phase also withhold the score
with 96 observed attempts. The signed mixed control preserves its
two omitted attempts and reports the invalid allocation independently.
The validation-only path runs the existing structural checks without
evaluating comparative outcomes on a transport discrepancy.
[Legacy red result](dispatch-red.log) · [Corrected raw fixture](dispatch-first.tar.gz) ·
[Verification](dispatch-verification.log)

The first v1 evidence remains at `dd5f82e`. The v2 fixture and both
historical sides of the check use public requests and generated keys.
Neither ordering comparison establishes actual capture coverage or
exclusive routing in an operational environment.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0 from
the exact corrected evidence archive.

```sh
study=docs/research/development/h1-transport-coverage
out=$(mktemp -d)
shasum -a 256 -c "$study/DISPATCH-SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/dispatch-first.tar.gz" -C "$out/reference"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 50 python3 -B "$study/dispatch_replay.py" "$out/target/debug/agentcottage-research" "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```

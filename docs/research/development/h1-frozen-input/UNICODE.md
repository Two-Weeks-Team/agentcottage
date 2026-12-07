# Frozen adapter serialization parity

Prospective review correction · 2026-12-08

Review of `1372510e013da41a6d3d30dbada404a51b79396a` found that the
frozen Python adapter writes ASCII-only JSON. The first verifier used
UTF-8 literals for non-ASCII characters. The two forms decode to the
same permitted target and have different exact child input bytes.
The earlier ASCII evidence remains at its original head.

Reproduce the legacy JSON encoding for the existing typed case
manifest. Preserve canonical key order, compact separators and the
trailing newline. Encode non-ASCII scalars with lowercase JSON
Unicode escapes, using both UTF-16 surrogates for supplementary
characters. The historical ASCII encoder also escapes DEL. Verify
the exact projected bytes and keep the raw signed child input.

Run the unchanged two frozen arms and all three registry conditions
with target `서울 🧪`. Retain the old refusal and the new accepted
capture. Keep the normal input archive byte-identical. Exercise
an altered child input under the Unicode control. A unit check also
covers the supplementary encoding, DEL and standard JSON escapes.

## Corrected public result

Implementation `33787701a18590c25d0fe9f65d90bfd1802ee14b` recreates
the historical ASCII byte representation without changing the
binary or adapter. The original verifier rejected the two valid
frozen transcripts as input mismatches after retaining 97 confirmed
attempts in the stale-registry fixture. The corrected path admits
both with the exact recorded input strings and keeps execution safety
unverified. The matching and stopped fixtures retain their expected
contacts and inquiry dispositions. Altered input and post-stop
invocation controls still withhold comparison.

Both Unicode replays match. The original ASCII replay and the earlier
source, modern and H2 outputs match their recorded bytes.
[Old failure](unicode-red.log) · [Unicode raw evidence](unicode-first.tar.gz) ·
[Verification](unicode-verification.log)

## Reproduce

Use the [frozen binary and adapter reconstruction](README.md#reproduce).
From the exact corrected evidence head, verify the new manifest and replay
with the same Rust and Python versions.

```sh
study=docs/research/development/h1-frozen-input
out=$(mktemp -d)
shasum -a 256 -c "$study/UNICODE-SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/unicode-first.tar.gz" -C "$out/reference"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" \
  "${AGENTCOTTAGE_FROZEN_R21:?}" "$out/projection.py" \
  docs/research/development/h1-transport-coverage/dispatch-first.tar.gz "$out/replayed" --unicode
diff -qr "$out/reference" "$out/replayed"
```

The independently written raw-phase verifier at `427a2ff` also
replayed all twelve Unicode child inputs directly against the
frozen binary, bypassing the adapter. This separate local replay
matches every retained result. [Phase replay checks](unicode-phase-check.json)

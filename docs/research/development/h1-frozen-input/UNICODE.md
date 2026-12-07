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

# Pinned streamed inquiry session

The process transport review in
`d2bb763:docs/research/evidence/independent/h1-stream-pr15/README.md`
demonstrated that changing a start frame's reachability
could remove a governing route from the outcome and contact count.
The same frame currently supplies both trust bytes and their pin.
The receiver can verify consistency of that pair. A separate source
for the expected pins is required for the next sealed comparison.

## Development requirements

- Use a new development entry point with the selected arm and expected
  directory and trust hashes supplied as distinct launcher arguments.
  The first broker frame carries exact UTF-8 bytes of the public
  directory and trust documents. The receiver checks the bytes directly
  against the launcher pins before dispatch. Pinning the directory
  binds the ordered eligible route set, current action fields, local
  closure and case ID. Temporary response failure stays a wire reply
  on the committed route. Keep the original development entry point
  and frozen first transcripts available at their existing versions.
- Confirm that a pinned startup with authentic receipts exercises the
  existing policy unchanged. Reject substituted directory or trust
  bytes, malformed launcher arms and broker-supplied overrides before
  any dispatch. A real unavailable response on a still-eligible route
  remains charged and visible and can force abstention.
- Emit deterministic records for the local CLI. Keep the actual
  independently chosen pins, signed roster preparation, operator
  enrollment and source-controlled external authority as open
  requirements before custody. The launcher in this run is controlled
  by the development harness. SHA-256 establishes equality to the
  supplied bytes. Provenance still depends on who controls the pins.

## Order and stop conditions

1. Register startup and dispatch regressions against a failing test
   scaffold. Exercise changed reachability and trust bytes with the
   expected pins held fixed. Require empty stdout for those changes.
2. Implement pinned startup through the same policy and response parser.
   Run bounded locked R2 tests and strict Clippy with Rust/Cargo 1.95.0.
3. Preserve the first CLI tape, byte-identical replay, and independent
   old-transport replay. This local synthetic work supplies no measured
   field registry reliability, M2 observation, H3 episode or new sealed
   result.

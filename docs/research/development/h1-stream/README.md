# Streamed development inquiry transport

This milestone addresses the ahead-of-contact disclosure concern from the
[exact witness preparation review](../h1-witness/README.md#review-follow-up).
The [development protocol and tests](PLAN.md) were pinned at `d720522`.
The tested implementation is `639eb3c9496f66ee3aa5a87a18c0b71f3463a5dd`,
based on the witnessed privacy-fix review snapshot `6adca24`.

## Boundary

```text
broker holds the private synthetic replies
  start: public directory, selected arm, pinned trust bytes
  dispatch: next authorized route and ordinal
  reply: only that contacted route, the same ordinal and its response
  finished: source, grant, attempts, unavailable routes and proof checks
```

The child command `run-resilient-stream-development` receives no case or
response filenames. Its startup type cannot contain remote receipts,
private snapshot readbacks or fault labels. It validates the directory,
dispatches and flushes each request before reading a reply, and checks that
the reply matches the exact pending route and ordinal. It verifies signed
attachments only after the contacted route delivers them. An authorization
refusal emits no dispatch. A complete coverage proof can survive an
unavailable first relay. An unavailable potentially governing response
with no complete proof instead yields an abstention. A valid explicitly
empty reply stays distinct from unavailability. Each development JSON line
has a one MiB bound. The stream reports inquiry decisions. Effect execution is a separate interface.

The synthetic broker starts the executable with a cleared environment,
separate working directory and closed unrelated file descriptors. On
this Mac the archived rehearsal also uses a per-child sandbox profile
that prohibits network operations and direct file-data reads in the
repository and the private broker directory. A controlled sibling
public-file probe read successfully, and a read of the private broker
sentinel under the same profile returned permission denied. The broker's
meter here is the sequence of actual pipe dispatches. This file-read observation covers the broker directory under the tested
process profile. The real study still needs independently controlled broker storage,
source, actor and binary provenance, separately attributable preparation
and transport capture, and all authorized independent comparison arms.

## Observed fixtures

| Condition | Result |
| --- | --- |
| Corroborated ordinary replies with valid signed proof on the second route | Candidate chose day 80 in two contacts. |
| Changed or malformed uncontacted third response | The candidate's result, proof checks and contact sequence were identical to the original run. |
| Broadcast with new governing evidence on the third route | Broadcast chose day 81 after four contacts. |
| Broadcast with malformed data on its third contacted route | The third dispatch was emitted and then exit 2 occurred. No success frame was emitted. |
| First response unavailable, valid proof on the second | Candidate chose day 80 after two contacts under the pinned coverage premise. |
| No qualifying proof, with an unavailable governing response | Four contacts and an explicit missing-evidence abstention. |
| Denied action | Zero contacts. |

The paired change/malformed probes change the broker's held response with
the previous proof commitment fixed. This deliberately artificial
noninterference test isolates timing and availability of reply bytes.
The changed new governing receipt is outside the truthful signed
snapshot premise for H1. Its scope is interference from unreleased
responses. The valid ordinary fixture supplies the source accuracy check.
Use the first [process transcript](first.json) for the source and
dispatch records.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3. The Mac sandbox probe requires
the installed `/usr/bin/sandbox-exec`. Running the replay without the
`--macos-sandbox` argument exercises the process interface without
that local sandbox evidence.

```sh
shasum -a 256 -c docs/research/development/h1-stream/SHA256SUMS
cargo test --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  stream_boundary -- --nocapture --test-threads=1
result_dir=$(mktemp -d)
sh docs/research/development/h1-stream/replay.sh "$result_dir" --macos-sandbox
cmp "$result_dir/first.json" docs/research/development/h1-stream/first.json
```

The scaffold failed all four boundary tests before implementation.
The clean candidate passed 35 R2, 18 local M2 and 20 H3 tests, strict
offline Clippy and format. The two-process outputs were byte-identical
across repeats. Earlier signed witness, request-ledger and visible R2.1
outputs also replayed. Transcripts normalize displayed paths and trailing
whitespace. [Red](red.log) · [Green](green.log) · [Exact-head verification](verification.log)

The streamed transport currently runs candidate and schedule broadcast.
Frozen R2.1, an independent comparator, and the H2 observation and effect
harness still require equivalent reviewed adapters before fresh custody.
The authorized live M2 and H3 gates remain open.

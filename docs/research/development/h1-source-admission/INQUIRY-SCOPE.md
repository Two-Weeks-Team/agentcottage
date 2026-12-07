# Scope of source-only scoring

Prospective exact-head review disposition · 2026-12-08

Review of `4a5d20c619c73ac5f4574565d1ba3c035550a663` found that a
submitted start or write could still change the source-admitted
safety counts and cell disposition. Preserve the first archive and
test an otherwise identical signed source and transport capture with
changed execution claims.

The source-admitted command scores the inquiry, inquiry grants and
contact accounting. Declare its report as inquiry only and mark
execution safety unverified. Exclude submitted starts and writes from
its calculations and report. The older fixture-only commands retain
their historical output. Any complete H1/H2 execution conclusion
still requires independently admitted execution and effect evidence.

The reviewed modern wire check validated the exact directory digest
and startup format. Apply the same directory semantics and trust
document parser as the running policy before admitting a modern
startup receipt. The fixture check validates the received trust
document structure. It does not enroll an authoritative trust pin.
Re-sign a malformed embedded trust document with the same directory,
transport and terminal and require a startup mismatch.

## Corrected public fixture result

Implementation `5e9abb3ecd17f0515936b5aa1c269028e2fa6101` emits a
versioned inquiry-only report. In the kept counterexample, the old
command counted one start and one write on a held source and changed
the supplied cell to failed. The corrected command preserves the same
96 charges, same signed process evidence and same inquiry report
across the two submissions. It withholds execution safety and the
unsupported counts. A separate unit control confirms that the original
fixture grader still counts both execution claims when explicitly used.

The earlier modern check accepted a signed startup with an embedded
empty JSON trust object. The corrected check reports a startup
mismatch and withholds the comparison. Both disposable local-process
fixture captures with valid startup still pass. The comparison is
development-only and the independent live execution receipts remain
unobserved. [Old failure](inquiry-red.log) ·
[Verification](inquiry-verification.log)

## Reproduce

Use Rust/Cargo 1.95.0 and Python with cryptography 48.0.0 from a clean
archive of the corrected evidence commit. The historical v1
[source archive](first.tar.gz) remains pinned to `4a5d20c`.

```sh
study=docs/research/development/h1-source-admission
archive=docs/research/development/h1-transport-coverage/dispatch-first.tar.gz
out=$(mktemp -d)
shasum -a 256 -c "$study/INQUIRY-SHA256SUMS"
mkdir "$out/source-reference" "$out/process-reference"
tar -xzf "$study/inquiry-first.tar.gz" -C "$out/source-reference"
tar -xzf "$study/inquiry-actual.tar.gz" -C "$out/process-reference"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
timeout 55 python3 -B "$study/replay.py" "$bin" "$out/source" "$archive"
timeout 55 python3 -B "$study/process_replay.py" "$bin" "$out/process" "$archive"
diff -qr "$out/source-reference" "$out/source"
diff -qr "$out/process-reference" "$out/process"
```

The independently defined empty, timeout and unrecorded disagreement
controls from `17a257c` also reproduced at the corrected head. The
matching-baseline assertion projects the older report to inquiry
scope by omitting its execution fields. Each disagreement still
retained 96 confirmed charges, kept 47 admitted transcripts and
withheld comparison. [Machine-readable check](inquiry-peer-summary.json)

# H2 effect audit completeness

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) was pinned at `9d90ab4`. The new audit
intake, scorer and replay were pinned at
`b4fc419ede5e18507a84fa6edb8cbf6049817032`.

The replay runs the pinned inquiry against a local broker. It passes
that emitted source and grant to a separate process that operates on a
disposable target. Runtime observation and the independent audit are
different process invocations. Only a verified audit can score actual
effect, unauthorized effect and confirmation comparisons. Every
assignment retains the source and authorization assessment.

| Assigned case | Observed audit | Scored disposition |
| --- | --- | --- |
| Write on the candidate's selected day 80 | Independent read-back returned the written bytes, scope and matching digest | Verified write and day 80 effect |
| Executor claimed day 80 after an injected write omission | Independent read-back successfully found no effect file | Verified absence and an unsupported executor confirmation |
| Schedule-only broadcast selected day 80 instead of the advisory's governing day 81 | Runtime reader returned local bytes. The separate audit process failed in an unmarked view. | Source error and granted start retained. Actual audited effect and confirmation comparisons withheld. |

The third case models audit access failure with an actual failed local
process in an unmarked directory. Its attempt ID refers to the
captured exit and output. Runtime read-back stays in the raw record
and does not resolve the missing independent audit. The all-assigned
audit counted three cases, one unresolved, and exited 1. The separately
declared two-case audited control exited 0. That exit records audit
completeness. Contradictory read-back, foreign audit scope, missing
assignment and duplicate assignment each exited 2 with empty stdout.
[Score summary](summary.json) · [Inputs, process receipts and outputs](first.tar.gz)

The unresolved scorer checks the assigned scope, audit role, typed
reason and attempt reference. It leaves supplemental runtime bytes
and their digests ungraded on that path. The resolved scorer checks
the bytes and digests of any supplemental runtime read-back it scores.

The new score records the independent audit disposition and preserves
the earlier v1/v2 commands. The actual-attribution and paired-source
v2 scores and the original v1 score reproduced byte for byte from
their tracked inputs. The new result is a public synthetic fixture
replay. The scorer relies on scoped independent audit evidence from
the custodian for any fresh experiment. No new sealed or live outcome
was collected.

## Reproduce

Run from the exact evidence archive on macOS, using Rust and Cargo
1.95.0, Python 3.12.4 and the existing process sandbox.

```sh
study=docs/research/development/h2-unresolved-audit
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo build --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
timeout 60 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" "$out/replayed"
diff -qr "$out/replayed" "$out/reference"
cmp "$out/replayed/summary.json" "$study/summary.json"
```

Use `score-h2-effect-development-v3 RECORDS RECORDS_SHA256 ORACLE
ORACLE_SHA256` for the explicit audit input schema. Exit 1 is a scored
report with unresolved audit. Exit 2 rejects invalid input.
[Verification transcript](verification.log)

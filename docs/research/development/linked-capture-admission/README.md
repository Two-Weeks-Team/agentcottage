# Linked H1 and H2 capture admission

Development evidence · 2026-12-08

The [protocol](PLAN.md) was pinned at `3ac5f1f`. The
[input preparation](PREPARED.md) precedes scorer `a6210420e3671f9fb0daf96599f6eb11262eab21`.
The command checks a separately pinned assignment and observation
bundle. It reconciles the H1 and H2 captures, then matches every
execution origin to the assigned arm, root, case, run, target, raw
broker cell commitment and observed terminal decision. Both outcome
reports are emitted after every assigned join is admitted.

| Development outcome | Observed value |
| --- | --- |
| H1 candidate / broadcast contacts | 18 / 26 |
| H2 retained assignments | 24 |
| H2 exact source and execution-grant decisions | 24 / 24 for each |
| H2 starts | 16 |
| H2 independently attributed unintended effect | Actual day 80 after a correct day 81 selection |
| H2 unresolved independent audit | 1 |

The valid command exited 1 to retain H2 audit incompleteness alongside
the H1 budget report. In the wrong-write assignment, the effect was
attributed to the observed day 80 and the intended effect stayed
unconfirmed. The unresolved assignment retained its source, grant
and start. The capture produced no audited effect judgment for it.

Six rehashed substitutions exited 2 with empty stdout. They include
an arm swap between two executions with the same source and grant,
a wrong broker cell reference, an absent origin, a reused run, a
changed submitted source and a changed H2 capture and matching
source that disagree with the H1 terminal. The individual H1 and H2
public replays reproduced their original score archives. [Joined
score and refusals](summary.json) · [Inputs and output receipts](first.tar.gz)

The joint route covers a public two-arm cell with preloaded proof and
disposable target effects. The reviewed primary four-arm design
excludes startup completeness proofs and reusable caches from its
availability cross. Independently authenticated transport, actor,
execution-origin and observation records and the full assigned suite
are required for a fresh experimental verdict.

## Reproduce

Use Rust/Cargo 1.95.0 and Python 3.12.4 from an exact Git archive.

```sh
study=docs/research/development/linked-capture-admission
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo build --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
timeout 60 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```

Invoke `score-h1-h2-linked-development PLAN PLAN_SHA OBSERVATIONS
OBSERVATIONS_SHA` for the linked input. [Verification transcript](verification.log)

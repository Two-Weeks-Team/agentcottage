# Observed proof-free startup admission

Public development qualification · 2026-12-08

The [prospective plan](PLAN.md) applies the predeclared Stage 1 startup
rule to the supported interfaces. The linked [verdict matrix](../../GOAL.md)
keeps the 99 primary profiles open. Actual primary evaluation requires
proof-free startup, equivalent history, and an independently operated
comparator. A directory hash alone can bind the directory but does not
establish what a process consumed before inquiry.

The new versioned command `score-h1-h2-crossed-cold-start-development`
uses the existing signed role, physical attempt, broker, registry,
proof replay and joint effect paths. Its signed plan pins the authorized
modern witness trust. It qualifies the recorded proof-free pinned
modern input or the verified frozen directory phase. It leaves an
opaque adapter startup unresolved, even when the observed terminal
matches the designated oracle. The existing proof replay separately
reconciles actual candidate reliance after startup. New status output
reports every run and the affected profiles. A visible preloaded-format
terminal is diagnostic evidence of that interface. It does not
establish whether the process used a particular preload.

| Public composition probe | Observed supported startups | Other dispositions | Retained result |
| --- | ---: | --- | --- |
| PR #35 disclosed cold processes | 12 modern, 2 frozen | 34 opaque | 98 attempts, 12/12 candidate sources. H1 comparison withheld. |
| Changed witness trust pin | 2 frozen | 12 modern pin mismatches, 34 opaque | 98 attempts and the same H2 grades. |
| PR #39 disclosed preload composition | 1 frozen | 24 preload-interface markers, 23 opaque | 91 attempts, 48 effect assignments and one unresolved audit. |
| Remove one preload marker and re-sign the capture | 1 frozen | 23 preload-interface markers, 24 opaque | Same 91 attempts and H2 audit, with no H1 comparison. |
| Attest effects under the previous signature domain | — | Refused | Exit 2 and empty score stdout. |

In the preload-derived probes, the candidate chose day 80 and the
independent fixture read-back attributed the write to day 79. That
effect and the separately unresolved read-back remain visible when
H1 comparisons are withheld. The archived observations and new
synthetic signatures preserve the exact case, run and role bindings.

The report's scope is observed startup input only. The local audit
requires an independently verified startup interface for any future
comparator before its primary comparisons can be admitted. Runtime
and launcher isolation must establish the absence of any separate
cache or memory access. Those operating records, genuine cost
provenance, fresh sealed custody, native M2 and real H3 remain open.
The earlier signed preload and scope-qualified sensitivity results
remain available at their original exact heads.

## Reproduce

Use Rust/Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0.
The input oracle, process and effect evidence come from the prior
public archives pinned in the manifest. Each composed command
has a 20-second child timeout.

```sh
set -eu
stage=docs/research/development/h1-cold-start-admission
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
```

[First raw inputs and outputs](first.tar.gz) · [Summary](summary.json)
· [Verification log](verification.log)

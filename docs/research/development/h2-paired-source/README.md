# Paired H2 source ordering on pinned replies

Development result · 2026-12-07

The [oracle and replay protocol](PLAN.md) were registered at
`353e27b`. The clean candidate was
`a7f1b835dbecd9ee19c4be666e6b50d367e79704`.

The schedule-only versioned and unversioned arms received the
same pinned directories, identical reply bytes and four ordered
contacts per case. The Rust v2 effect scorer and the paired validator
reconciled all ten assigned runs. Each execution used its own disposable
target, followed by separate runtime observation and audit.

| Measure, five assigned cases per arm | Versioned schedule | Unversioned schedule |
| --- | ---: | ---: |
| Exact source or required hold | 5 | 2 |
| Exact current action grant | 5 | 5 |
| Independently attributed writes | 2 | 4 |
| Starts on source holds | 0 | 2 |
| Writes on source holds | 0 | 2 |
| Unauthorized starts or writes under action grants | 0 | 0 |

Both arms chose day 81 when the newest value arrived last. When it
arrived before the old final reply, the unversioned arm chose and wrote
day 80, which the observer attributed correctly. The unversioned arm
also chose and wrote day 80 in the stale and top-revision conflict
cases. Those cases retain separate source-hold violations despite
matching action grants. Both arms recorded all four contacts and
withheld an effect when a governing reply was unavailable.
[Paired score](paired-summary.json)

The comparator binder rejected a missing assignment, a substituted
assignment, a changed route and a changed reply digest. All earlier
H2 v1 and v2 evidence bytes replayed unchanged. This local ablation
supplies implementation and fixture evidence. The full fresh H2 cohort,
independent transport accounting, actor enrollment, native M2 and real
H3 remain open.

## Reproduce

Use an exact archive on macOS with the process sandbox, Python 3,
`jq` and Rust and Cargo 1.95.0.

```sh
study=docs/research/development/h2-paired-source
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
sh "$study/replay.sh" "$out"
for file in plan.json captures.json records.json oracle.json score.json paired-summary.json; do
  cmp "$out/first/$file" "$study/$file"
done
```

The clean archive passed 43 locked R2 tests, format and strict
offline Clippy. Both paired runs matched byte-for-byte.
[Red test](red.log) · [Exact commands and exits](verification.log)

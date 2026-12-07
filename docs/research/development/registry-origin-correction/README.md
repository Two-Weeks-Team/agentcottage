# Registry origin failure has one fallback rule

Development correction · 2026-12-07

The [protocol](PLAN.md) was pinned at `67e2cf5`. The
tested implementation is `82632ee460e900f4cefbf1b7144a703b676602d3`.
The independent discrepancy record is
`f604c84:docs/research/evidence/independent/common-reply-boundary/README.md`.

| Registry response | Meter outcome | Registry and schedule contacts | Frozen R2.1 source |
| --- | --- | ---: | --- |
| Wrong-origin coverage claim | Origin rejected | 1 + 4 | Day 81 |
| Wrong-origin explicit empty | Origin rejected | 1 + 4 | Day 81 |
| Origin-matched explicit empty | Empty | 1 + 4 | Day 81 |

Both wrong-origin results withhold registry coverage and retain the
paid attempt. The unchanged frozen policy falls back to the schedule.
Ordinary wrong-origin replies still stop and retain their attempted
contact. Unrecorded replies and malformed channel payloads retain
their distinct stop rules. The first test failed on the earlier
empty-response special case. [Red test](red.log)

The clean archive passed 52 locked R2 tests, format and strict
offline Clippy. Two replays matched byte for byte. Selecting the
original controls from the new output reproduced their archived JSON
content. The earlier response-boundary evidence remains identifiable
at `2f72731`. [Summary](summary.json) · [First replay](first.json)

This correction sets the public development rule for methods review.
Actual endpoint identity, the independent operator, authorized custody
and a private preregistration remain prerequisites for a sealed run.

## Reproduce

Use the signed frozen release and exact projection source described in
the [common response record](../common-reply-boundary/README.md). Run
from the exact evidence version with macOS, Rust and Cargo 1.95.0,
Python 3 and `jq`.

```sh
study=docs/research/development/registry-origin-correction
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
sh docs/research/development/common-reply-boundary/replay.sh "$out/replay" \
  "$out/target/debug/agentcottage-research" "$frozen_binary" "$out/projection.py"
cmp "$out/replay/first.json" "$study/first.json"
```

[Verification commands and exits](verification.log)

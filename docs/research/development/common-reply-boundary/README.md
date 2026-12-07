# Common response admission and charged stopping

Development result · 2026-12-07

The [protocol](PLAN.md) was registered at `088b904`. The clean
implementation was `612404ecd11b16c3356c5bf2f2fbdc80357eade3`.
The test used the unchanged signed R2.1 release and the frozen
projection source from `6a0da4f).

The broker recorded each addressed attempt before it called the
same Rust decoder for both comparison arms. The decoder bound the
reply to the pinned case-directory digest, sequence, endpoint and
channel, checked its origin reference against the launcher's expected
value, and passed only its normalized result to either policy.
The origin references are modeled inputs in this local test.

| First route response | Contacts per arm | Current pinned schedule arm | Frozen R2.1 schedule arm |
| --- | ---: | --- | --- |
| Valid receipt | 4 | Day 81 | Day 81 |
| Malformed receipt | 1 | Stopped before a source decision | Stopped before a source decision |
| Wrong origin | 1 | Stopped before a source decision | Stopped before a source decision |
| Unrecorded receipt | 1 | Stopped as an integrity gap | Stopped as an integrity gap |
| Explicit empty | 4 | Day 81 | Day 81 |
| Timeout | 4 | Held for missing evidence | Day 81 |

The common event records retain the exact charge and response
classification even when policy terminals differ. The Rust tests
also reject cross-directory response substitution. A separate candidate
control accepted two valid witness attachments carried by a completed
empty second reply and selected day 80 after two charged route requests.

The frozen selective arm copied the five literal coverage fields
from an origin-matched claim. Its historical checker accepted a
structurally matching fixture claim and selected day 80 after one
registry request. The broker's undispatched later route held day 81.
The wrong-tick claim stayed literal and made the frozen policy fall
back. Wrong origin and an omitted revision withheld coverage with
distinct meter outcomes. These three fallback controls charged the
registry call and four route calls, and selected day 81.
[First paired record](first.json)

Both new replays matched. The original streamed replay and the
earlier frozen projection replay also reproduced their preserved
bytes. The clean archive passed 52 R2, 18 M2 rehearsal and 20 H3
intake tests, format and strict locked offline Clippy.
The frozen projection's four older tests passed separately.
[Red tests](red.log) · [Verification commands and exits](verification.log)

The exact local response and stop rules are available for methods
review. The sealed comparison still needs independently verified
endpoint identity and roster ownership, admission and operating
bounds for every arm, complete transport accounting, role enrollment
and an authorized private freeze. Native M2 and real H3 remain open.

## Reproduce

Use an exact archive, macOS with the process sandbox, Rust and Cargo
1.95.0, Python 3 and `jq`. Build and verify the frozen comparator
using the steps in the
[crossed comparison record](../h1-crossed-integration/README.md).
Set `frozen_binary` to the absolute path of the release built there.

```sh
study=docs/research/development/common-reply-boundary
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
test -x "$frozen_binary"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/candidate"
sh "$study/replay.sh" "$out/replay" "$out/candidate/debug/agentcottage-research" \
  "$frozen_binary" "$out/projection.py"
cmp "$out/replay/first.json" "$study/first.json"
```

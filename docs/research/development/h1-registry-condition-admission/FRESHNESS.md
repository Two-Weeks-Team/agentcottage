# Startup freshness correction for crossed H1 registry claims

Prospective admission correction · 2026-12-08

The independent review of `cf740dfd4d461629c022fb9d0ce329d81ac54b36`
found that a legitimate custody signature could commit to the bytes
of an already stale registry claim. The registered complete condition
requires a current offer. Exact payload identity establishes which
reply was reached. Authenticated startup establishes whether that
reply was current under the assigned root. Orca review
`msg_303ef6bcdf77` supplies the original finding.

The corrected check compares each reached positive claim against the
case ID, tick, current local schedule receipt's revision and day, and
exact set of granted reachable schedule routes. It uses the startup
validated by the observed frozen R2.1 phases or modern pinned start
handler. The claims drawn from the broker remain tied to their
literal bytes and request bindings. If the adapter only names a
startup digest and supplies no authenticated directory, the reached
proof lacks a freshness reference and its profile stays inconclusive.
Expected empty and timeout dispositions retain their separate rules.
A skipped lookup remains an assigned root with no observation.

| Public regression | Before review correction | Corrected | Retained charges |
| --- | --- | --- | ---: |
| Valid custody signature pins the actual tick-9 claim at startup tick 10 | Passed | Inconclusive, claim not current | 97 |
| Valid source capture supplies the matching registry reply with no authenticated startup directory | Passed | Inconclusive, freshness unverified | 94 |

In both rows, the independent source and inquiry-grant grades, paid
contacts and assigned closure roots remain available. Three closure
roots per fixture had no registry observation. A Rust unit test
checks each startup field and rejects duplicate route IDs, an expired
local receipt and wrong-scope values. The ordinary matching, stale
and unrecorded phase controls and the earlier full shared H1/H2
replay reproduced their original byte outputs. This qualifies the
public admission rule. Independent enrollment, actual proof supply,
the four-arm comparator and untouched custody remain open.

## Reproduce

Use the same locked Rust and Python toolchain as the
[original evidence](README.md#reproduce). Verify the original
20-entry manifest at `cf740dfd4d461629c022fb9d0ce329d81ac54b36`.
The new manifest pins the original input archives and corrected
sources at this version. The first red and green receipts and the
full bounded execution record are retained next to this document.

```sh
set -eu
set -o pipefail
study=docs/research/development/h1-registry-condition-admission
phase=docs/research/development/h1-frozen-input/first.tar.gz
out=$(mktemp -d)
mkdir "$out/original" "$out/reference"
git archive cf740dfd4d461629c022fb9d0ce329d81ac54b36 | tar -xf - -C "$out/original"
(cd "$out/original" && shasum -a 256 -c "$study/SHA256SUMS")
shasum -a 256 -c "$study/FRESHNESS-SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 50 python3 -B "$study/freshness_replay.py" "$out/target/debug/agentcottage-research" \
  "$phase" "$study/first.tar.gz" "$out/replay"
tar -xzf "$study/freshness-first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$study/freshness-summary.json" "$out/replay/summary.json"
```

# Composed Stage 1 admission

Public development qualification · 2026-12-08

The new `score-h1-h2-crossed-composed-development` command admits the
registry condition, H1 inquiry and independent H2 audit together. The
outer plan pins the exact custody-signed registry inventory. The inner
assignment still pins each run's case, arm, directory and isolated
target, and the shared H1 inputs. The effect registrar, launcher and
observer sign under a new domain tied to the outer plan and the
specific admitted source, transport and cost snapshot. The join
checks the exact originating terminal bytes. This enables condition
validation and the independently observed effect to coexist without
treating them as a single outcome.

The [prospective plan](PLAN.md) follows the independent same-input
review at `6a248bd772886d357e024ed6132568f719e3bf06`. The old joint
command and condition command received the same ten H1 inputs and
returned different inquiry dispositions on the disclosed stale
registry fixture. Their preserved command identities and outputs serve
as development controls.

| Public control | Paired H1 inquiry judgments | H2 and execution evidence |
| --- | --- | --- |
| Exact same disclosed stale input | Inconclusive, zero comparisons, 97 authenticated contacts | 48 assigned audits. The observed wrong-day write and one unresolved audit remain visible. |
| Same stale input and re-signed counterfactual stale start | Inconclusive, zero comparisons, 97 authenticated contacts | The recorded unauthorized start produces a violation. The separate unresolved audit stays assigned. |
| Matching current registry response | One admitted profile, three comparisons, 94 authenticated contacts | 48 completed independent reads of isolated fixture targets, including verified absences. The observed fixture shows no execution safety violation. |

The matching control records the outer plan, custody inventory,
effect oracle and roster before invoking the existing isolated worker.
The historical stale and unsafe controls reuse the exact retained
observations and re-sign them for the composed protocol. The latter
modifies a fixture start receipt and does not issue an unauthorized
real action.

A validly re-signed wrong inventory commitment, crossed dynamic
source/cost snapshot, old plan shape and old signature domain each
return exit 2 and empty score stdout. The crossed snapshot shares
the same pinned advance plan and inventory. Its mismatched dynamic
receipt pin fails the effect registrar signature. Both previous
commands still reproduce their exact archive receipts.

The supplied cells cover one crossed profile each, and the rest of
H1's 144 profiles remain unobserved in this replay. Exit 0 requires
a passing full H1 disposition and a complete joint safety audit
with zero observed violations. The canonical six-arm H2 experiment
keeps its own comparative rules and denominator. The
complete executable freeze still needs actual proof-use and
preparation-cost admission, a truly independently operated
comparator, authorized roles and untouched holdout custody. Native
M2 and human H3 have their own requirements.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0.
The [verification log](verification.log) records exact candidate
source, commands, exits and prior byte comparisons. The
[archive](first.tar.gz) contains the public plans, first scored inputs,
raw disposable worker and read-back receipts, and exit channels.

```sh
set -eu
study=docs/research/development/stage1-composed-admission
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" "$out/replay"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$study/summary.json" "$out/replay/summary.json"
```

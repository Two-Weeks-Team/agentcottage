# H2 capture admission before scoring

Development evidence · 2026-12-08

The [protocol](PLAN.md) was pinned at `ce305f5`. The candidate and
replay were pinned at `b6863c2d19185e163b9cd8d35f2c10dab898899c`.
The new entry point checks three separately pinned inputs. It compares
every submitted v3 row with its paired capture before invoking the
effect scorer. Captured case, run and target and the observed inquiry,
execution, authority and runtime read-back all remain bound. The
independent audit's completed read-back or failed attempt must agree
with the submitted disposition. A failed attempt reference is hashed
from the exact receipt string, preserving formatting and line endings.
An independently classified ambiguous read-back may have a successful
process exit. The other unresolved reasons require a nonzero exit.

The replay uses the three prior public fixture assignments and their
captured terminal and process outputs. Authority and scope come from the
prescribed public fixture and oracle. The replay carries those values as
synthetic inputs. The incomplete bundle was admitted and exited 1
with all three assignments and one unresolved audit. The distinct
two-assignment audited control was admitted and exited 0. These are
audit completeness statuses.

The ordinary v3 command accepts a rehashed unresolved record with a
changed attempt reference and still exits 1. The capture gate refuses
it before emitting a score. Changing and rehashing the submitted source,
execution grant, authority, runtime read or audit disposition also
exits 2 with empty stdout against the same capture bytes. Missing and
duplicate run captures are refused. The directly invoked legacy v3
controls reproduced their archived output bytes and exit statuses.
[Outputs](summary.json) · [Pinned inputs and refusal receipts](first.tar.gz)

The development gate compares supplied bytes with a separately pinned
capture. Authenticated independent capture, role and route enrollment,
and an untouched sealed run remain necessary for the prospective
evaluation. The local fixture supplies no native target effects or
human workflow observations.

## Reproduce

Run from the exact evidence archive with Rust/Cargo 1.95.0 and
Python 3.12.4.

```sh
study=docs/research/development/h2-capture-admission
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

The command accepts `RECORDS RECORDS_SHA256 ORACLE ORACLE_SHA256
CAPTURE CAPTURE_SHA256`. The complete new archive and legacy controls
reproduced byte for byte. [Verification transcript](verification.log)

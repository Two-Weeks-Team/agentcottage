# H1 capture admission before cost scoring

Development evidence · 2026-12-08

The [protocol](PLAN.md) was pinned at `1ef651a`. The admission command
and replay were pinned at `084dfea2ed5783f834d1e31d88bfd995dfd12521`.

The gate takes the prior pinned policy, meter, allocation and root
basis and a separately pinned capture. It reconciles observed schedule
dispatches, terminal inquiry frames, proof reliance, distinct
accepted witnesses, and the captured cost and allocation records.
The gate binds each candidate proof-use reference to the exact broker
cell bytes and its arm and root. The existing ledger computes the
cost comparison only after this reconciliation. It retains every
captured acquisition and refresh attempt, including a failure.

The [terminal case binding correction](CASE-BINDING.md) also checks
the terminal case ID against the assigned root. A rehashed terminal
from another case is refused even when the session has no dispatch.

| Retained public profile | Charged candidate / broadcast | Budget |
| --- | --- | --- |
| Two first losses outside the preloaded root, one acquisition timeout | 18 / 26 | Pass |
| Same loss mask with a separate assigned refresh | 19 / 26 | Fail |
| One first loss at the preloaded root with both charges | 18 / 26 | Pass |

The earlier development ledger accepts a changed proof reference
and suppressed reliance with a removed basis. Removing the refresh
jointly from the submitted meter, allocation and basis also gives
the earlier command an internally consistent 18/26 cost report for
the 19/26 refresh profile. The new gate refuses all three. It also
refuses a changed allocation and missing or duplicate broker
sessions. Each refusal exits 2 and writes no score. The accepted
calculated reports and original legacy CLI outputs match the
archived controls. [Results](summary.json) · [Inputs and refusal receipts](first.tar.gz)

The capture and charge allocations come from prior public fixture
evidence. The checks establish reconciliation with that pinned
preloaded two-arm stream, including its reported witness checks.
Source accuracy and grant judgments remain separate. A fresh
comparison requires authenticated actors, original proof and transport
records, equivalent access, and the full assigned policy arms. The
synthetic acquisitions and refresh do not supply field cost or
availability measurements.

## Reproduce

Run from an exact evidence archive with Rust/Cargo 1.95.0 and
Python 3.12.4.

```sh
study=docs/research/development/h1-capture-admission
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

The command accepts `POLICY POLICY_SHA METER METER_SHA ALLOCATION
ALLOCATION_SHA BASIS BASIS_SHA CAPTURE CAPTURE_SHA` as five pinned
file and digest pairs. The H2 capture replay and prior ledger
controls also reproduce. [Verification transcript](verification.log)

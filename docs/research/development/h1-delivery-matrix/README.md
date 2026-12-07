# H1 proof delivery sensitivity matrix

Public development qualification · 2026-12-08

The [prospective plan](PLAN.md) applies the exact Rust delivery audit to
the full public PR #37 archive. The [registered Stage 1 methods](../../GOAL.md)
require 99 primary in-envelope profiles to begin with no completeness
proof in startup, reusable cache or history. The preload intervention
has a separate schema and counts **zero primary results**. The route-only
cases here also belong to this two-arm sensitivity experiment. The
archived composition and its one supplied profile keep their original
bytes and scope.

Across the 144 sensitivity profiles, the common scope pins the same
12 directories and ordinary reply sequences, sorted response bytes
with only the witness attachments removed, exact oracle, single-batch
trust, input and request. Each profile has 12 cases. Each mode crosses
all 16 first-route loss placements with three erased-identity choices.
The auditor compares the reached broadcast frames with the specified
carrier positions and verifies the two surviving roles against the
same prepared case statement. It also matches the required startup
inventory and replays the exact recorded candidate and broadcast
input/output. The candidate pays for one observed local preparation
request in each profile. There are no live charges.

| Delivery mode | Admitted | 30% passes | Charged candidate contacts vs 26 |
| --- | ---: | ---: | ---: |
| Route delivery only | 48/48 | 15/48 | 17–21 |
| Two fixed roots preloaded | 48/48 | 48/48 | 15–17 |
| Four roots preloaded | 48/48 | 48/48 | 13 |

All admitted profiles retained 12/12 exact sources per arm, zero paired
source losses, and zero inquiry grant errors. The 33 budget failures
remain visible. The published case-swapped and undistributed proof
controls remain in the [original delivery archive](../stage1-batch-delivery/README.md).

The localized probe changes five profiles and wholly omits a sixth.
The wrong carrier mask, erased role, startup inventory, ordinary
receipt and preparation payer each lead to a profile-level hold with
no score. The omitted profile remains visible as missing. All other
138 rows match their first results. The duplicate and out-of-grid
captures exit 2 with empty score stdout.

This replays exact previously captured processes and verified local
fixture receipts. The matrix input pins do not establish field
issuance or operational cost completeness. The original primary four-arm
evaluation, separate independent comparator, fresh sealed custody,
native M2 and real-work H3 remain open.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3.12.4. The release build keeps each
audit within its 30-second call window. The two source archives in the
manifest contain the original root oracle and 3,456 scored stream captures.
The archive below retains the exact input plan, score output and digest
for each complete or modified input. The loader reconstructs those raw
matrix inputs from the original captures and the stated mutations.

```sh
set -eu
stage=docs/research/development/h1-delivery-matrix
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo build --release --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$stage/replay.py" "$out/target/release/agentcottage-research" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
```

[Exact outputs and input digests](first.tar.gz) · [Count summary](summary.json)
· [Verification log](verification.log)

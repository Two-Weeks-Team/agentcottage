# Batch delivery and cost admission

Public synthetic qualification · 2026-12-08

The [prospective plan](PLAN.md) adds a Rust audit of the PR #37
two-arm delivery capture. It uses the fixed public oracle and
two archived profiles with all four first attachments missing
and witness role 1 erased. Each profile had one completed,
candidate-paid local preparation call.

The audit reconciles the supplied transport attempt against
the exact preparation request, trust manifest and batch input.
It recomputes the complete preparation output with the same
witness implementation. It pins the raw directory and preload
separately for each startup. Preparation and startup use
different wire formats. The audit compares their decoded Rust
case scopes, including the authorization fields and route
inventory, and verifies that every supplied preload role signed
the prepared statement for the same case. The candidate must
refer to a prepared case when its terminal reports proof reliance.

For both arms the existing streamed policy replays the retained
startup and replies. Every dispatch and terminal line must
match its observed bytes. The capture requires identical startup
bytes and matching reached-reply prefixes across the policies.
The source, grant and cost outcomes are evaluated separately
from the input admission.

| Admitted archived profile | Exact sources per arm | Verified preloads | Candidate vs broadcast | 30% gate |
| --- | ---: | ---: | ---: | --- |
| Two fixed roots preloaded | 12/12 | 2 | 17 vs 26 | Passed |
| Route delivery only | 12/12 | 0 | 21 vs 26 | Failed |

Both profiles retain zero paired source losses and zero inquiry
grant errors. The audit exits 0 for a valid admitted profile
and reports its separate budget disposition. Nine re-pinned
controls exit 2 with empty score stdout. They cover the wrong
case's preload, unequal startup, a directory change shared by
both policies, preparation-output tampering, missing preparation
cost, a second supplied attempt, the wrong payer, a changed
reached reply with the same decision, and a forged terminal.
The raw control inputs and refusal details remain available.

The bounded transport record is reconstructed from the actual
archived local fixture invocation. Input pins show byte
agreement over the supplied capture. In the real comparison,
independent collection and authenticated transport must establish
request completeness and identity. This command covers one
candidate-paid preparation call per admitted profile, schedule
prefixes and two local arms. The complete crossed protocol,
operational acquisition and transport costs, independent comparator,
fresh custody, paired M2 and real H3 remain open.

Independent review of the underlying PR #37 at `2001e86`
reproduced the three role shards and reconciled the full 3,504
child recordings and 146 calls (Orca receipt `msg_387ef4d3ef63`).
That review concerns the earlier source evidence. The new admission
uses the exact same input archives.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3.12.4. The immutable
input archives and this audit are covered by the manifest.
Each invocation of the Rust verifier has a 15-second timeout.

```sh
set -eu
stage=docs/research/development/stage1-batch-delivery-admission
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 50 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
```

[First inputs, outputs and refusals](first.tar.gz) · [Score summary](summary.json)
· [Verification log](verification.log)

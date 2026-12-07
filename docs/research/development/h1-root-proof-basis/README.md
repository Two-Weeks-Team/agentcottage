# Root-level proof cost evidence

Development evidence · 2026-12-08

The [protocol and refresh addendum](PLAN.md) were pinned at `f2bff0f` and
`cf2d1db`. The new audit and replay were pinned at
`dacd8d8cd4a802f2ab9bbc7cbe85f7cd699d3c83`. The original preloaded
candidate and first result remain at `6e44d64` and `cfca075`.

The earlier two-additional-contact profile counted one timed-out
acquisition and its successful retry. The corresponding two-contact
result remains valid. The earlier process evidence establishes equivalent
directory, trust and preload bytes and invariant eligible broker replies
between arms, with a commitment to a synthetic snapshot. Real shared
history provenance remains open.

The new development audit binds each proof-reliant arm and root to a
supplied proof use citation and either existing inventory or attributed
requests. Existing inventory requires the inventory and equivalent-access
citations. Any requests cited as the proof basis must be metered,
allocated to the same arm and explicitly scoped to the same root. A
basis with no existing inventory needs a currently authorized delivered
proof request. Cost totals include every reconciled attempt, including
failed requests. Citing an acquisition on one root leaves other roots
with their own evidence obligations.

| Retained source trace | Assigned proof charges | Candidate / broadcast | Budget |
| --- | --- | --- | --- |
| Mask 6, both missing first attachments on other roots | Timed-out acquisition | 18 / 26 | Pass |
| Mask 6 | Timed-out acquisition and separate delivered refresh | 19 / 26 | Fail |
| Mask 3, one missing first attachment on the preloaded root | Timed-out acquisition and separate delivered refresh | 18 / 26 | Pass |

The three positive cases reuse the original process trace and its 12/12
source decisions for both arms. The acquisition and refresh events are
assigned synthetic contacts. The new refresh operation has its own
meter ID and contributes one standalone charge. The earlier accounting
report was reproduced from the retained captures. The new audit refused
a missing basis, a cross-root request, a duplicate basis, a timeout
without inventory, a changed basis pin, and an unallocated refresh.
Each refusal exited 2 with empty stdout. [Outputs](summary.json) ·
[Pinned inputs, outputs and refusals](first.tar.gz)

This is a check of captured request, cost and inventory references as
supplied. External custody and an authenticated meter must establish
proof supply, actual sharing and allocation before a fresh comparison.
No fresh holdout outcomes, actual refresh costs, paired native effects,
or real-work measurements were collected.

## Reproduce

From an exact evidence archive use Rust and Cargo 1.95.0 and Python
3.12.4 with cryptography 48.0.0.

```sh
study=docs/research/development/h1-root-proof-basis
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

The new CLI entry accepts four hash-pinned inputs. The allocation input
uses the existing request-allocation schema with an empty legacy arm-level
proof inventory. The root basis supplies that evidence.

```sh
agentcottage-research audit-h1-root-proof-ledger-development \
  POLICY POLICY_SHA256 METER METER_SHA256 ALLOCATION ALLOCATION_SHA256 BASIS BASIS_SHA256
```

[Verification transcript](verification.log)

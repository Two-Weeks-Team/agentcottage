# Registry condition admission before the H1 comparison

Public development qualification · 2026-12-08

A label such as `complete` specifies which registry proofs the
custodian scheduled. It supplies no evidence about what a policy
actually received. The [prospective development plan](PLAN.md) adds
a custody-signed inventory of the four closure directories, each
literal current claim, and the expected unavailable disposition.
The commitment binds the frozen plan, oracle, source broker and
physical cost roster. Phase inputs and outcomes remain in their
[original byte-pinned archive](../h1-frozen-input/README.md#reproduce).

After transport and source admission, the Rust gate compares each
reached closure registry endpoint and its authenticated literal
reply to the inventory and the assigned cell. Complete offers all
four claims, intermittent offers the fixed balanced pair, and
unavailable offers none. An eligible arm can skip the lookup. The
report tracks assigned roots without a delivery observation and
shows nonclosure registry attempts separately. No unreachable or
skipped root is credited with successful observed delivery.
An outcome mismatch keeps charged attempts and source and inquiry
grant decisions, and withholds paired comparison for that profile.
Successful profiles keep their own comparisons.

| Public profile | Historical inquiry cell | Condition-admitted cell | Total authenticated contacts |
| --- | --- | --- | ---: |
| Current matching proof | Passed | Passed | 94 |
| Stale proof in the complete condition | Passed | Inconclusive | 97 |
| Unrecorded proof delivery | Inconclusive | Inconclusive | 94 |

Each fixture has one reached registry root and three closure roots
without a registry observation. The condition check used a prepared
inventory over the previously disclosed phase fixtures, including
assigned reply pins on the three unreached roots. It establishes
agreement with that supplied inventory. Proof truth, actual supply
at uncontacted roots and temporal priority in a future evaluation
require independent custody and provenance.

Wrong-oracle, wrong-directory and incomplete inventories were
re-signed with the public fixture key and refused. A damaged custody
signature was also refused. All four returned exit 2 with empty
score stdout. The original source-only receipts match the first
archived bytes in each fixture. The complete prior shared inquiry
and effect replay also reproduced byte for byte. Rust tests cover
the state mappings, empty versus timeout, and withholding one
profile while leaving another profile's comparison visible.

## Reproduce

The original manifest and replay below apply to exact evidence head
`cf740dfd4d461629c022fb9d0ce329d81ac54b36`. For the current admission
command and archive use the [startup freshness correction](FRESHNESS.md).
Use Rust and Cargo 1.95.0 and Python 3.12 with cryptography 48.0.0.
The [verification log](verification.log) records commands, exits and
test counts. The [first archive](first.tar.gz) keeps the exact
inventory, inputs, attempted commands' outputs and typed dispositions.

```sh
set -eu
set -o pipefail
study=docs/research/development/h1-registry-condition-admission
out=$(mktemp -d)
mkdir "$out/original"
git archive cf740dfd4d461629c022fb9d0ce329d81ac54b36 | tar -xf - -C "$out/original"
cd "$out/original"
shasum -a 256 -c "$study/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 50 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" \
  docs/research/development/h1-frozen-input/first.tar.gz "$out/replay"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$study/summary.json" "$out/replay/summary.json"
```

The intended full four-arm comparison remains open. Its independent
comparator, frozen common access, actual proof acquisition and delivery,
condition commitments and untouched custody still need verified
operating evidence. The linked H2 scope and the real M2 and H3 endpoints
are governed by the [current verdict matrix](../../GOAL.md).

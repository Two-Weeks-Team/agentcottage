# Batch delivery with missing evidence

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) fixed 12 public cases, 16 placements of
missing first attachments and three erased witness identities. Both
policies ran as actual child processes with the same pinned history,
directory and trust bytes. On each reached route they received the same
offered receipt and attachments. The schedule broadcast entry point
matched the original 26-contact schedule baseline on every pair. The
candidate paid for one observed local batch preparation in every
profile, including both controls. The broadcast policy contrast counts
its inquiry only. If broadcast also paid for an acquisition, its total
would be 27. No field cost or different policy efficiency is inferred
from that counterfactual accounting.

| Startup delivery | Profiles passing 30% | Charged candidate contacts | Source exactness |
| --- | ---: | ---: | ---: |
| Proof arrives through routes | 15/48 | 17–21 of 26 | 12/12 per profile |
| Proof preloaded on two fixed closure roots | 48/48 | 15–17 of 26 | 12/12 per profile |
| Proof preloaded on all four closure roots | 48/48 | 13 of 26 | 12/12 per profile |

![Charged contacts by the number of missing first attachments](h1-batch-delivery.png)

A verified proof for the first and third closure roots let the candidate
skip inquiry for those roots. Across all missing-first-attachment
placements, the other roots continued to use route replies. With
one witness role erased and all four first route attachments missing,
partial preload still cost 17 contacts, a 34.6% reduction. Fully valid
preload cost 13, a 50.0% reduction. The plotted lines show the maximum
charged count by number of lost first attachments. The shaded band shows
the range across placements. The thresholds count actual fixture calls,
including the batch preparation.

The case-swapped preload control correctly rejected its startup witness
pairs. It reverted to ordinary route delivery and took 21 contacts.
The undistributed batch control received no proof through either path.
It retained all 26 schedule inquiries and the charged preparation
attempt, for 27 contacts. Both controls kept every source and inquiry
grant exact and failed the budget gate. The 146 profiles cover 1,752
paired case decisions, 3,504 actual inquiry processes and 146 preparation
processes. All 33 below-threshold route profiles and both negative
controls are retained in the archive.

An existing Rust launcher validates the common preload input and verifies
witnesses against the exact snapshot scope for each case. The reproduction
runner uses the ordinary pinned child interface. It releases each route
reply after the actual dispatch, records both process streams and checks
every result against the scoped oracle and archived schedule trace.
The [independently reviewed batch preparation study](../stage1-batch-preparation/README.md)
at `cc5ac80` verifies the matching base inputs, raw statement bindings,
and previously metered 18- and 19-contact profiles (Orca receipt
`msg_6a94016b3dcb`).

This is the local two-arm delivery comparison. Both histories contain
public synthetic data and the signed proof is prepared from colocated
snapshot captures. The full preregistered four-arm comparison needs
verified operational acquisition and delivery costs, equally available
history, independent comparator participation, and fresh untouched
custody. The H2 verdict, paired M2 gate and human H3 remain at their
existing evidence scope.

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 with cryptography 48.0.0 and the
existing offline Matplotlib 3.10.8 cache. The fixed prior PR #36 archive
is pinned in the manifest. Each role shard includes both policies, all
loss placements and the predeclared modes. A shard stops after 55
seconds and incomplete results stay outside the scored archive.

```sh
set -eu
stage=docs/research/development/stage1-batch-delivery
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
mkdir "$out/replay" "$out/reference"
for role in 1 2 3; do
  timeout 55 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" \
    "$role" "$out/replay/$role"
done
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
timeout 20 uv run --offline --no-project --python 3.12 --with matplotlib==3.10.8 python -B \
  "$stage/render.py" "$stage/first.tar.gz" "$out"
cmp "$stage/h1-batch-delivery.png" "$out/h1-batch-delivery.png"
cmp "$stage/summary.json" "$out/summary.json"
```

[First transcripts and scores](first.tar.gz) · [Results and figure hashes](summary.json)
· [Verification log](verification.log)

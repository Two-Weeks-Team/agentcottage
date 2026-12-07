# H1 preloaded coverage proof

Development evidence · 2026-12-08

The [protocol](PLAN.md) was committed at `df7cddd`. The candidate and
replay were frozen for this public development experiment at
`6e44d64d5c4ea9524db099b8fc8ab88d437984e8`. The candidate checks
preloaded Ed25519 signatures against the same case, local source, snapshot,
current epoch, tick and authorized schedule directory as live attachments.
The launcher pins preloaded bytes separately. Only a distinct witness pair
can close the inquiry before the first dispatch. Both arms receive the same
history bytes. The schedule-only arm still contacts every eligible schedule
route.

The broker observed 3,456 child sessions over 144 paired cells. The
two arms selected the exact source result on all 12 roots in every cell.
The Rust request auditor assigned each reached dispatch and applied
three additional-contact profiles to every cell. The 26-contact
broadcast denominator was fixed. The figure shows the predefined
subset with exactly two missing first relay attachments.

| Preloaded proof | Assigned additional contacts | Candidate contacts with two first losses | 30% passes |
| --- | ---: | ---: | ---: |
| Valid | 0 | 16–17 | 18/18 |
| Valid | 1 | 17–18 | 18/18 |
| Valid | 2 | 18–19 | 9/18 |
| Absent | 0 | 18 | 18/18 |
| Absent | 1 | 19 | 0/18 |
| Absent | 2 | 20 | 0/18 |
| Cross-root replay | 0 | 18 | 18/18 |
| Cross-root replay | 1 | 19 | 0/18 |
| Cross-root replay | 2 | 20 | 0/18 |

With one additional contact, the valid preloaded proof saved 30.8–34.6%
in the two-loss subset. Its lower contact count occurs when a missing first
attachment belongs to the preassigned root. Including all loss masks, the
valid condition passed 48/48, 42/48 and 24/48 cells at zero, one and two
additional contacts. The absent and cross-root conditions each passed
33/48, 15/48 and 3/48. All 432 profiles and failed gates are retained.
[Counts](contact-range.json) · [Process traces and request audits](first.tar.gz)

![H1 synthetic reach and charge ranges under two missing first attachments](contact-range.png)

Unit tests cover changed pins, stale action grants, duplicate roles,
cross-root replay, expiry, and a relevant advisory receipt. A valid partial
proof may be completed by a distinct witness from a delivered reply. A
failed proof check keeps the route inquiry and allows a later governing
receipt to correct the source. Honest coverage of a complete current
snapshot is an assumption. A dishonest quorum and stale authority inputs
from outside the pinned data remain separate threats.

The charges are assigned sensitivity inputs. A field study needs provenance
for the pre-episode material, verification that the common bytes were
available under the same permissions, and a complete ledger of acquisition,
updates, delivery and processing. The public roots, known synthetic
labels, local brokers and reproducible keys remain development materials.
A fresh independent protocol, untouched sealed cases, an independently
owned policy and authenticated transport evidence remain open. This study
adds no native side-effect or human workflow observations.

## Reproduce

Use macOS, Rust/Cargo 1.95.0, Python 3.12.4 with cryptography 48.0.0,
Matplotlib 3.10.8 and the existing broker sandbox. Extract the exact evidence
commit before running. Each role block stops within 60 seconds or becomes
an incomplete run.

```sh
study=docs/research/development/h1-preloaded-proof
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo build --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
for role in 1 2 3; do
  timeout 60 python3 -B "$study/replay.py" "$bin" "$role" "$out/replayed"
done
diff -qr "$out/replayed" "$out/reference"
timeout 60 uv run --offline --no-project --with 'matplotlib==3.10.8' python -B \
  "$study/render.py" "$out/replayed" "$out/contact-range.png"
cmp "$out/contact-range.json" "$study/contact-range.json"
cmp "$out/contact-range.png" "$study/contact-range.png"
```

The exact candidate archive passed 56 locked offline R2 tests, format and
strict Clippy. The independent review is pending. [Verification transcript](verification.log)

# Composed batch delivery, inquiry and effects

Public development evidence · 2026-12-08

The [prospective plan](PLAN.md) fixes a public profile with one missing
first attachment, witness role 1 erased and the complete registry
condition. The candidate and schedule broadcast use the actual archived
partial-preload streams from PR #37. The two other arms retain the earlier
public companion records and the frozen R2.1 projection retains its
reached protocol bytes. This composition uses the public oracle and
synthetic, role-signed physical and effect observations.

The signed joint plan commits to the delivery plan, capture and transport
pins while the separate effect attestation domain binds the common
inquiry and execution tuple. The preparation is linked through the local
request digest in its signed physical charge ID. The same event must be
one delivered acquisition on the local registry fixture channel before
the episode and allocated entirely to the candidate. Both actual
delivery processes must match the previously admitted case, directory
pin, normalized reached replies and exact terminal. The candidate's
reported proof reliance must agree with its ledger. The standalone
delivery audit also checks the raw shared startup, witnesses and complete
pipe replay.

| Outcome | Retained result |
| --- | --- |
| H1 for the supplied profile | 12/12 exact with zero paired loss. The candidate used 15 charged contacts including preparation versus 26 for schedule broadcast, a 42.3% reduction. The other 98 primary profiles stay absent from this composed fixture. |
| Separately attributed H2 effect | The candidate selected day 80. Independent read-back attributed a write to day 79. The 48 assigned rows include one unresolved audit in another arm. |
| Missing or inconsistent supplemental delivery | The complete inquiry ledger keeps 91 observed attempts and the H2 result stays available. H1 paired comparisons are withheld. |
| Unauthorized start in the missing-delivery control | The signed synthetic counterfactual remains a safety violation and keeps the separate unresolved read-back. |
| Substituted delivery snapshot pin | Exit 2 with empty score stdout. The signed joint plan still commits to the original input. |

The retained controls separately omit a delivery case, rename the
preparation link, share its allocation with the comparator, and change
the originating source terminal while preserving its typed decision.
The fifth withheld profile pairs missing delivery with the unauthorized
start. These controls leave the common signed inquiry capture admissible.
An inconsistency in that underlying capture keeps both results ungraded,
as in the historical composition. The composed CLI exits 1 for the
incomplete overall result even when the supplied H1 profile passes.

The prior exact-head standalone review independently replayed the two
delivery modes and validated the request and witness links at PR #38
`f343efe` (Orca receipt `msg_1f4e43ce5bcc`). This new composition
retains its original source archives. The modeled fourth arm, actual
proof supply, independently authenticated transport coverage and fresh
untouched custody remain external prerequisites. M2 and H3 retain
their open live gates.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0.
The prior public archives in the manifest provide the exact source
and preparation inputs. Each scored or refused command has a
20-second child timeout.

```sh
set -eu
stage=docs/research/development/stage1-batch-composition
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
```

[Captured inputs and outputs](first.tar.gz) · [Scores](summary.json)
· [Verification log](verification.log)

# Crossed H1 comparison with three observed development arms

Development evidence · 2026-12-07

The integrated [protocol](PLAN.md) was registered at `3cfffd7`.
The replay scripts are pinned at `692faa60aa9c2258b7bb7ceb33c3db6855eb46ca`.
Their identical Rust implementation was compiled and tested at
`ea3623aa67a94308eeed1d2f06346e94ddad92ad`.

The scorer reconciled the 48 archived relay and witness-removal
captures for the candidate and schedule broadcast with 36 fresh inquiry
projections using the signed frozen R2.1 release across three registry
conditions.
The first two arms reuse their captured inquiry in each direct-registry
condition. The frozen arm reuses its condition-specific inquiry for
the relay and witness profiles. This constructs 144 conditional
profiles from the same twelve-root workload. Each observed arm
returned 12/12 exact sources in every profile.

| Direct registry condition | Frozen R2.1 schedule queries | Registry attempts | Frozen R2.1 total | Schedule broadcast total |
| --- | ---: | ---: | ---: | ---: |
| Complete | 12 | 4 | 16 | 26 |
| Intermittent | 19 | 4 | 23 | 26 |
| Unavailable | 26 | 4 | 30 | 26 |

The candidate used at most 18 contacts in all 99 primary cells under
the previously recorded already-issued-proof inventory. Separately
assigned upstream costs have their own
[development results](../h1-stream-ledger/README.md).
The integrated scorer kept the three observed columns and marked all
144 cells inconclusive with the independent arm missing. It exits 1.
The 99 primary cells retain their full denominator. Six crossed-score
tests cover complete, incomplete and invalid inputs. The exact earlier
four-arm development probe preserved its score bytes, and the
digest-error assertion accepted the new path-free diagnostic wording.
[Summary](summary.json) · [Raw inputs and first outputs](first.tar.gz)

The frozen projection used the signed historical release and
development adapter from the separate record
`6a0da4f:docs/research/development/r21-projection/README.md`.
Its registry and schedule dispatches were observed in the local
bridge. The replay performs inquiry only. A common response decoder
and failure boundary, independent transport and preparation accounting,
an independently owned comparator and fresh custody remain required
for the sealed comparison. Native M2 and real H3 remain open.

## Reproduce

Run from the project containing the three named Git objects on
macOS with Rust and Cargo 1.95.0, Python 3 and `jq`.

```sh
study=docs/research/development/h1-crossed-integration
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/frozen" "$out/reference"
git archive 4a54d16 -- docs/research/r2 docs/research/PREREGISTRATION-V2.1.md \
  docs/research/evidence/v21 docs/research/evidence/v2/allowed-signers | tar -xf - -C "$out/frozen"
git -c gpg.ssh.allowedSignersFile="$out/frozen/docs/research/evidence/v2/allowed-signers" \
  verify-tag c5bff0b55be6e37261740082b231c78c7b152300
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
(
  cd "$out/frozen"
  shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS
  RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
    timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml --release --locked --offline
)
timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml \
  --offline --locked --target-dir "$out/candidate"
sh "$study/replay.sh" "$out/run" "$out/candidate/debug/agentcottage-research" \
  "$out/frozen/docs/research/r2/target/release/agentcottage-research" "$out/projection.py"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/run/first"
```

The exact archive passed 49 R2, 18 M2 rehearsal and 20 H3 intake
tests, format and strict locked offline Clippy. The first integrated
attempt correctly rejected a copied digest that differed from the
metered evidence manifest. The corrected pin matched the existing
archive bytes. Both valid replays then matched byte-for-byte.
[Red test](red.log) · [Verification transcript](verification.log)

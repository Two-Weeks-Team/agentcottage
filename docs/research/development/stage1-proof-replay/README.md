# Proof replay and preparation costs on the same public assignment

Development qualification · 2026-12-08

The [prospective plan](PLAN.md) uses a single neutral public directory
at the three-route closure root. The modern candidate, the frozen
R2.1 selective arm and the frozen schedule broadcast arm consume
the exact same directory bytes. The fixed `ordinary` label fills
the legacy wire field. The crossed plan continues to define the
case's scoring stratum. The three policies receive their replies
through their ordinary interfaces. The candidate receives no proof
in startup. Two witness signatures arrive on the second eligible
route after an empty first attachment. The candidate omits its
third route and chooses the governing day.

The versioned composed command pins the trust manifest in the signed
joint plan. It deterministically replays each modern candidate from
the accepted startup and exact child input frames from reached broker
responses. The terminal bytes and proof reliance agree with the
admitted observer and policy ledger before the paired comparison.
The preparation output lists independently metered operations and
their assigned run and root. Transport reconciliation retains each
addressed fixture request across the preparation and inquiry phases.

| Public fixture result | Evidence |
| --- | --- |
| Replay scope | Twelve actual modern candidate subprocesses, four with verified proof reliance. Both frozen R2.1 arms were observed on the selected root. The other companion policy rows are fixture records. |
| Source and cost | 12/12 exact candidate source decisions. Seventeen schedule requests and five local preparation requests produced 22 total contacts versus 26 for schedule broadcast. The 15.4% reduction misses the 30% budget gate. |
| Actual local preparation | The retained fixture invokes the coverage preparation command once per closure root plus a distinct refresh on the selected root. Each invocation has request bytes, exact output and a metered charge. |
| Changed proof evidence | A re-signed suppressed reliance flag, altered observed terminal and different trust pin each withhold the paired comparison. The earlier composed command admitted paired judgments on the suppressed flag. |
| Omitted refresh | Re-signing the shortened physical ledger leaves the independent transport count at 98 and raises a transport-only issue. The combined report withholds scoring on those contradictory inputs. |

The local preparation command verifies generated snapshot read-backs
and supplies the statement independently signed by the two public
fixture witness keys. The fixture broker carries those signatures
on the reached routes. This checks agreement for observed fixture
dispatches. The official study still needs authenticated real witness
and preparation receipts, independently operated alternatives,
verified equal access and untouched holdout custody. The five local
preparation contacts are addressed process invocations in this
fixture. They incur no external charges. M2 and H3 remain open.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0.
The [original frozen replay recipe](../h1-frozen-input/README.md#reproduce)
records the two unchanged comparator identities. The script below
checks the original signed tag. It can reuse a byte-matched frozen
R2.1 release supplied via `AGENTCOTTAGE_FROZEN_R21`. The replay checks
the binary and adapter before loading or invoking them.

```sh
set -eu
set -o pipefail
study=docs/research/development/stage1-proof-replay
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
baseline=4a54d16c42006f2ffdcbcfb36e419efa0b325f38
tag=c5bff0b55be6e37261740082b231c78c7b152300
test "$(git rev-parse "$tag^{}")" = "$baseline"
git show "$baseline:docs/research/evidence/v2/allowed-signers" > "$out/allowed-signers"
git -c "gpg.ssh.allowedSignersFile=$out/allowed-signers" verify-tag "$tag"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
if [ -z "${AGENTCOTTAGE_FROZEN_R21:-}" ]; then
  mkdir "$out/frozen"
  git archive "$baseline" -- docs/research/r2 | tar -xf - -C "$out/frozen"
  (
    cd "$out/frozen"
    RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
      timeout 60 cargo build --offline --locked --release --manifest-path docs/research/r2/Cargo.toml
  )
fi
frozen=${AGENTCOTTAGE_FROZEN_R21:-"$out/frozen/docs/research/r2/target/release/agentcottage-research"}
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" \
  "$frozen" "$out/projection.py" "$out/replay"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$study/summary.json" "$out/replay/summary.json"
```

[Exact verification log](verification.log) ·
[Baseline startup and exit](red.log) ·
[First transcripts and meter](first.tar.gz)

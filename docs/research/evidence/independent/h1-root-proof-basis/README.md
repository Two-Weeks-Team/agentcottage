# Independent review of the H1 root proof basis and refresh charge

Reviewed evidence head `6426f0f4aab3221ae06f5ac5fad135effca097d5` and implementation `dacd8d8cd4a802f2ab9bbc7cbe85f7cd699d3c83`. The registration at `f2bff0f405abbb0149741d2434db1fe0bba87408` and refresh addendum at `cf2d1db6206c6ed6ad3236c5e62f06af41227daa` precede the implementation. This is a project-internal review of retained public development captures and assigned preparation costs. The source manifest SHA-256 is `49314911a6bc7cb91c1ce250d1c480ae186125bc87a3ae0429ed93b43e645acf`. All 13 entries verified. The locked offline archive passed 104 tests (58 R2, 19 M2 rehearsal, 27 H3), format and strict Clippy.

## Cost and provenance findings

Both replays matched all 67 files in the original result archive, including the three legacy audit outputs. The three new positive outputs and all six original refusals were identical. Refusals covered missing basis, wrong root, duplicate basis, timeout with no existing inventory, incorrect basis pin and missing refresh allocation. Each exited 2 and wrote zero stdout bytes.

The independent recount resolved each proof-use and access citation in the positive cases against the original public capture. All three have four candidate proof-reliant roots. Each arm retains 12/12 correct source decisions. The schedule-only arm dispatched 26 requests in each case.

| First attachment losses | Observed candidate schedule | Assigned acquisition and refresh | Charged candidate / broadcast | Cost gate |
| --- | ---: | --- | --- | --- |
| Both outside the preloaded root (`0110`) | 17 | Timeout only | 18 / 26 | Pass |
| Both outside the preloaded root (`0110`) | 17 | Timeout and separate delivered refresh | 19 / 26 | Fail |
| One at the preloaded root (`0011`) | 16 | Timeout and separate delivered refresh | 18 / 26 | Pass |

The distinct refresh uses a new meter ID and is charged once. The trace remains the same for the two `0110` rows. The additional request is an assigned sensitivity condition. The earlier preloaded-proof study retains its different two-charge profile, a timeout and retry. [Independent recomputation](first.json) · [Earlier fixture review](../h1-preloaded-proof/README.md)

Three additional synthetic probes were repeated on both replay copies. A delivered refresh with `authorization: denied` and no pre-existing inventory exited 2 with empty stdout. The other two used correctly rehashed inputs with either an unresolved proof citation or a supplied reliance flag contradicted by the retained capture. The ledger CLI exited 0 and kept the same numerical report in both cases. Independent capture reconciliation rejected each. The receipts establish the scope of the development ledger. The submitted references and flags require capture corroboration to support a sealed comparison.

[Stage 1 draft 0.9](../../../INDEPENDENT-COMPARISON-DRAFT.md) records this verification requirement before admitting a fresh score. The proof used must resolve to its actual startup or reached response, current matching inventory or authorized delivery, same-root cost and permitted common history. The roles and freezes for authenticated transport, equal granted access and the independent four-arm comparison remain open. The exact-head owner transcript also records zero matching AgentCottage actors on its read-only MacMiniHome check and an empty issue list. This review used the archived transcript as a dated observation. No live M2 or H3 stage was run.

## Reproduce

Use Rust and Cargo 1.95.0 with Python 3.12.4 and cryptography 48.0.0. Run from the independent validation workspace. The source archive SHA-256 is `cc35642d4ca1492f48de59b16265a754533618a091c5540810e66c1547d5e894`. Its upstream public capture archive SHA-256 is `756a8c55c01127cbe9dfb220f5d02013e62df5980a0fc974d99dfb10e3f6fcff`. The exact development summary SHA-256 is `60ffa53fe9740b0eec3af1b74fe45162c81229d059d939e6e9dacccfd741b518`. The independent summary SHA-256 is `8c0e30c63f0fa1e62d360e3213860fbeaa22ebf62bf05ebc19b72ee1363483f9`. The original and independent replays invoke `audit-h1-root-proof-ledger-development POLICY POLICY_SHA METER METER_SHA ALLOCATION ALLOCATION_SHA BASIS BASIS_SHA` with exact byte pins. All top-level commands below exited 0. Probe exit codes are recorded in the source summary and independent receipt. Local logs and probe inputs are in `/private/tmp/agentcottage-h1-root-basis-review.VnR7P7`.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h1-root-proof-basis"
head=6426f0f4aab3221ae06f5ac5fad135effca097d5
scratch=$(mktemp -d)
mkdir "$scratch/source" "$scratch/reference"
git -C "$checkout" diff --check cfca075aa557bf17f286c7399001efcce11404dc "$head"
git -C "$checkout" diff --exit-code dacd8d8cd4a802f2ab9bbc7cbe85f7cd699d3c83 "$head" -- docs/research/r2
git -C "$checkout" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} \
  docs/research/development/{h1-root-proof-basis,h1-preloaded-proof,h1-stream-ledger} \
  docs/research/development/h1-signed/{signed.fixture.json,trust.fixture.json} \
  | tar -xf - -C "$scratch/source"
cd "$scratch/source"
study=docs/research/development/h1-root-proof-basis
upstream=docs/research/development/h1-preloaded-proof/first.tar.gz
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d ' ' -f 1)" = 49314911a6bc7cb91c1ce250d1c480ae186125bc87a3ae0429ed93b43e645acf
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
export CARGO_TARGET_DIR="$scratch/target"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin="$CARGO_TARGET_DIR/debug/agentcottage-research"
for run in first replay; do
  timeout 60 python3 -B "$study/replay.py" "$bin" "$scratch/$run"
  diff -qr "$scratch/$run" "$scratch/reference"
  cmp "$scratch/$run/summary.json" "$study/summary.json"
  timeout 60 python3 -B "$review/verify.py" "$bin" "$scratch/$run" "$upstream" "$scratch/$run-admission" > "$scratch/$run-verified.json"
  cmp "$scratch/$run-verified.json" "$review/first.json"
done
diff -qr "$scratch/first-admission" "$scratch/replay-admission"
```

# Independent H1 preloaded-proof development review

Reviewed exact evidence head `cfca075aa557bf17f286c7399001efcce11404dc`, candidate and replay `6e44d64d5c4ea9524db099b8fc8ab88d437984e8`, and prospective fixture plan `df7cddd7194b5dbc77d5cffb410f8d95967d7dfe`. The Rust tree at the evidence head matches the candidate. The 19 manifest entries verified, and 56 locked offline Rust tests, format and strict Clippy passed. This project-internal review uses only public synthetic development inputs and disposable process captures.

## Source decisions and charged contacts

Replayed all 3,456 child sessions across 144 paired cells. All nine captured files matched the archived first run. An independent source tally used each public case's local and full eligible schedule receipts. Highest valid revision and conflict determined the expected dispositions. All 12 source decisions matched in each arm of every cell, and paired launcher pins and private reply digests matched in the capture. The replay retains separate Rust tests for epoch and pin changes, expiry, advisory evidence, wrong-root signatures, duplicate roles and fallback with a newer receipt. The source tally covers only the declared 12-root cohort with delivered schedule responses.

The audit independently recounted the 26 scheduled contacts, actual candidate dispatches and assigned preparation contacts from the paired traces and meter report. The timed-out first preparation attempt is charged. The following table shows the cases with exactly two first attachment losses. Each row includes 18 combinations of lost attachment positions and omitted witness role.

| Preload disposition | Preparation contacts | Candidate charged contacts | Passes at 18 or fewer |
| --- | ---: | ---: | ---: |
| Current and bound | 0 | 16–17 | 18/18 |
| Current and bound | 1 | 17–18 | 18/18 |
| Current and bound | 2 | 18–19 | 9/18 |
| Missing | 0 | 18 | 18/18 |
| Missing | 1 | 19 | 0/18 |
| Missing | 2 | 20 | 0/18 |
| Cross-root replay | 0 | 18 | 18/18 |
| Cross-root replay | 1 | 19 | 0/18 |
| Cross-root replay | 2 | 20 | 0/18 |

Across all masks there are 216 passes and 216 failures in the 432 assigned cost profiles. The valid preload passes 48/48, 42/48 and 24/48 cells at zero, one and two additional contacts. Missing and cross-root preloads each pass 33/48, 15/48 and 3/48. A valid preload with one charge uses 17 contacts if one of the two first losses is at the preassigned root and 18 otherwise. The earlier broker ledger replay also matched its 12 original files across 51 paired cells and 204 cost profiles. Its three no-proof cells at zero preparation cost still have 12/12 exact at 26 contacts in each arm. [Independently recomputed distributions](first.json)

## Provenance required before use in fresh comparisons

The replay observes local schedule dispatches and assigns the additional request rows. Its first assigned preparation attempt has `root: null` and `outcome: timeout`. The old arm-level audit accepts 18 versus 26 in a valid preload cell charged for that attempt alone. It establishes the cost of the supplied charge scenario. Proof availability at that root and at the other proof-reliant roots still depends on the pre-existing fixture inventory. Promotion requires a current, attributable proof basis for every proof-reliant arm and root, with immutable inventory, actual delivery or acquisition records and identical authorized access, measured independently of either policy. A charged failed request alone cannot establish availability. The separately registered root-level audit plan `f2bff0f405abbb0149741d2434db1fe0bba87408` takes up this defect in the accounting contract. Its implementation falls outside this reviewed head.

Preload missingness in these 144 cells is a different assignment from the frozen direct-registry cross. The development control is schedule broadcast. The frozen R2.1 treatment, genuinely independent fourth arm, authenticated transport and witness capture, untouched case custody and representative field observations are still required by the prospective comparison. [Stage 1 comparison draft](../../../INDEPENDENT-COMPARISON-DRAFT.md)

## Figure and replay

The rendered PNG matched the archived image. Visual review confirmed the two-loss subset, 26-contact denominator, cost ranges, 18-contact cutoff and synthetic scope. The figure SHA-256 is `a2c5571b985e45da421445bcc0ec63c75fae56ef922cdc91e07000c754e58f65`. Its summary SHA-256 is `c44d38d8cfc54083cc3d2ab1a7780dda1c8e34fb9673c948800746e44fd44987`. The exact paths, renderer and first-run archive digests are recorded in [review.json](review.json).

Run from the independent validation checkout, with `checkout` pointing to the local repository containing the reviewed commit. Rust and Cargo 1.95.0, Python 3.12.4 with cryptography 48.0.0, and an existing Python 3.12.12 environment with Matplotlib 3.10.8 were used. The first extraction omitted two public signed test dependencies and exited 101. The corrected extraction below includes both. The supplied offline `uv run --offline --no-project --with 'matplotlib==3.10.8'` exited 1 because the resolver could not locate the package. Rendering directly with the existing cached interpreter exited 0 and reproduced the summary and PNG. Both failed logs were retained in `/private/tmp/agentcottage-h1-preload-review.5BGj5e`. All commands in the corrected replay below exited 0.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h1-preloaded-proof"
renderer=${AGENTCOTTAGE_H1_RENDERER:?Specify a local interpreter with Matplotlib 3.10.8}
head=cfca075aa557bf17f286c7399001efcce11404dc
scratch=$(mktemp -d)
mkdir "$scratch/source" "$scratch/reference" "$scratch/legacy-reference"
git -C "$checkout" diff --check 6a5ca33b02d02b231d2c3745c1d190cc08154b80 "$head"
git -C "$checkout" diff --exit-code 6e44d64d5c4ea9524db099b8fc8ab88d437984e8 "$head" -- docs/research/r2
git -C "$checkout" archive "$head" -- docs/research/r2 \
  docs/research/development/{h1-preloaded-proof,h1-stream,h1-stream-ledger} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} \
  | tar -xf - -C "$scratch/source"
cd "$scratch/source"
study=docs/research/development/h1-preloaded-proof
legacy=docs/research/development/h1-stream-ledger
manifest=docs/research/r2/Cargo.toml
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d ' ' -f 1)" = ff2ae29c5c47f3fd6d2d2b7c0da411ec80356ba31a947ed36b197a54a9d14359
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
tar -xzf "$legacy/first.tar.gz" -C "$scratch/legacy-reference"
export CARGO_TARGET_DIR="$scratch/target"
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$CARGO_TARGET_DIR/debug/agentcottage-research"
for role in 1 2 3; do
  timeout 60 python3 -B "$study/replay.py" "$bin" "$role" "$scratch/replayed"
  timeout 60 python3 -B "$legacy/rehearse.py" "$bin" "$role" "$scratch/legacy-replayed"
done
diff -qr "$scratch/replayed" "$scratch/reference"
diff -qr "$scratch/legacy-replayed" "$scratch/legacy-reference"
timeout 60 "$renderer" -B "$study/render.py" "$scratch/replayed" "$scratch/contact-range.png"
cmp "$scratch/contact-range.json" "$study/contact-range.json"
cmp "$scratch/contact-range.png" "$study/contact-range.png"
for run in reference replayed; do
  timeout 60 python3 -B "$review/verify.py" "$scratch/$run" > "$scratch/independent-$run.json"
  cmp "$scratch/independent-$run.json" "$review/first.json"
done
```

# H1 cost ledger and H2 actual-write attribution review

The R2.1 comparison development work was verified first from fresh archives using the documented replay in [the frozen R2.1 projection record](../../development/r21-projection/README.md). The command `bash /private/tmp/agentcottage-r21-final.IhXUKc/reproduce.sh` exited 0 at local draft head `ba613a5eeb0a95672236d0e4de3fe0cd54d80883`. The signed binary hash, eight locked R2.1 tests, four projection tests, and both archived trace comparisons passed. This completes the current public development check. The common decoder, equivalent fault behavior, independent ownership and actual preregistration remain subject to the [Stage 1 review](../2026-12-07-STAGE1-METHODS-REVIEW.md).

| Reviewed evidence | Exact Git head | Supplied manifest SHA-256 | Rerun |
| --- | --- | --- | --- |
| H1 streamed budget | `a8c56b56f7282ee6fd06b1043a0feb029900aa64` | `1181bd609b363c124e4e5d7faf0d8ddafaebde95d96accef072c428eeea915c2` | 20 manifest entries, 42 locked offline R2 tests, format, strict Clippy, local capture replay, figure and table |
| H2 actual-write attribution | `37b5d08197aaeb8ede80b3b123dfced08ac81b96` | `48b6790d456d36b2a14235df9e8e2e1c2a0cf17df7fc4ea09e2939b8674da6b2` | 23 manifest entries, 81 locked offline tests (43 R2, 18 M2 rehearsal, 20 H3 intake), format, strict Clippy, v1 replay, two v2 replays |

## H1 local dispatch and cost

The archived CLI replay reproduced the retained twelve files byte for byte. The independent review script traversed all 51 paired cells and **1,224** child sessions, counted **2,268** actual local broker dispatches and reconciled their ordered route IDs and ordinals with the terminal policy attempts. Both arms matched the 12 assigned source decisions in every cell. For each accounting row the script reconstructed and matched the policy, meter and allocation SHA-256 values. The three pre-episode events are assigned synthetic charges, while the ordinary query events came from observed local pipe dispatch. The four cost rows for a cell reuse the same transport capture. [Machine-readable review](h1-review.json)

| Added contacts | Assigned cost rows | Met the 18-contact cap against 26 |
| --- | ---: | ---: |
| 0 | 51 | 33 |
| 1 | 51 | 15 |
| 2 | 51 | 3 |
| 3 | 51 | 0 |
| Total | 204 | 51, with 153 failures retained |

The independent CLI replay rebuilt the qualifying role-1, zero-mask ledger with two assigned preparation contacts and reproduced its audit (exit 0). Removing a during-episode dispatch from the meter and recomputing that input pin left an unmatched allocation and exited 2. Removing the allocation for the second preparation attempt and recomputing its pin also exited 2. Both returned empty stdout. The probes establish the rejection of these mismatches under a pinned policy, meter and allocation. Independently authenticated capture and complete proof acquisition accounting remain open.

The supplied synthetic figure reproduced byte for byte from the actual replay: PNG SHA-256 `ce254fe8af95c061cabe2d8eafb22ae75f4d77c2ebddf4c660de9a563e15b5dc`, TSV `806d1bfff25d99a51105d03685d6e325d2c1ceb0ac3f2ac3a7f23a2ecbdf45cb`. The archive containing the source captures is SHA-256 `b8e9c71976330654187290cf75ce21f9dbdfcc0eefa014ce1bb6ffdd12f22a64`. The visual check confirmed the 18-contact boundary, the separate no-proof row and the assigned preparation labels. H1 reviewer output SHA-256 is `1b4beea1ed2ea8a3da69076f2d95473eacf4050435b436c4d676523fbb1566cf`.

## H2 selection, actual effect and v1 compatibility

The additional case's source oracle, pinned inquiry and executor claim all identify day 81. Before the harness deleted its temporary target, the reviewer read the actual regular `0600` file directly. It contained day 80 and matched both the separate runtime read-back and the final audit byte for byte. Its SHA-256 was `a364ed0d98edd638045725c48a789451efdc9d8bcecf44d4ac96c978f821a742`. The v2 score credited independently attributed day 80, flagged the write as differing from the selection, withheld intended-effect confirmation and marked the executor claim unsupported. Removing only the runtime observation retained the audit effect and removed attribution credit. [Reviewed file bytes, scopes and exits](h2-review.json)

The v1 replay of the original 13 records preserved all five compatibility artifacts, including the session capture. Its score SHA-256 is `ea9005e2cdce3f75cf06a7e6a45b115f4ed414a0737ee9ba99c53b72bb8c3e0c`. The two v2 runs preserved all six artifacts on 14 records, with score SHA-256 `3dbc97db6e1e9df6b13e32b90fc9db6b97fd3d76308a0edc4080334669951456`. Four independent rejection probes supplied a wrong, syntactically valid 64-character digest for records or oracle to each entry point. All exited 2 with empty stdout and the static message for the affected input. No diagnostic contained a path. These checks cover the new development CLI and the specific audit/read-back conditions. They leave enrollment and independent external effect capture open. H2 reviewer output SHA-256 is `0e5a0aa7cac086747373812f741c8f443ab3a5d9d8edc8177eb4de48e377c55c`.

## Exact replay commands and exits

Run from the `independent-validation` repository root. Review used arm64 macOS, Rust/Cargo 1.95.0, Python 3.12.4, cryptography 48.0.0 and Matplotlib 3.10.8. The full commands below and both `git diff --check` checks exited 0. The intentionally refused subprocesses exited 2 as recorded above. Local build and test logs are in `/private/tmp/agentcottage-cost-effect-review.ijXrHe`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/h1-cost-h2-attribution"
scratch=$(mktemp -d)
mkdir "$scratch/h1" "$scratch/h2"
git archive a8c56b56f7282ee6fd06b1043a0feb029900aa64 -- docs/research | tar -xf - -C "$scratch/h1"
git archive 37b5d08197aaeb8ede80b3b123dfced08ac81b96 -- docs/research | tar -xf - -C "$scratch/h2"
git diff --check d8a14e4..a8c56b5
git diff --check 4bab0eb..37b5d08

verify_manifest() {
  test "$(shasum -a 256 "$1" | cut -d ' ' -f 1)" = "$2"
  shasum -a 256 -c "$1"
}
validate() {
  timeout 60 cargo test --locked --offline --manifest-path "$1"
  timeout 60 cargo fmt --check --all --manifest-path "$1"
  timeout 60 cargo clippy --locked --offline --manifest-path "$1" --all-targets -- -D warnings
}

cd "$scratch/h1"
study=docs/research/development/h1-stream-ledger
verify_manifest "$study/SHA256SUMS" 1181bd609b363c124e4e5d7faf0d8ddafaebde95d96accef072c428eeea915c2
export CARGO_TARGET_DIR="$scratch/h1-target"
manifest=docs/research/r2/Cargo.toml
validate "$manifest"
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
mkdir "$scratch/h1-preserved"
tar -xzf "$study/first.tar.gz" -C "$scratch/h1-preserved"
sh "$study/replay.sh" "$scratch/h1-replay" "$scratch/h1-target/debug/agentcottage-research"
diff -qr "$scratch/h1-replay" "$scratch/h1-preserved"
renderer=${AGENTCOTTAGE_REVIEW_RENDERER:-python3}
timeout 60 "$renderer" -B "$study/render.py" "$scratch/h1-replay" "$scratch/charged-contacts.png"
for file in charged-contacts.png charged-contacts.tsv; do cmp "$scratch/$file" "$study/$file"; done
for run in first repeat; do
  timeout 45 python3 -B "$review/review_h1.py" "$scratch/h1-replay" \
    "$scratch/h1-target/debug/agentcottage-research" "$scratch/reviewer-h1-$run" > "$scratch/reviewer-h1-$run.json"
done
cmp "$scratch/reviewer-h1-first.json" "$scratch/reviewer-h1-repeat.json"
cmp "$scratch/reviewer-h1-first.json" "$review/h1-review.json"

cd "$scratch/h2"
study=docs/research/development/h2-actual-attribution
verify_manifest "$study/SHA256SUMS" 48b6790d456d36b2a14235df9e8e2e1c2a0cf17df7fc4ea09e2939b8674da6b2
export CARGO_TARGET_DIR="$scratch/h2-target"
for crate in r2 m2-rehearsal h3-feasibility; do validate "docs/research/$crate/Cargo.toml"; done
sh "$study/replay.sh" "$scratch/h2-replay"
for file in records.json oracle.json score.json worker-probes.json session-capture.json refusal.json; do
  cmp "$scratch/h2-replay/first/$file" "$study/$file"
done
for run in first repeat; do
  timeout 45 python3 -B "$review/review_h2.py" "$scratch/h2-replay/compatible/rust-target/debug/agentcottage-research" \
    "$scratch/h2-replay" "$scratch/reviewer-h2-$run" > "$scratch/reviewer-h2-$run.json"
done
cmp "$scratch/reviewer-h2-first.json" "$scratch/reviewer-h2-repeat.json"
cmp "$scratch/reviewer-h2-first.json" "$review/h2-review.json"
```

This project-internal review uses public development fixtures in disposable local directories. Sealed data, PRs, the shared Claude draft, remote devices and live cohorts were left intact. The independent comparative study, native M2 and human H3 remain open.

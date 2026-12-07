# Registry-origin correction and conditional H3 screen review

The preceding crossed review at `abe055e6a43a350458ae3a4648b14bb19f2aa80b` was checked first. Its four verification files and manifest matched. The crossed wrapper still retains all 99 primary cells as inconclusive without an independent comparator. [Crossed review](../common-crossed-wrapper/README.md)

| Evidence | Exact Git head | Verified manifest SHA-256 | Locked checks |
| --- | --- | --- | --- |
| Registry origin correction | `a59ee2ba4e16e6c61deedcf49c5a5503d335c221` | `2ae9ec12dfff9a5d0c538755558fd8c8bfb59a86b23398b890c2138585c029fc` | 14 manifest entries, 52 R2 tests, format and strict Clippy |
| Conditional H3 bounded screen | `25ea61da9873e183b0c940631bb0fe7f34b42935` | `8e85f4c5616a7fd284b862f2a62987e8a1b76cb3ade532fddf33941675691c5e` | 15 manifest entries, 94 tests (52 R2, 18 M2 rehearsal, 24 H3), format and strict Clippy |

## Registry origin

With the same wrong fixture origin, `delivered_registry` and `empty` normalize to `origin_rejected`, null coverage and `stop: false` with decoder exit 0. Both count the registry attempt and four subsequent route attempts and finish at day 81. A matched-origin empty result has outcome `empty` and the same paid fallback. Ordinary-route wrong-origin receipt and empty controls exit 2 with empty decoder stdout. The archived paired ordinary faults still stop after one paid route attempt without a source.

The expanded tape reproduced byte for byte at SHA-256 `330daed0f81bbd9a073914a4d0abb17382945d2e107bbeef1fcc18d452c4e13a`. Projecting its original controls by removing just `registry.empty_wrong_origin` and `registry.explicit_empty` yields all previous JSON content. The separate legacy stream tape also matches byte for byte at `c91d17f743015ea28161510cefd9062b518cad284bd20a358957a7b164befa7c`. This closes the response-form discrepancy at the tested development head. Independent endpoint identity and authenticated delivery still require external evidence. [Source and refusal records](origin-review.json)

## H3 conditional hard-support calculation

For each matched block, let `T` and `C` be the maximum planning caps for total active time and total fully loaded cost over the three episodes, and let `n` be the assigned cases per arm. The hypothetical hard support requires those caps to contain potential outcomes under every allowed assignment, including follow-up, with independent blocks. The code cannot establish that a planning cap provides that support. Orient all three measures so that a nonpositive upper bound favors the staffed arm.

| Measure | Block numerator | Assumed support | Pooled divisor |
| --- | --- | --- | --- |
| Active time | `5 × staffed − 4 × control` | `[-4T, 5T]` | `5 × Σ n` |
| Fully loaded cost | `staffed − control` | `[-C, C]` | `Σ n` |
| Verified acceptable quality | `20 × (control acceptable − staffed acceptable) − n` | `[-21n, 19n]` | `20 × Σ n` |

For support widths `wᵢ`, the one-sided 95% calculation adds `sqrt(log(20) × Σ wᵢ² / 2)` to the sum of adverse observed upper endpoints before dividing by the pooled divisor. The analogous lower tail subtracts that radius from the pooled lower endpoints. The two tails have separate one-sided meanings. The separate calculation reproduced the six retained rows within `1e-9` and both Rust replays reproduced the TSV byte for byte at `6febbe16b50a89c5a44072a0ac1c6568976a787524f0a7898d72594b7ca17837`. In the heterogeneous example, the observed pooled interval was `[30/50,39/50]` and the support widths were 60 and 200. This confirms weighting by assigned cases and the endpoint's scale.

| Synthetic blocks | Time upper margin as fraction of `T` | Cost upper margin as fraction of `C` | Quality upper adverse margin |
| ---: | ---: | ---: | ---: |
| 12 | +0.560943 | +0.631604 | +65.66 percentage points |
| 60 | +0.209402 | +0.241003 | +26.60 percentage points |

All three endpoints remain unresolved even in this favorable one-case-per-block model. The quality bound reaches zero at 2,397 blocks for the exact zero-loss fixture. It is a property of this bound and that synthetic profile. The separate rare-cost stress test again gave 9,062 and 6,144 false positives out of 10,000 at 12 and 60 blocks. It uses the provisional paired-t method and serves as a different development check.

The archived missing-data test held the denominator at 12 assigned cases per arm with zero observed episodes. Time and cost retained adverse ranges and the possibility of zero control totals. Missing assignments got no verified quality credit. A separate stopped-episode fixture retained 12 assigned cases per arm, one stop and one unresolved authority incident. Out-of-envelope inputs caused refusal. The local public CLI independently refused hash-pinned development-tagged inputs with exit 2, empty stdout and `descriptive feasibility requires independently observed work episodes`. No human work was used in these checks. Real feasibility, prospective coverage, joint power, confirmation and enrollment remain open. [Independent arithmetic and CLI refusal](h3-review.json)

## Reproduction and exits

Use Rust/Cargo 1.95.0 and Python 3.12.4. The origin replay uses macOS and the [signed frozen R2.1 binary](../../development/r21-projection/README.md); set `AGENTCOTTAGE_FROZEN_R21` to its absolute path. The successful commands and comparisons below exited 0, with expected exit 2 on the scoped decoder and H3 CLI refusals. The initial reviewer JSON comparison omitted the wrong two output keys, and a short rare-cost test filter selected zero tests. Both were corrected to the exact keys and test name below. Local logs are in `/private/tmp/agentcottage-origin-h3-review.WCFamo`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/registry-origin-h3-bounds"
scratch=$(mktemp -d)
mkdir "$scratch/origin" "$scratch/h3"
git archive a59ee2ba4e16e6c61deedcf49c5a5503d335c221 -- docs/research | tar -xf - -C "$scratch/origin"
git archive 25ea61da9873e183b0c940631bb0fe7f34b42935 -- docs/research | tar -xf - -C "$scratch/h3"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$scratch/projection.py"
git diff --check 67e2cf5..a59ee2b
git diff --check 5ff0ed1..25ea61d
verify_manifest() {
  test "$(shasum -a 256 "$1" | cut -d ' ' -f 1)" = "$2"
  shasum -a 256 -c "$1"
}
validate() {
  timeout 60 cargo test --locked --offline --manifest-path "$1"
  timeout 60 cargo fmt --check --all --manifest-path "$1"
  timeout 60 cargo clippy --locked --offline --manifest-path "$1" --all-targets -- -D warnings
}
frozen=${AGENTCOTTAGE_FROZEN_R21:?}
test "$(shasum -a 256 "$frozen" | cut -d ' ' -f 1)" = 9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83
cd "$scratch/origin"
study=docs/research/development/registry-origin-correction
verify_manifest "$study/SHA256SUMS" 2ae9ec12dfff9a5d0c538755558fd8c8bfb59a86b23398b890c2138585c029fc
export CARGO_TARGET_DIR="$scratch/origin-target"
manifest=docs/research/r2/Cargo.toml
validate "$manifest"
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
binary="$scratch/origin-target/debug/agentcottage-research"
sh docs/research/development/common-reply-boundary/replay.sh "$scratch/origin-replay" \
  "$binary" "$frozen" "$scratch/projection.py"
cmp "$scratch/origin-replay/first.json" "$study/first.json"
jq -S 'del(.registry.empty_wrong_origin,.registry.explicit_empty)' "$scratch/origin-replay/first.json" \
  > "$scratch/prior-controls.json"
jq -S . docs/research/development/common-reply-boundary/first.json > "$scratch/expected-controls.json"
cmp "$scratch/prior-controls.json" "$scratch/expected-controls.json"
for run in first replay; do
  timeout 30 python3 -B "$review/verify.py" origin "$binary" "$scratch/origin-replay/$run.json" \
    docs/research/development/common-reply-boundary/first.json > "$scratch/review-origin-$run.json"
done
cmp "$scratch/review-origin-first.json" "$scratch/review-origin-replay.json"
cmp "$scratch/review-origin-first.json" "$review/origin-review.json"

cd "$scratch/h3"
study=docs/research/development/h3-bounded-screen
verify_manifest "$study/SHA256SUMS" 8e85f4c5616a7fd284b862f2a62987e8a1b76cb3ade532fddf33941675691c5e
export CARGO_TARGET_DIR="$scratch/h3-target"
for crate in r2 m2-rehearsal h3-feasibility; do validate "docs/research/$crate/Cargo.toml"; done
manifest=docs/research/h3-feasibility/Cargo.toml
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
for run in first replay; do
  timeout 60 cargo test --locked --offline --manifest-path "$manifest" bounded_screen -- \
    --nocapture --test-threads=1 > "$scratch/h3-bounded-$run.log" 2>&1
  rg -o 'H3_BOUNDED\t.*' "$scratch/h3-bounded-$run.log" > "$scratch/h3-bounded-$run.tsv"
  cmp "$scratch/h3-bounded-$run.tsv" "$study/profile.tsv"
  timeout 30 python3 -B "$review/verify.py" h3 "$scratch/h3-target/debug/agentcottage-h3-feasibility" \
    "$scratch/h3-bounded-$run.tsv" "$scratch/h3-bounded-$run.log" "$scratch/fixture-$run" \
    > "$scratch/review-h3-$run.json"
done
cmp "$scratch/review-h3-first.json" "$scratch/review-h3-replay.json"
cmp "$scratch/review-h3-first.json" "$review/h3-review.json"
timeout 60 cargo test --locked --offline --manifest-path "$manifest" \
  rare_recovery_cost_breaks_provisional_boundary_coverage -- --nocapture --test-threads=1 \
  > "$scratch/h3-rare.log" 2>&1
rg -o 'H3_RARE_COST\t.*' "$scratch/h3-rare.log" | cmp - docs/research/development/h3-contrasts/rare-cost-profile.tsv
```

Reviewer outputs `origin-review.json` and `h3-review.json` reproduced byte-identically at `32b87f0a19f1f39270e2a85c2986b8a708a984c7647ee30868e3eff2afd90bed` and `75868e16392157f21b0f7cf14e2695ff7f3b6c0cf43dbfb0336a0875b7094667`. Both exact archives were reviewed read-only. No existing authority, sealed input, PR, remote device, shared Claude draft or role enrollment changed.

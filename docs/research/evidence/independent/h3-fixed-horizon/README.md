# Independent H3 fixed-horizon verification

Reviewed the plan `1a4e3a0315d52b718d6b82b17274eb4be3e780b4`, implementation `acf51135670bbb86839263ef085453971987955e` and evidence head `a7768d01e1d1a501126fcd5c210055d2528e0343`. The evidence head has the same H3 implementation and registered replay bytes. The H3 crate passed 28 locked offline tests, formatting and strict Clippy. Two independent clean-archive replays matched all 20 retained files. The historical pointwise audit matched its separate archive byte for byte.

The version-2 selection screen requires the exact prespecified replicate count on each assigned cell. The original complete 10,000-draw profiles retained their reports, while missing cells and 9,999 or 10,001 draws prevented selection. All 49 sizes stayed assigned. The 12,000-draw design with only 10,000 draws per cell kept both mismatched counts for every size and withheld both selections. Missing or below-floor horizon declarations exited 2 with empty stdout. The original red log retains the prior version's parser rejection of the new horizon field.

The independent [12,000-draw contract](contract.json) was pinned at `8bdb063aa59fba5ad6f466c66550b5781efd7db6` before comparing with Rust. The threshold-tail oracle distinguished the nominal and adjusted passes at sizes 12 and 13. With exactly 12,000 assigned draws in all 98 cells, the v2 CLI exited 0, marked the grid complete, and matched both independent selections. The two generated plans, runs and full reports matched byte for byte. [Independent result](first.json)

The decision guarantee still depends on an independently fixed horizon and scored attempt, preserved run provenance and independent within-criterion replicates. These checks use assigned histograms. A consented pilot, calibrated models, real power and an empirically justified enrollment floor are still required. This verification adds no real cohort observations.

## Exact commands and digests

Use Rust/Cargo 1.95.0 and Python with SciPy 1.17.0. The evidence manifest SHA-256 is `75fa330e7f699ddfe4de8e9e8fed35bd21e64a6d7341e934b805fccf17746d4c`. The archive SHA-256 is `c92046be34d4ad32d92dd5a8875ce13fb77f8932b4dee668c1a020952529262e`, original replay summary `6c10293509bad7043d2c4388eb8de15f9fc2260415a33124dcbcc912b661ac80`, and independent summary `1e23531e902a5fdd3f9ee46f830c7b751c36fd512a899240f76ff5f4979fac86`. Lockfile, code and evidence have verified pins. All top-level checks below exited 0. The report runs through `audit-size-selection DESIGN DESIGN_SHA256 RUNS RUNS_SHA256`. Logs and replay files are under `/private/tmp/agentcottage-h3-fixed-horizon-review.b2EO1k`.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/h3-fixed-horizon"
head=a7768d01e1d1a501126fcd5c210055d2528e0343
scratch=$(mktemp -d)
mkdir "$scratch/evidence" "$scratch/reference" "$scratch/pointwise-reference"
study=docs/research/development/h3-selection-horizon
prior=docs/research/development/h3-selection-screen
pointwise=docs/research/development/h3-joint-power
git -C "$checkout" diff --check 1a4e3a0 "$head"
git -C "$checkout" diff --exit-code acf5113 "$head" -- docs/research/h3-feasibility "$study/probe.py"
git -C "$checkout" archive "$head" -- docs/research/{GOAL.md,h3-feasibility} "$study" "$prior" "$pointwise" | tar -xf - -C "$scratch/evidence"
cd "$scratch/evidence"
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
tar -xzf "$pointwise/first.tar.gz" -C "$scratch/pointwise-reference"
export CARGO_TARGET_DIR="$scratch/target"
manifest=docs/research/h3-feasibility/Cargo.toml
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$CARGO_TARGET_DIR/debug/agentcottage-h3-feasibility"
for run in first replay; do
  timeout 60 python3 -B "$study/probe.py" "$bin" "$prior/first.tar.gz" "$scratch/$run"
  diff -qr "$scratch/reference" "$scratch/$run"
  timeout 60 python3 -B "$review/verify.py" "$bin" "$review/contract.json" "$scratch/$run-independent" > "$scratch/$run-independent.json"
  cmp "$scratch/$run-independent.json" "$review/first.json"
done
diff -qr "$scratch/first-independent" "$scratch/replay-independent"
timeout 60 python3 -B "$pointwise/probe.py" "$bin" "$scratch/pointwise"
diff -qr "$scratch/pointwise-reference" "$scratch/pointwise"
```

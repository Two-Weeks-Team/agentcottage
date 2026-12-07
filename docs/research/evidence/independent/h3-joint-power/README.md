# Exact-head review of the H3 simulation power audit

The registry-origin and H3 bounded-screen review was completed at `01ef7da5bfcd1fa6f9bbb81a03eb12b84ac2f4b7`. Its manifest and all four recorded files reverified before this separate review. [Earlier exact-head review](../registry-origin-h3-bounds/README.md)

Reviewed `f5e74db6b3038fa35f385e110372c04b4fc3953e` from a clean Git archive. All 17 manifest entries matched, with manifest SHA-256 `bc62a305ea9ca6d7581d1114eeb8966c0e425ae2adb9e3dcdb70a134fd123e0e`. The fresh archive passed 97 locked offline tests (52 R2, 18 M2 rehearsal, 27 H3), strict Clippy and format. Both public probe runs matched all retained files byte for byte. This audit handles supplied development simulation aggregates.

## Joint mask and one-sided limits

`power_audit.rs` lines 21–40 add each histogram bin into the marginal count for every set bit, and read joint success directly from bin `63` (`111111`). The independent review summed the raw bins and checked all six marginals, joint counts and each rate's actual denominator in both grids. The two 91%-marginal examples use the same 10,000-replicate denominator. Their joint counts differ because in one example the 900 failed replicates are common, while in the other six separate sets of 900 replicates each fail one component.

| Development mask example | All six together | One-sided 95% lower limit | Numerical outcome |
| --- | ---: | ---: | --- |
| Common failures | 9,100 / 10,000 (91%) | 90.515389% | Above the 90% lower-limit criterion |
| Disjoint failures | 4,600 / 10,000 (46%) | 45.176147% | Below the criterion, including its upper limit |
| Exactly 90% observed joint success | 9,000 / 10,000 (90%) | 89.492888% | Inconclusive |

For observed count `k` in `n` replicates, the lower limit solves `Pr(Bin(n, p) ≥ k) = 0.05`, and the upper limit solves `Pr(Bin(n, p) ≤ k) = 0.05`, with the permitted boundary endpoints. The Rust implementation uses log-tail accumulation and bisection. The archived probe compared 1,372 endpoints with SciPy beta quantiles. The reviewer separately substituted the returned limits into the binomial survival function and CDF for 1,372 complete-grid and 1,358 incomplete-grid endpoints. The largest absolute residual from the target tail probability was `6.7956e-13`. These limits quantify Monte Carlo uncertainty per fixed cell and endpoint. Simulator validity, pilot calibration, and joint evidence across the real study remain separate. [Independent tallies, tail checks and CLI exits](first.json)

## Assigned cells, CLI and figure

The design retains 49 block sizes and two scenarios per size, for 98 planned cells in both reports. The shortened boundary cell at 60 blocks kept the actual denominator of 9,999 and `under_replicated`. The missing alternative at 60 stayed in the grid with `trials: null`, `estimates: null`, and `missing`. The complete development grid reports its first synthetic numerical pass. The incomplete report withholds that number. Both valid input shapes exited 0. An out-of-grid size, a duplicate, a missing mask bin, a changed design binding and a bad run-file digest each exited 2 with empty stdout.

The chart `joint-power.png` was rendered twice from the exact replay summary with Matplotlib 3.10.8. Both images matched the archived image SHA-256 `662e45f702a1714f8afb82f213f5c98b4d1d339fa620ad095a616067a584b2e4`. The visual check confirmed the two 91% marginal bars, the 91% and 46% joint bars, the 90% reference line and the hypothetical-fixture label. The figure shows point rates; the lower-limit decisions above come from simulation audit rows. Its source `summary.json` SHA-256 is `08690f7ad09340f5e43594318283ad54d91354134688648bb59ab262cba0f120`; its renderer SHA-256 is `5ec9adf5d267e4c6e767063fba52854988a0fbf2e998d84cc0b775abee8d605e`. The source evidence archive SHA-256 is `280b1645b73821a1a863ba3a710382e0c4357643ab520dd8a9397da7773369d3`.

## Exact commands and exits

Use Rust/Cargo 1.95.0, Python 3.12.4, SciPy 1.17.0 and Matplotlib 3.10.8. The default Python had SciPy and lacked Matplotlib. Rendering used the existing environment selected by `AGENTCOTTAGE_H3_RENDERER`. Successful top-level commands exited 0; the five refused CLI cases had the expected exit 2. Raw logs are in `/private/tmp/agentcottage-h3-power-review.8PNFGu`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/h3-joint-power"
scratch=$(mktemp -d)
mkdir "$scratch/clean" "$scratch/reference"
git archive f5e74db6b3038fa35f385e110372c04b4fc3953e -- docs/research | tar -xf - -C "$scratch/clean"
git diff --check 4cdab82..f5e74db
cd "$scratch/clean"
study=docs/research/development/h3-joint-power
test "$(shasum -a 256 "$study/SHA256SUMS" | cut -d ' ' -f 1)" = bc62a305ea9ca6d7581d1114eeb8966c0e425ae2adb9e3dcdb70a134fd123e0e
shasum -a 256 -c "$study/SHA256SUMS"
export CARGO_TARGET_DIR="$scratch/target"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo fmt --check --all --manifest-path "$manifest"
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
timeout 60 cargo build --locked --offline --manifest-path docs/research/h3-feasibility/Cargo.toml
bin="$scratch/target/debug/agentcottage-h3-feasibility"
renderer=${AGENTCOTTAGE_H3_RENDERER:-python3}
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
for run in first replay; do
  timeout 60 python3 -B "$study/probe.py" "$bin" "$scratch/$run" > "$scratch/$run.console.json"
  diff -qr "$scratch/$run" "$scratch/reference"
  timeout 60 "$renderer" -B "$study/render.py" "$scratch/$run/summary.json" "$scratch/$run.png"
  cmp "$scratch/$run.png" "$study/joint-power.png"
  timeout 60 python3 -B "$review/verify.py" "$bin" "$scratch/$run" \
    > "$scratch/independent-$run.json"
done
diff -qr "$scratch/first" "$scratch/replay"
cmp "$scratch/first/summary.json" "$study/summary.json"
cmp "$scratch/independent-first.json" "$scratch/independent-replay.json"
cmp "$scratch/independent-first.json" "$review/first.json"
```

Both reproductions invoke `audit-simulation-power DESIGN DESIGN_SHA256 RUNS RUNS_SHA256` through the exact archived probe. The independent verifier repeats the same CLI invocation on the valid and refused inputs. The replayed `full-audit.json` SHA-256 is `e2bba41c7a5490b3a5e5ebab95b81baa6fe5fe160612f711a2c70f0d1c60d9c3`. The `incomplete-audit.json` SHA-256 is `669f0a485dc0705ce6254786e0d89a87cb87ed6ec1d2e659adcb0aad5faf8a23`. The review result SHA-256 is `2cd73b6b06a381e2130e9b22ee3d055e814982bbff7039b993ee7910bcca248f`.

The review did not run a real-work conversion, select a confirmatory sample size, open sealed data, change a remote device or modify an existing PR. The H3 feasibility pilot and live study remain open.

# H3 pilot covariance and joint calibration limits

This project-internal development check exercised the existing H3 `sample_moments` function at `aee851c8e3a3714a056a48d5325200a960f596fc`, crate tree `f8302431b3fece456e556f51b4af8511df66f835`. The [plan and synthetic vectors](PLAN.md) were frozen at `c908e3001ecdaeca303a46a7b00e52866feb700c`. The scratch probe and exact rational oracle were pinned at `126a597d0da719166ea673e62ddfb18d152dce55`. The [first Rust output](first-moments.jsonl) contains four synthetic moment records. The independent [result](first.json) retains the exact raw and six-contrast covariance matrices.

For a centered matrix `X` with `m` complete rows, the sample covariance is `XᵀX/(m−1)`. It has the same rank as `X`, at most `m−1`. Applying the six prespecified linear contrasts cannot increase that rank. Positive individual variances can coexist with a singular joint covariance.

| Synthetic view | Assigned cases per arm | Complete triples | Raw covariance rank | Six-contrast rank |
| --- | ---: | ---: | ---: | ---: |
| Six complete | 120 | 6 | 5 of 9 | 5 of 6 |
| Six assigned, one missing-cost triple | 120 | 5 | 4 of 9 | 4 of 6 |
| Seven complete | 140 | 7 | 6 of 9 | 6 of 6 |
| Ten complete | 200 | 10 | 9 of 9 | 6 of 6 |

All 360 Rust mean and covariance cells agreed with independent rational arithmetic at an absolute tolerance of `1e-12`. Projecting the raw covariance and directly recomputing the six-contrast covariance agreed exactly in rational arithmetic. All six marginal contrast variances were positive in every view. The missing-cost view supplies five complete vectors to the scratch call and separately retains the frozen 120 assignment slots per arm. This test exercises the moments calculation on those inputs. The live intake and the completeness of its time and cost evidence still require independent verification.

An empirical resample of minimum-pilot complete blocks stays in the observed affine span. Sample rank alone gives no evidence about population variation outside that span. A positive-definite extension, if used, needs a prospectively justified dependence model and sensitivity checks. The six-triple feasibility floor and the confirmation search of 12 to 60 independent blocks retain their existing values. Required coverage, joint power and confirmatory size depend on the actual authorized pilot and separately frozen methods. This check uses zero real pilot observations and sets no enrollment floor.

## Exact replay

From this worktree, use Rust/Cargo 1.95.0 and Python 3.12.4. The two clean exports each passed one focused test, with 31 existing library tests filtered. The Cargo and oracle commands and both comparisons exited 0. The Rust moment records and the exact rational summaries replayed byte for byte. [First log](first.log) · [Repeat log](repeat.log)

```sh
set -eu
review=docs/research/evidence/independent/h3-pilot-covariance-rank
scratch=$(mktemp -d)
head=aee851c8e3a3714a056a48d5325200a960f596fc
git -C ../hypothesis-validation archive "$head" -- docs/research/h3-feasibility > "$scratch/exact.tar"
probe=report::pilot_covariance_rank_review::emits_existing_moments_on_the_frozen_synthetic_rows
for run in first repeat; do
  mkdir "$scratch/$run"
  tar -xf "$scratch/exact.tar" -C "$scratch/$run"
  h3="$scratch/$run/docs/research/h3-feasibility"
  printf '\n' >> "$h3/src/report.rs"
  cat "$review/probe.rs" >> "$h3/src/report.rs"
  cp "$review/fixture.json" "$h3/src/pilot_covariance_rank_fixture.json"
  timeout 55 cargo test --locked --offline --manifest-path "$h3/Cargo.toml" \
    --target-dir "$scratch/$run/target" --lib "$probe" -- --exact --nocapture > "$scratch/$run.log" 2>&1
  rg '^\{"' "$scratch/$run.log" > "$scratch/$run-moments.jsonl"
  timeout 8 python3 -B "$review/verify.py" "$review/fixture.json" "$scratch/$run-moments.jsonl" > "$scratch/$run.json"
  cmp "$scratch/$run-moments.jsonl" "$review/first-moments.jsonl"
  cmp "$scratch/$run.json" "$review/first.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

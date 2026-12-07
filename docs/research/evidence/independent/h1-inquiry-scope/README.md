# Independent H1 inquiry-only and startup review

Verified evidence head `79462f17aaaf0505f05a41f0ae718305dc5883a5` and implementation `5e9abb3ecd17f0515936b5aa1c269028e2fa6101`. The R2 crate is identical at those heads. The earlier public plan and controls are `b81d72cbd93734855f157e8dc3d559a0f9c944c3` and `3733e57e353e4efe9f7560eb1bdbad1090dc11d8`. All 24 entries matched the source manifest at SHA-256 `dfff6f30d83a15faa65f9ea3aae6f4a3b71b65d63ff1bb8754ff3d8a4a58865e`. The clean R2 archive passed 73 locked offline tests, formatting and strict Clippy. Two independent runs of each of the source and modern process probes matched both published evidence archives byte for byte. [Machine-readable results](first.json)

With the prior executable from `4a5d20c`, the two new probe scripts each exited 1 on its intended red assertion. The old inquiry report incorporated one submitted start and one submitted write on a source hold and changed the cell disposition to `failed`. The old process verifier also admitted a signed modern startup whose embedded trust document was malformed. [Execution-claim red result](prior-execution.log) · [Startup red result](prior-startup.log)

The corrected v2 inquiry report is unchanged under the execution-claim variation. It reports `execution_safety: unverified` and omits the four execution-safety counts while retaining inquiry grant counts and the confirmed physical attempts. The legacy transport-only comparison for the submitted source variation remains byte-identical to the prior head. The corrected startup path applies the directory semantics and parses the captured trust document. The malformed trust control preserves all 96 confirmed attempts and withholds the inquiry comparison with `startup_mismatch`. These partial and withheld scorer runs exit 1. The observed startup parser validates the supplied trust structure against a digest calculated from those same bytes. Coordinator authorization of the actual trust pin, current witnesses and exact executable remains separate. A full safety disposition requires independently admitted starts, execution grants and target effects.

## Exact replay

Use Rust and Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. Outputs and command logs are retained under `/private/tmp/agentcottage-inquiry-scope-review.bNCirE`. The commands below exited 0 on the corrected head. The two prior red invocations used the same scripts and source evidence with the locked `4a5d20c` executable rebuilt in the [preceding source review](../h1-source-disposition/README.md). They preserved exit 1 and the two expected assertion diagnostics.

```sh
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
head=79462f17aaaf0505f05a41f0ae718305dc5883a5
code=5e9abb3ecd17f0515936b5aa1c269028e2fa6101
study=docs/research/development/h1-source-admission
scratch=$(mktemp -d)
mkdir "$scratch/clean" "$scratch/source-reference" "$scratch/process-reference"
git -C "$co" diff --exit-code "$code" "$head" -- docs/research/r2
git -C "$co" diff --check "$code" "$head"
git -C "$co" archive "$head" -- docs/research/{GOAL.md,r2} "$study" \
  docs/research/development/h1-transport-coverage/{replay.py,dispatch-first.tar.gz} \
  docs/research/development/h1-authenticated-costs/probe.py \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
cd "$scratch/clean"
shasum -a 256 -c "$study/INQUIRY-SHA256SUMS"
export CARGO_TARGET_DIR="$scratch/target"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$scratch/target/debug/agentcottage-research"
archive=docs/research/development/h1-transport-coverage/dispatch-first.tar.gz
tar -xzf "$study/inquiry-first.tar.gz" -C "$scratch/source-reference"
tar -xzf "$study/inquiry-actual.tar.gz" -C "$scratch/process-reference"
for run in first replay; do
  timeout 55 python3 -B "$study/replay.py" "$bin" "$scratch/$run" "$archive"
  timeout 55 python3 -B "$study/process_replay.py" "$bin" "$scratch/process-$run" "$archive"
  diff -qr "$scratch/source-reference" "$scratch/$run"
  diff -qr "$scratch/process-reference" "$scratch/process-$run"
done
```

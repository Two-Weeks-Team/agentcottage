# H3 rare recovery cost and the power gate

Public synthetic stress evidence · 2026-12-08

The [prospective plan](PLAN.md) fixes a pair of synthetic distributions
under the existing [H3 protocol](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work).
In the favorable distribution, the staffed arm costs 85 and both controls
cost 100. In the boundary-null distribution, the staffed arm costs 85 in
127 of 128 cases in expectation. With probability 1/128, its total
staffed cost is 2,005, an increment of 1,920. Its average cost is exactly 100. Time and quality
stay at the favorable values in both distributions.

When none of the `n` matched triples contains the spike, the entire
observed outcome has the same distribution as under the favorable model.
That event occurs with probability `(127/128)^n` under the null. If a
decision rule supports H3 with probability `q` under the favorable model,
its false-positive probability under this null is at least
`q × (127/128)^n`. Thus a level-0.05 decision rule has power at most
`0.05 / (127/128)^n` for this model pair.

| Independent matched triples | Exact null probability of the favorable record | Simulated cost-null false positives | Highest possible joint power at 5% null error |
| ---: | ---: | ---: | ---: |
| 12 | 91.02% | 9,133/10,000 | 5.49% |
| 60 | 62.46% | 6,147/10,000 | 8.00% |

![Synthetic boundary-null error and maximum power from 12 to 60 matched triples](h3-rare-tail.png)

For this pair, 369 independent triples is the first size where the
necessary inequality permits 90% power. That number describes the model
pair and is a necessary condition only. The provisional paired t rule
has an upper bound below the cost margin on all no-spike draws and fails
when it sees a spike anywhere in the 12–60 range. This explains the
simulated false-positive rate without presuming what happens in the field.

The fixed [audit design](../../h3-feasibility/src/tests/rare_cost_power/design.json)
and [seed and critical values](../../h3-feasibility/src/tests/rare_cost_power/parameters.json)
are byte-identical to their committed values at `6fb4222`, before
qualification results. The Rust rehearsal generated 10,000 trials per
scenario per size, or 1,470,000 total. Both cost components share the same
rare recovery event within a trial. A separate common-shock boundary
scenario exercises all six null margins. The deterministic favorable
scenario exercises the joint alternative. The existing fixed-horizon
auditor retained all 49 sizes and selected no size under either the
nominal or adjusted screen. The independent NumPy/SciPy calculation
recreated every decision histogram from spike-count histograms and
reconciled the exact cost-no-shock probabilities and power limits using
rational arithmetic. The rate differences across all simulated boundary
cells were at most 1.04 percentage points from the analytical values.

The rare event cost is 20.05 times the control cost. A verified hard
support that excludes this event would exclude this specific witness.
The pilot needs independent recovery-time and billing observations
including stopped and followed-up episodes, plus defensible support or
tail assumptions, before using the power audit to select a real study.
The current study has no observed field distribution and no real
feasibility or confirmatory result. [Live recheck](readiness.log)

## Reproduce

Use Rust and Cargo 1.95.0, Python 3.12.4 with NumPy and SciPy 1.17.0,
and the existing offline Matplotlib 3.10.8 cache. Cargo and plotting
run offline. The production size audit is unchanged.

```sh
set -eu
stage=docs/research/development/h3-rare-tail-witness
manifest=docs/research/h3-feasibility/Cargo.toml
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 55 cargo build --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
timeout 55 cargo test --offline --locked --manifest-path "$manifest" --target-dir "$out/target" \
  rare_cost_power -- --nocapture --test-threads=1 > "$out/raw.log" 2>&1
timeout 25 python3 -B "$stage/collect.py" "$out/target/debug/agentcottage-h3-feasibility" \
  "$out/raw.log" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
timeout 20 uv run --offline --no-project --python 3.12 --with matplotlib==3.10.8 python -B \
  "$stage/render.py" "$out/replay/analytic-witness.json" "$out"
cmp "$stage/h3-rare-tail.png" "$out/h3-rare-tail.png"
cmp "$stage/figure-evidence.json" "$out/figure-evidence.json"
```

[First trial and audit records](first.tar.gz) · [Numerical summary](summary.json)
· [Verification log](verification.log)

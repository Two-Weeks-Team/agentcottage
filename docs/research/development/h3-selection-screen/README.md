# H3 Monte Carlo size-selection diagnostic

Development evidence · 2026-12-08

The [prospective development plan](PLAN.md) is pinned at
`af1a71a09a24226a9f9b2ca1820239773a4132ac`. The implementation and
probe are pinned at `1035e74b0053ffe07b00ced2eff7574f36efa027`.

The existing pointwise audit can report the first size whose
individual Monte Carlo limits pass. The separate `audit-size-selection`
command uses the same pinned inputs and all 49 assigned sizes. It
calculates exact one-sided bounds at `0.05 / 49`. Each size must pass
both its worst boundary-null component and its lowest all-six
power across the alternatives. If a size is truly inadequate
under the assigned models, a pass requires certifying at least
one inadequate endpoint. Summing the per-size false-certification
bounds keeps the risk of any false certification across the fixed
search at most 5%. This is a conjunction argument under independent
Bernoulli replicates within each criterion. It does not require
independent sizes or imply simultaneous coverage of all endpoints.

| Synthetic profile | Block size | Worst null upper bound | Lowest joint power lower bound | Adjusted result |
| --- | ---: | ---: | ---: | --- |
| 9,070 all-six successes, 350 boundary successes | 12 | 4.1035% | 89.7719% | Below power floor |
| 9,100 all-six successes, 350 boundary successes | 13 | 4.1035% | 90.0848% | Meets both thresholds |
| 9,500 all-six successes, 440 boundary successes | 12 | 5.0686% | 94.2923% | Above false-positive ceiling |

Both complete fixture grids selected 12 under the nominal calculation
and 13 under the selection adjustment. Both selections were withheld
when the last size had 9,999 boundary draws and a missing alternative.
All assigned sizes and both deficiencies are preserved. Duplicate
cells and an incorrect input digest each returned exit 2 and empty
stdout. SciPy 1.17.0 independently matched all 98 adjusted bounds
within `2.8e-15` absolute error. The earlier H3 pointwise report and
the new public replays reproduced byte for byte. [Probe summary](summary.json) ·
[Exact input and output archive](first.tar.gz) · [Verification](verification.log)

![Adjusted synthetic H3 screening bounds against the two thresholds](selection-screen.png)

The inputs are developer-assigned histograms. This tests the screen
and gives an analytic guarantee for the fixed search conditional on the
simulation assumptions. The real design still requires a consented
pilot, an independently validated simulator and coverage assessment,
and a prospectively frozen confirmatory method and enrollment floor.
The synthetic value of 13 does not set an enrollment target.

## Reproduce

Use Git, Rust and Cargo 1.95.0, Python with SciPy 1.17.0 and, for
the figure, Python with Matplotlib 3.10.8. Work from the exact evidence
head. Cargo dependencies must be available in the offline cache.

```sh
study=docs/research/development/h3-selection-screen
old=docs/research/development/h3-joint-power
out=$(mktemp -d)
mkdir "$out/reference" "$out/old-reference"
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
tar -xzf "$old/first.tar.gz" -C "$out/old-reference"
cargo build --offline --locked --manifest-path docs/research/h3-feasibility/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-h3-feasibility"
python3 -B "$study/probe.py" "$bin" "$out/selection"
python3 -B "$old/probe.py" "$bin" "$out/pointwise"
diff -qr "$out/reference" "$out/selection"
diff -qr "$out/old-reference" "$out/pointwise"
python3 -B "$study/render.py" "$out/selection/summary.json" "$out/selection-screen.png"
cmp "$study/selection-screen.png" "$out/selection-screen.png"
```

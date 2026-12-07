# H3 fixed simulation horizon

Reviewed-gap correction · 2026-12-08

The exact-head review of private draft PR #24 at
`8404fbf32bed17c4d6047afe811e84ce9fd28fd8` confirmed the original
[public results and figure](../h3-selection-screen/README.md). It
found one Important condition for the inference. The binomial limits
are fixed-horizon. A simulator that stops, extends or reruns based on
interim outcomes can invalidate them.

The [prospective correction](PLAN.md) was committed at
`1a4e3a0315d52b718d6b82b17274eb4be3e780b4` before implementation
`acf51135670bbb86839263ef085453971987955e`. The version-2 adjusted
report requires `fixed_replicates_per_cell` in the pinned design.
The count is common to all assigned cells and at least 10,000. The
report records that count and compares each assigned cell against
it exactly. Missing, short and overrun cells stay in the grid,
with no screening decision for that cell and no size selected
from the incomplete grid. The separate historical pointwise
command and its input/output behavior are preserved.

An independent analyst must fix the horizon and the scored attempt
or an outcome-independent rule for selecting it before observing
simulated outcomes. Preserve all attempts and replay bytes. The
per-criterion replicates must be independent and identically
distributed within each cell. The binary checks the input pins and
counts. Review of the run, seeds and attempt log establishes whether
interim information affected stopping or selection. Every historical
result and figure remains available at the original head.

| Public probe | Reproduced disposition |
| --- | --- |
| Two complete 10,000-draw grids and the original incomplete grid | All three audited values matched the reviewed originals, apart from the version and explicit horizon in the new reports. |
| One 10,001-draw overrun against a 10,000 horizon | All 49 sizes retained, offending count visible and both selections withheld. |
| 10,000 draws per cell against a 12,000 horizon | All 49 sizes and both short cells per size retained, with both selections withheld. |
| Unspecified horizon and 9,999 as the declared horizon | Both exited 2 with empty stdout. |

The clean archive passed 111 locked offline tests, formatting and
strict Clippy. The corrected replay matched every retained file,
and the original pointwise replay remained byte-identical. Actual H3
pilot calibration, enrollment and confirmation remain open.
[Exact inputs and outputs](first.tar.gz) · [Verification](verification.log)

## Reproduce

Use Rust and Cargo 1.95.0 and Python with SciPy 1.17.0 for the
pointwise replay. Run from the exact evidence head.

```sh
study=docs/research/development/h3-selection-horizon
original=docs/research/development/h3-selection-screen
pointwise=docs/research/development/h3-joint-power
out=$(mktemp -d)
mkdir "$out/reference" "$out/pointwise-reference"
shasum -a 256 -c "$study/SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
tar -xzf "$pointwise/first.tar.gz" -C "$out/pointwise-reference"
cargo build --offline --locked --manifest-path docs/research/h3-feasibility/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-h3-feasibility"
python3 -B "$study/probe.py" "$bin" "$original/first.tar.gz" "$out/adjusted"
python3 -B "$pointwise/probe.py" "$bin" "$out/pointwise"
diff -qr "$out/reference" "$out/adjusted"
diff -qr "$out/pointwise-reference" "$out/pointwise"
```

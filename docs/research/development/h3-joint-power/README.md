# H3 joint power audit

Development evidence · 2026-12-07

The [test protocol](PLAN.md) was registered at `4cdab82`. The
clean implementation and public replay are
`21f38b5e565c65fdf97dd5e933ddb855de66a427`.

The audit reads a SHA-256-pinned simulation design and a separately
pinned run file. Each run cell keeps a histogram of which of the
six components passed in the same replicate. The design records
the boundary nulls per scenario. The audit tracks all 49 planned
block sizes from 12 through 60 and counts the all-six outcomes
directly. It retains short and absent cells in the grid.

| Prespecified synthetic example | Each component | All six together | One-sided 95% lower limit for the joint rate |
| --- | ---: | ---: | ---: |
| The same 900 replicates fail all components | 91% | 91% | 90.515% |
| Six different sets of 900 replicates fail one component each | 91% | 46% | 45.176% |
| Exactly 9,000 replicates pass all six | 90% | 90% | 89.493% |

The first two profiles have identical marginal tallies. The third
profile is unresolved at the required 90% lower power limit.
The test replay also keeps 9,999 draws and a missing cell as two
distinct deficiencies and withholds the numerical size. Duplicate
and out-of-range cells, a missing mask bin and a wrong design pin
all exit 2. [Summary](summary.json) ·
[Full public inputs and results](first.tar.gz)

![Equal marginal rates with different joint power](joint-power.png)

The calculator inverts the one-sided exact binomial tail. SciPy
1.17.0 independently computed the corresponding beta quantiles for
1,372 endpoints in the public grid. The maximum absolute difference
was about (3.3 	imes 10^{-14}). The clean archive passed 52 R2,
18 M2 rehearsal and 27 H3 intake and design tests, formatting and
strict locked offline Clippy. Both replays and plots matched their
retained bytes. [Red](red.log) · [Verification](verification.log)

The limits quantify Monte Carlo uncertainty for each specified
scenario and sample size. The design and simulator supply the
replicate generation, dependence structure and observed pilot inputs.
An independent analyst still needs to verify those inputs and the
complete coverage and power plan before selecting and freezing a
confirmatory method and enrollment floor. The synthetic grid
exercises the decision logic. The real H3 pilot and confirmation
remain open.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with SciPy 1.17.0. The chart
also uses Matplotlib 3.10.8. Run from an exact evidence archive.

```sh
study=docs/research/development/h3-joint-power
shasum -a 256 -c "$study/SHA256SUMS"
out=$(mktemp -d)
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
cargo build --offline --locked --manifest-path docs/research/h3-feasibility/Cargo.toml \
  --target-dir "$out/target"
python3 -B "$study/probe.py" "$out/target/debug/agentcottage-h3-feasibility" "$out/first"
diff -qr "$out/first" "$out/reference"
python3 -B "$study/render.py" "$out/first/summary.json" "$out/joint-power.png"
cmp "$out/joint-power.png" "$study/joint-power.png"
```

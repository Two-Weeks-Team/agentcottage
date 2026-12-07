# H3 selection-adjusted Monte Carlo screen

Prospective development plan · 2026-12-08

The current [joint power audit](../h3-joint-power/README.md) reports
pointwise simulation limits. A screen that selects the first adequate
size from 12 through 60 matched blocks needs to account for searching
49 sizes. Add a separately versioned design diagnostic. Retain the
existing audit, the live protocol and all earlier evidence.

For each size, require every assigned boundary-null component's upper
exact binomial limit to be at most 0.05 and every assigned alternative's
all-six lower limit to be at least 0.90. Invert each one-sided tail at
`0.05 / 49`. An inadequate size has at least one fixed inadequate
criterion. Passing the entire conjunction requires falsely certifying
that criterion, with probability at most `0.05 / 49`. Summing across the
49 sizes controls the probability of certifying any inadequate size at
0.05. The endpoint bounds do not have a simultaneous coverage claim.
The calculation assumes independent Bernoulli replicates for each
fixed criterion within a cell. It permits dependence between criteria
and across sizes. Fix all model scenarios and the simulation procedure
before opening runs. These limits address Monte Carlo uncertainty for
those scenarios. Nominal coverage, model adequacy, real observation
provenance and H3 confirmation require their own evidence.

## Public probes and acceptance

- Assign one boundary row and one joint alternative at each of the 49
  sizes. Use 10,000 draws per row. Set all six null components to 350
  successes. Set all-six alternative successes to 9,070 at size 12,
  9,100 at size 13 and 9,500 at the other sizes. The pointwise screen
  selects 12 and the adjusted screen selects 13. Compare the 98 worst
  bounds, two per size, to SciPy beta quantiles within `5e-10`.
- In a second complete grid, use 440 boundary successes at size 12 and
  9,500 joint successes there. The nominal screen accepts size 12 and
  the adjusted screen withholds that size on the null bound.
- Retain all 49 assigned sizes when the last size has 9,999 null draws
  and its alternative is missing. Record both trial counts and withhold
  both selected sizes. The CLI must also refuse a wrong input digest
  and a duplicate cell with exit 2 and empty stdout.
- Replay the historical pointwise probe and compare every result to its
  retained archive. Verify formatting, locked offline tests and strict
  Clippy. Preserve commands, exits, public inputs, scores, and digests.

Stop after one development round and its clean-archive replay, or on an
unresolved verification discrepancy. The synthetic counts are assigned
controls. No selected number from them sets a real enrollment floor.
An independent analyst and the real pilot remain required for the study.

# H3 fixed simulation horizon correction

Prospective review disposition · 2026-12-08

The review of private draft PR #24 at
`8404fbf32bed17c4d6047afe811e84ce9fd28fd8` confirmed the numerical
results and the multiple-size argument. It found one Important gap.
Valid binomial tails require a fixed horizon. Prespecifying a procedure
alone allows outcome-dependent stopping, extension or repeated runs.
The original 10,000-draw fixtures and first result remain archived at
the reviewed head. The historical pointwise audit retains its contract.

Give the adjusted command a new report version. Require the pinned
simulation design to declare one fixed replicate count for every grid
cell, with at least 10,000 draws. Compare observed counts to that exact
count. Retain missing, shorter and longer cells in the assigned grid,
and withhold both selections in the adjusted report if any count
differs. The independent analyst must anchor this horizon and a run
attempt policy before outcome access, or establish them independently
without access to simulated outcomes. The same fixed criterion must
have independent, identically distributed Bernoulli replicates within
each cell for the conditional exact-binomial guarantee.

Predesignate the scored attempt or designate a deterministic
outcome-independent selection rule before running. Preserve all run
attempts, their seeds, exits and bytes. A fixed horizon permits a
byte-identical replay for verification. Interim success, failure or a
numerical improvement cannot justify adding draws, dropping draws,
pooling attempts or choosing a later score. An externally justified
replacement under an anchored failure policy must document that policy
and all failed attempts before claiming the gate. The program verifies
declared exact counts and input pins. Run provenance and the absence of
outcome-dependent manipulation require independent review of the raw
execution record.

## Public controls

- Declare 10,000 draws and reproduce both complete original controls,
  all 49 block estimates and selections 12 nominally and 13 adjusted.
- Retain the original 9,999 and missing cells and withhold selection.
  A distinct grid with 10,001 draws in one cell must also withhold the
  result. A pinned horizon of 12,000 applied to the 10,000-draw grid
  must preserve all cells and withhold both selections.
- Require exit 2 and empty stdout for missing fixed-count declarations
  and a fixed count below 10,000. Reproduce the historical pointwise
  probe byte for byte using the same binary.
- Stop after one corrected development run and its clean-archive
  replay, or on an unresolved discrepancy. Neither the original
  results nor the correction determine a real H3 enrollment floor.

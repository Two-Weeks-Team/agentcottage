# H3 bounded-contrast sensitivity screen

Development analysis of the existing [H3
protocol](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work)
and its [calibration input and rare-cost witness](../h3-contrasts/README.md).
Keep the provisional paired-t procedure, protocol margins, independent
real pilot and confirmatory power gate at their current versions.

## Conditional calculation

For each analyzed matched triple, use the common assigned case count.
Keep unmet and stopped cases in that count. Take the maximum
prospectively declared episode cap within each block for time and
cost, and use that maximum for every arm in the block. This upper
support is an assumption about potential measurements across all
assignments, including follow-up. A current expenditure or time
ceiling can be a weaker statement. Missing cap certification or
independent blocks leaves the method ineligible for confirmation.

Orient the three numerator contrasts as in the existing preparation.
For time the support is `[-4T, 5T]`, for cost it is `[-C, C]`, and
for quality it is `[-21n, 19n]`. An upper bound at most zero is the
favorable direction. For independent blocks with widths (w_i)
in numerator units, add
`sqrt(log(1/0.05) * sum(w_i^2) / 2)` to the sum of observed upper
endpoints and subtract it from the sum of lower endpoints. Divide
by the margin scale and the sum of assigned cases per arm. This is
a sensitivity calculation over the total, without averaging per-block
case rates. A potentially zero comparator payment or time produces
an unresolved ratio, whatever a linear contrast reports.

## Locked development checks

- A two-block arithmetic control uses different block supports and
  adverse observed endpoints. Verify the squared-width and pooled
  denominator calculation directly. Reject an inverted interval or
  an observed endpoint outside its assumed support.
- Use the existing matched assignments and observation report
  builder to test unresolved missing records, zero-denominator
  cases and a bound discrepancy. A missing episode retains its
  entire case count and no credit without verification.
- At the zero-quality-loss design alternative, a constant synthetic
  profile with one assigned case per block gains zero. This
  particular Hoeffding screen still has a positive upper contrast
  at 12 and 60 triples. A lower bound on sample size for that
  hypothetical quality profile belongs to this method only.
- Run both synthetic endpoint sizes against hypothetical time and
  cost ratios 0.65 and 0.85 with a control consuming half of a
  common hard cap. Run the existing paired-t rare-cost witness
  unchanged. Report the precision cost of the bounded screen and
  preserve the prior false-positive witness separately.

Label the tool private and provisional and preserve the evidence
kind restrictions in the existing descriptive input path. The screen
never records a human outcome, selects a confirmatory estimator, or
substitutes for real feasibility intake, 10,000 prospective simulations
per scenario and the original lower joint-power bound.

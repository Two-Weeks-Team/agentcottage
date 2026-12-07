# H3 six-component Monte Carlo acceptance screen

Development intake for the [existing H3
protocol](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work).
This checks generated simulation records. Statistical model choice,
real pilot distributions and authorization remain separate.

Freeze the scenario grid before simulation. The design covers 12
through 60 blocks and retains all absent cells. Each declared
scenario records its purpose, reference to its simulation model, and
its boundary null components. The design contains at least one joint
power scenario and covers all six boundary null components. In a power
scenario the preregistered design alternatives are 0.65 for time,
0.85 for cost and zero quality loss against both controls.

Each completed cell supplies its histogram over the 64 possible
six-bit outcomes. A set bit denotes that the fitted method supports
the component in that replicate. Each row and arm dimension stays
paired. Use this bit order.

1. Time versus history-matched on-demand.
2. Cost versus history-matched on-demand.
3. Quality versus history-matched on-demand.
4. Time versus current-context on-demand.
5. Cost versus current-context on-demand.
6. Quality versus current-context on-demand.

An all-six pass contributes to joint power. In boundary null
conditions this same event is a false joint acceptance. Report
each declared true-null component's false-positive rate separately.
Use numerical inversion of the exact one-sided binomial tail to
provide a 95% Monte Carlo lower or upper confidence limit as
applicable. A boundary result supports the coverage screen when the
upper limit is at most 0.05. A lower limit above 0.05 detects excess
false positives. An overlapping limit remains inconclusive. A joint
power result supports the numerical gate when its lower limit is at
least 0.90. Retain low-replication and missing-cell dispositions.
This conservative coverage rule is a development proposal for
independent methods review. It supplies no final estimator selection.

Development controls lock three results. Identical 91% marginal
rates can arise from 91% or 46% all-six success. A 90% point estimate
is insufficient when its lower limit falls below 90%. A missing or
short cell cannot certify a sample-size floor. Reproduce the six
bitwise totals, confidence endpoints and refusal tests without
submitting any fixture as human observations.

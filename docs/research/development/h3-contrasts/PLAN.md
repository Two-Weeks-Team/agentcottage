# H3 paired contrast rehearsal

Preserve the frozen v2.0 and v2.1 methods and acceptance gates. This
development step prepares paired observations for prospective methods review.
It creates neither measured episodes nor a validated enrollment floor.

## Pre-run oracles

1. Use the intake's all-assigned denominator and retain every stopped or
   missing episode. Within a triple each arm has the same assigned case
   count by construction. If block sizes differ, a mean of their per-case
   point estimates can disagree with the preregistered pooled per-case
   comparison. Before inference, preserve the three arm totals and the
   common assigned count of each block. For a time ratio orient the exact
   block numerator as 5 × staffed minus 4 × control. For a cost ratio use
   staffed minus control. For quality use 20 × control acceptable minus
   20 × staffed acceptable minus assigned. A positive numerator exceeds
   the corresponding margin. Synthetic block sizes 1 and 9 with time
   totals (6, 10) and (81, 90) yield contrast numerators -10 and +45.
   The equally weighted per-case comparison has a negative contrast,
   while the pooled contrast is positive. Keep this witness.
2. For missing time or cost, the lower endpoint compares staffed low with
   control high and the upper endpoint compares staffed high with control
   low. Quality gives zero credit for missing verification under the
   existing intake rules. Report a comparator that can be exactly zero
   using its bounds. Such a ratio cannot establish acceptance.
3. A provisional paired-Student-t upper bound is not coordinatewise
   monotone in every block's contrast. At 12 blocks with each scaled
   contrast in [-25,-1], evaluating at the all-low and all-high vectors
   gives negative upper bounds, but taking -25 for one block and -1 for
   the other 11 gives a positive upper bound at t=1.7959. Test a finite
   enclosure that contains the provisional upper bound for every endpoint
   combination in this example. Input validation must reject an empty or
   singleton set, unordered or nonfinite limits, and invalid multipliers.

Restrict the new CLI to preparation. Use the same SHA-256 checks and
independently observed provenance requirements as existing descriptive
intake. Keep its detailed output private. An independently authorized steward
and later statistics reviewer still need to verify scope and choose the
estimator, simulation model and analysis method, validate coverage and joint
power from real feasibility distributions, and freeze before confirmation.
Use no new accounts, billed services, or external data.

## Rare-cost stress witness

Probe the provisional statistic at 12 and 60 blocks with 10,000 replicates
at each size. A paired cost contrast is -10 plus independent symmetric
one-unit jitter, with a 1/128 chance of adding 1,280 units. Its true mean is
zero. This models costly reconciliation that is rare but within the
declared hypothetical envelope. Any replicate without a spike wrongly
supports the cost margin. The analytical probability of no spike is
(127/128)^n, a lower bound on the false-positive probability. Require the
deterministic probe to retain a distinct false positive count and confirm
that increasing the number of blocks to 60 does not rescue this deliberately
adverse fixture. This is a model counterexample to assuming normal-theory
coverage. It does not characterize the real cohort or select a method.

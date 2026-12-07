# H3 fixed-horizon rare-cost identifiability check

Prospective public synthetic methods check · 2026-12-08

The [H3 preregistration](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work)
keeps the six one-sided targets, 12–60 confirmatory block sizes,
independent real pilot and 90% joint power. The [prior sensitivity
result](../h3-contrasts/README.md) exercised false-positive examples
for the provisional t bound at two block sizes. This check derives
an exact constraint on any test under a specified pair of distributions
and sends actual simulated six-component decision masks through the
existing fixed-count size auditor. It leaves the original methods and
historical results unchanged.

The experiment uses one case per independent matched triple. Both
controls have 100 minutes and 100 cost units per episode. The staffed
arm takes 65 minutes and all arms have one credited outcome. The
fixed design alternative has staffed cost 85. In the boundary null
the staffed cost is 85 with probability 127/128 and 2,005 with
probability 1/128. This gives expected cost 100 against both controls.
The minutes and quality targets stay favorable. The two cost nulls
share the same block shock. Cost trials have exact matched-block
contrasts of -15 without a shock and +1,905 with one.

For a fixed deployment sample size n, under the null the probability
of the exact alternative record is (127/128)^n. A test that supports
the joint claim on this record with probability q must contribute at
least q times that probability to the joint null error. Report the
resulting maximum q at alpha 0.05 and the first size at which this
necessary constraint alone permits q of 0.90. This is conditional on
the specified distributions and independent blocks.

Generate 10,000 fixed-horizon replicates for every one of the 49 sizes
and each scenario. Freeze the disclosed deterministic pseudorandom
seed and per-cell streams before any qualification result. Use no
outcome-dependent reruns. At these sizes, one or more spikes yields
a positive cost sample mean. For any positive one-sided t critical
value, the cost upper bound then fails. With no spike the cost
contrast is constant and favorable. The synthetic simulator therefore
computes the exact six provisional t decisions from the observed
spike count, with both minutes and quality favorable. Keep all masks
and trial counts. Compare the simulated null rates to the exact
probabilities and require no admissible adjusted enrollment floor
on this specified model pair. Archive the first and replay outputs
and request independent reproduction.

This evidence uses public synthetic distributions. The real pilot
and admissible field supports remain unknown. The witness motivates
measurement of rare recovery costs and defensible supports. It does
not estimate the live distribution or establish a required enrollment
of the computed necessary size.

Before running any draws, add a second boundary scenario to cover the
other four nulls required by the existing audit. A common 1/20 shock
raises staffed time from 65 to 365 and staffed cost from 85 to 385,
with both controls remaining at 100 for each measure. The same shock
changes one credited staffed outcome to zero while control outcomes
remain credited. The staffed mean time is 80, mean cost is 100 and
mean quality difference is -0.05. All six adverse contrasts are
positive multiples of the same two-point contrast. Compute their
paired t statistic from the sampled spike count, using the archived
SciPy 1.17.0 one-sided 95% critical values. Use the explicit
component ordering time, cost and quality against the history-matched
control, followed by the same three against current context.
The base pair retains its own 1/128 model and exact power constraint.

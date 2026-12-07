# H3 paired calibration-input preparation

Development evidence for the existing H3 feasibility protocol. The matched
block, all-assigned denominators, margins, minimum real pilot, 90% joint-power
requirement and confirmatory rules remain in the
[preregistration](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work).
The earlier local intake and real enrollment gate remain in the
[readiness record](../../H3-READINESS.md).

## Preparation

The candidate at `4bca61c1503f87e24d6cb08c22c6dc27e9d5f284` adds
`prepare-contrasts`. The command shares the assignment and observation
SHA-256 checks and the independently observed intake path. Detailed output
is private steward material. The steward retains responsibility for the
provenance behind an independently observed declaration.

For each matched block the output preserves its assigned case count,
all three arms, active time and cost ranges, credited quality, stop or
missing status, envelope flags, and both comparator contrasts. The exact
integer numerators are decimal strings. Divide time by 5 and quality by
20 to recover unscaled contrasts. Cost needs no scaling. A positive value
exceeds the corresponding H3 margin. For a ratio margin, a zero pooled
control lower total means the interval includes a zero denominator and
cannot establish that ratio. The output makes no acceptance decision.

The unequal-workload fixture demonstrates a change of estimand if each
block gets equal weight after dividing by its case count. In the two
synthetic blocks the equally weighted per-case time contrast is negative,
while the pooled per-case time contrast is positive. The new input retains
the raw totals and common block denominators so those calculations cannot
be conflated. The prospective analyst still needs to freeze the inference
method and its sampling assumptions before any confirmatory outcomes.

## Two missingness and coverage checks

1. With twelve bounded contrast records, setting all twelve to the low
   endpoint or all twelve to the high endpoint made the provisional upper
   bound negative. One mixed endpoint corner made it positive. The proposed
   enclosure starts from the highest possible mean and uses the triangle
   inequality on the centered midpoint vector and the radius vector. It
   contained the direct statistic at all 4,096 corners. By the same
   inequality it also covers interior values in exact arithmetic. The
   implementation uses floating point for this development check.
2. The rare recovery-cost fixture has exact mean zero, so a favorable
   decision is a false positive at the cost margin. Every sample without a
   cost spike appeared favorable. The analysis at the two endpoint sizes
   below used the one-sided Student-t critical values for 11 and 59 degrees
   of freedom. [NIST paired observations](https://www.itl.nist.gov/div898/handbook/prc/section3/prc311.htm)
   · [NIST Student-t critical values](https://www.itl.nist.gov/div898/handbook/eda/section3/eda3672.htm)

| Synthetic blocks | Replicates | False positives | Analytical false-positive lower bound |
| ---: | ---: | ---: | ---: |
| 12 | 10,000 | 9,062 (90.62%) | 91.02% |
| 60 | 10,000 | 6,144 (61.44%) | 62.46% |

The last column is a lower bound on the population false-positive probability,
derived from the probability of seeing no spike. The deterministic random
sample estimates fluctuate around that probability. This stress distribution
is specified in the [development protocol](PLAN.md). It demonstrates why a
nominal t threshold needs coverage validation against the pilot's real
distribution and plausible tails. It neither estimates the project's field
cost distribution nor validates a replacement method or sample size.

## Reproduce and operate

Use Rust and Cargo 1.95.0. Run from the repository root. The new command has
the same hash-pinned inputs as `describe`.

```sh
cargo test --locked --offline --manifest-path docs/research/h3-feasibility/Cargo.toml \
  calibration_inputs -- --nocapture --test-threads=1
cargo run --locked --offline --manifest-path docs/research/h3-feasibility/Cargo.toml -- \
  prepare-contrasts PLAN PLAN_SHA256 OBSERVATIONS OBSERVATIONS_SHA256
```

The first four test expectations were pinned at
`cf22eef`. The first red run had three expected failures. The clean candidate
archive passed 18 R2, 18 M2 rehearsal and 20 H3 tests. Format and locked
offline Clippy passed. Both stress rows replayed byte-for-byte. A separate
new command probe rejected a hash-mismatched assignment with exit 2 and
empty stdout. The synthesis tests use explicit development observations.
[Red log](red.log) · [Green log](green.log) ·
[Verification](verification.log) · [Stress rows](rare-cost-profile.tsv)

## Live access recheck

Read-only check at 12:52 UTC on 2026-12-07 under the resumed Goal. The
Mac mini pilot checkout is available at the kickoff head and has no attached
agent. The authenticated worktree and agent listings both complete without
truncation and show no project actor. The project issue listing remained empty.
The named evidence search in the research tree found no roster or consent
artifact. Existing private prerequisites continue to apply.
[Required inputs and approved scope](../../2026-12-07-LIVE-GATE-CHECKPOINT.md#inputs-that-allow-resumption)

| Command | Exit | Recorded evidence |
| --- | ---: | --- |
| `orca worktree ps --environment MacMiniHome --limit 100 --json` | 0 | Existing pilot, zero attached agents. |
| `orca agent list --environment MacMiniHome --json` | 0 | Zero entries matching AgentCottage or the pilot ID. |
| `orca worktree show --environment MacMiniHome --worktree identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0 --json` | 0 | Head `1460755873575c1ef73734065f27cad6402078ad`. |
| `gh issue list --repo Two-Weeks-Team/agentcottage --state all --limit 100 --json number,title,state,labels` | 0 | Empty list. |
| `git ls-files docs/research \| rg -i 'roster\|consent\|enrollment\|episode.*(csv\|json\|tsv)\|operator\|rates\|billing'` | 1 | No matching tracked research paths. |

The required independently authenticated start, effect and successor evidence
remains due for M2. The six-triple feasibility enrollment, independent time,
quality and billing records, and validated H3 coverage and joint-power study
remain due. No native effect, recruitment, spending or measurement occurred
during this development check.

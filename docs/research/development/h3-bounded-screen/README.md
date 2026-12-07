# Conditional H3 sensitivity under hard caps

Development evidence · 2026-12-07

The [screen plan](PLAN.md) was registered at `5ff0ed1`. The
tested implementation is `15efe58d860cf2e8165f452a804f43a1c5b7d504`.
The real H3 [acceptance protocol](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work)
retains its methods, endpoints and enrollment gates.

The screen combines each block's adverse observed contrast interval
with the one-sided Hoeffding radius for the sum of bounded independent
contrasts. Each contrast uses all assigned slots. The method uses the
maximum declared planning cap within each block for time or cost and
the assigned case count for quality. It divides the resulting sum by
the pooled assigned denominator and the contrast scale. A possible
zero denominator stays visible for ratio endpoints. The tool refuses
a report with an envelope discrepancy.

The output is conditional on independently randomized blocks and
on declared hard supports that contain the potential outcomes under
every allowed assignment, including follow-up. A spending ceiling or
recorded episode maximum alone cannot establish that support.
The two reported tails are separate one-sided 95% sensitivity bounds.
Real coverage and power still require pilot-calibrated evidence.

| Synthetic matched triples | Time upper margin, in units of its cap | Cost upper margin, in units of its cap | Quality upper adverse margin |
| ---: | ---: | ---: | ---: |
| 12 | +0.561 | +0.632 | +65.66 percentage points |
| 60 | +0.209 | +0.241 | +26.60 percentage points |

The deterministic profile used one assigned case per arm per block,
time ratio 0.65, cost ratio 0.85, each control at half of its cap,
and zero quality loss. Positive upper margins leave all three
components unresolved even in this favorable profile. The quality
screen needs 2,397 equally weighted blocks for this exact zero-loss
profile to reach a nonpositive upper margin. That number describes
only this method and synthetic profile.
[Six model rows](profile.tsv)

The screen retained all assigned slots with no observations and in
a separate stopped-episode control. Missing costs and active time
retained their full ranges and possible zero controls. The
unresolved authority incident remained visible. The original
[rare-cost witness](../h3-contrasts/README.md#two-missingness-and-coverage-checks)
also replayed at 9,062 and 6,144 false positives in the respective
10,000 synthetic paired-t replicates. These two exercises show
distinct calibration risks. The current cohort has no real enrolled
episodes or valid confirmatory method choice.

## Reproduce

Use Rust and Cargo 1.95.0 from an exact archive.

```sh
study=docs/research/development/h3-bounded-screen
shasum -a 256 -c "$study/SHA256SUMS"
raw=$(mktemp)
cargo test --offline --locked --manifest-path docs/research/h3-feasibility/Cargo.toml \
  bounded_screen -- --nocapture --test-threads=1 > "$raw"
rg -o 'H3_BOUNDED\t.*' "$raw" | cmp - "$study/profile.tsv"
```

The private steward CLI shares the existing independently observed
work and pinned-file checks. It returns a conditional screen only.

```sh
cargo run --offline --locked --manifest-path docs/research/h3-feasibility/Cargo.toml -- \
  screen-bounded-contrasts PLAN PLAN_SHA256 OBSERVATIONS OBSERVATIONS_SHA256
```

The real pilot still requires separate consent, matched operator
enrollment, history and authority, an independent evaluator and
independent measurement. The 10,000-replicate scenario calibration
and 90% joint-power gate remain pending actual pilot evidence.
[Development-input CLI refusal](refusal.json)
[Red tests](red.log) · [Verification transcript](verification.log)

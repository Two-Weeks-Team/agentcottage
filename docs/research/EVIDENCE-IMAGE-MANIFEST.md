# Claim-to-evidence image manifest

Draft 0.1 · Stage 1 design · [JSON Schema](evidence/independent/image-manifest.schema.json) · [Historical manifest records](evidence/independent/image-manifest.example.json)

Use one record per manuscript claim and figure or capture. A claim with several assets repeats the claim ID with distinct entry IDs. An empirical record links to the exact run, executable head, machine-readable data, first run and score artifacts, command log, run or seal manifest, digests, and independent checks. Published rows may link to approved sanitized extracts and opaque references for originals. A protected reference grants no access. The authorized custodian verifies its bytes and access logs and attests to the link. A digest verifies byte identity under that check, while private access controls govern confidentiality.

| Evidence scope | Figure rule |
| --- | --- |
| `sealed_fixture_observation` | Display actual sealed modeled observations with run and denominator. Include original run references and any permitted sanitized machine-readable extract. |
| `development_fixture_observation` | Identify the check, development fixture and command. |
| `conditional_arithmetic` | Record inputs, formula, denominator and derivation. Visibly label every unobserved case as conditional. |
| `design_diagram` | Cite the design head and relevant sections. Label it as proposed procedure. |
| `native_device_capture` | Bind authenticated device and actor role, capture time, operation or attempt receipt, and independent source record. For a state transition, retain separately authenticated before and after readings. |
| `observed_field_result` | Identify the actual work population, run and analysis, including assigned denominator, clustering or missingness limits and reporting scope. Entrust identity, consent and billing originals to the approved custodian. |

An image can carry more than one scope only when its entries distinguish panels or marks and the caption labels those scopes. Design diagrams do not count toward empirical coverage. A native screenshot is tied to the actual authenticated record and role whose observation it depicts. Scope a read-only pairing screenshot to pairing.

## Status and verification

`awaiting_asset` records a planned image while capture or rendering is pending. `asset_recorded` adds the image, command and timestamp while the independent visual check is pending. `verified` requires an independent, passed check with a date, role, scope and evidence reference. `failed_verification` keeps the asset and the independent finding. A new attempt receives a new entry ID. Historical commands reconstructed from approved records carry the `historical_record` status and preserve gaps such as unavailable exact working directories. Newly executed runs record exact arguments or shell text, working directory, environment references, times, exit and output references. An independently replayed command and captured first command are separate records. Planned commands have no execution fields.

Before accepting a manifest, validate it against the linked schema. Check unique source, entry and command IDs and resolve every reference. For a shareable file, verify repo-relative path, exact head and SHA-256. For a protected source obtain a custodian's check using the opaque reference and record that check. Inspect the image at its intended display size and reconcile values, timestamps, role and axis or unit labels with the cited source. Preserve separate digests for any original and sanitized derivative, document redaction and independently check the approved copy. Review an original native capture in custody before verifying its shared derivative. A rendering performed twice at the same pinned renderer and input should reproduce its bytes or record and explain a repeatable visual-equivalence check. Capture after the first outcome has been preserved when the capture could otherwise change operator behavior.

The historical records link the observed R2.1 budget (19/26), versioned source accuracy (28 versus 18 out of 32), and independent confirmation errors (zero versus four) to three panels of the existing baseline figure. The PNG, JSON and renderer remain referenced at local commit `b75a91b68c8042c5c69910cc80b7c8df71855513`. A fresh archive rerendered the PNG and JSON byte-for-byte and the independent-validation lane reconciled the figure to the frozen sanitized result. The review was project-internal and specific to those historical panels. [Figure reproduction and checksums](evidence/independent/R21-BASELINE-FIGURE-REVIEW.md)

The separate conditional calculation has its own reviewed figure. It labels the 16, 19 and 20 contact scenarios as arithmetic. The 18-unit reference line on the observed budget panel is a threshold, with the 19-unit observation labeled separately. Protected first-output pointers derive from the approved historical record. [Conditional figure and review](evidence/independent/R21-CONDITIONAL-BUDGET-FIGURE.md)

Two development-only figures have separate source-linked receipts. The H1 loss-tolerance figure uses the replayed mask TSV from candidate `3f5c190` and an evidence-only renderer revision. The H3 preparation figure distinguishes the replayed synthetic rare-cost counts and conditional missingness arithmetic. [H1 figure and review](evidence/independent/2026-12-07-H1-DIRECTION-AND-REVIEW.md) · [H3 figure and checkpoint](evidence/independent/2026-12-07-H3-CONTRAST-PREPARATION.md)

The independent audit's H3 workload and overhead figure at `5905295` was separately reproduced with its exact profile and original sidecar. The cross-check compares its machine-readable fixture outputs with the existing Python model and preserves the same synthetic scope. [Audit and cross-check evidence](development/synthetic-audit-crosscheck/README.md)

The single-relay Python availability cube figure separates 16 observed deterministic development patterns from the remaining integer contact headroom. Both the supplied snapshot and active Python model reproduce the same source and charge rows. The figure retains the fixed labels and assigns no pattern probabilities. [Availability cube and its replay evidence](development/synthetic-availability-cube/README.md)

The signed H2 development figure preserves the full 24-assignment denominator, shows the unresolved observation separately and distinguishes wrong-write attribution from withheld confirmation. Source reconciliation and rendering have been checked. The [figure manifest](evidence/independent/image-manifest.h2-signed-coverage.json) records the asset pending a separate visual reviewer. [Commands and figure scope](evidence/independent/signed-linked-capture/FIGURE.md)

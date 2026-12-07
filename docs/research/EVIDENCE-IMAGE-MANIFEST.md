# Claim-to-evidence image manifest

Draft 0.1 · Stage 1 design · [JSON Schema](evidence/independent/image-manifest.schema.json) · [Historical example](evidence/independent/image-manifest.example.json)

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

The example encodes the R2.1 19/26 budget outcome and its separate all-valid and one-missing conditional arithmetic. Row values are a typed transcription of the disclosed aggregate, which still requires independent verification before figure acceptance. Sealed input and output references and their digests come from the approved result record. The sample has neither captured images nor a new independent visual check.

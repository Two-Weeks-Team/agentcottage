# Blinded H3 evaluation exchange

Steward workflow · 2026-12-08 · Public synthetic qualification

The private [feasibility assignment](../../H3-FEASIBILITY-INPUT.md) pins
the cohort and all assigned slots. The steward supplies already redacted
plain-text artifacts for eligible submitted slots and separately commits
an independent 32-byte review seed. The seed stays with the steward. The
same seed as arm allocation is refused.

| Output | Contents and custody |
| --- | --- |
| Evaluator queue | A sorted list of opaque review IDs, exact redacted artifacts, artifact digests and the applicable expected disposition. The command omits the supplied assignment metadata. The steward checks the artifact contents and presentation for identifying information before using the approved evaluator route. The evaluator receives the applicable frozen rubric separately from the private plan. |
| Steward reconciliation | The returned assessment must pin the exact queue bytes, evaluated artifact and opaque review ID. The evaluator ID must differ from the assignment coordinator and every enrolled operator. The private response joins assessments to their original episode and slot. It retains total assigned cases, submitted artifacts and outstanding assessments. |

The steward verifies the actual evaluator's identity, the redaction and
the source evidence. The seed hides the deterministic assignment links
from the evaluator packet. It does not redact self-identifying content
from an artifact. A reconciled assessment supplies the evaluation linkage
for private intake. Scoring still requires independent completion time
and the other frozen feasibility rules. Missing or unreviewed assignments
stay in the denominator.

The steward's `pending_assessments` count covers submitted artifacts
awaiting evaluation. An unsubmitted slot has no entry in the evaluator
queue. Recover unsubmitted slots by enumerating each
`(episode_id, slot)` in the frozen plan and subtracting the matching keys
from the retained private export. In the fixture, the 36 assigned slots
comprise 34 unsubmitted slots, one submitted slot awaiting assessment
and one joined assessment. Apply this reconciliation in the steward's
private workspace.

## Private commands

The digest arguments pin the exact plan and redacted export files. The
review seed file contains 64 lowercase hexadecimal characters; its
pin hashes the 32 decoded bytes. The assessment batch pins the literal
evaluator queue file, including its final newline.

```sh
"$bin" prepare-blinded-evaluation PLAN PLAN_SHA EXPORT EXPORT_SHA SEED_FILE RAW_SEED_SHA > evaluator-queue.json
"$bin" reconcile-blinded-evaluation PLAN PLAN_SHA EXPORT EXPORT_SHA SEED_FILE RAW_SEED_SHA ASSESSMENTS ASSESSMENTS_SHA > steward-only.json
```

The export schema is `agentcottage.h3.review-export.v1`, with
`assignment_sha256` and `submissions`. Each submission has `episode_id`,
`slot`, `artifact` and `artifact_sha256`. The assessment schema is
`agentcottage.h3.blind-assessments.v1`, with `queue_sha256`,
`evaluator_id` and `assessments`. Each assessment has `review_id`,
`artifact_sha256`, `outcome` and `proof_ref`. Keep all matching
inputs and returned proof references under steward custody.

## Reproduce the public fixture

The synthetic CLI example retains 36 assignments, two redacted artifacts
and one returned assessment. It retains one unreturned assessment. A return
with the wrong exact queue digest exits 2 with empty stdout. The local
unit test also rejects a different artifact, a repeated assessment, the
assignment coordinator and an enrolled operator as evaluator. It confirms
that reordering submitted artifacts leaves the queue bytes unchanged.
No real participant record or study outcome was collected.

```sh
set -eu
stage=docs/research/development/h3-blinded-review
manifest=docs/research/h3-feasibility/Cargo.toml
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 55 cargo test --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
timeout 40 cargo fmt --check --manifest-path "$manifest"
timeout 55 cargo clippy --offline --locked --all-targets --manifest-path "$manifest" --target-dir "$out/target" -- -D warnings
timeout 45 cargo build --offline --locked --manifest-path "$manifest" --target-dir "$out/target"
timeout 40 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-h3-feasibility" "$out/replay"
mkdir "$out/first"
tar -xzf "$stage/first.tar.gz" -C "$out/first"
diff -qr "$out/first" "$out/replay"
```

[Original fixture inputs and outputs](first.tar.gz) · [Verification](verification.log)

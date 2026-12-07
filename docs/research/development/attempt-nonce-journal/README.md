# Cross-cohort nonce reservation development result

The [plan and literal fixtures](FREEZE-SHA256SUMS) were pinned at `7ee2bcead69cefccec14cde0f5e802b5c385b08c`. The red check found that a missing Python entry point also exited 2, which let the missing-journal test pass for the wrong reason. The tightened oracle at `311dd4479af69bb362872d7b9b6aabb2e71037ba` required the specific refusal and all eight tests failed before implementation. All eight now pass through the CLI. [First red run](red.log) · [Corrected red run](red-corrected.log) · [Green log](verification.log)

Two fresh databases produced identical results at SHA-256 `2e4b45139a136f31157f43108f25c593e3a1991aea618d9623ecda11e228d53f`. Read-only audit after process restart returned the original reservation bytes. Re-submitting the exact batch or reusing its nonce with changed request bytes in a different cohort both exited 2 with empty stdout. When a conflict occurred after the first row of a batch, the audit found no committed batch receipt and a later fresh batch could reserve that first row's nonce. Competing local clients submitted the same nonce and exactly one reserved it. Separate tests checked a wrong journal, a missing journal, a bad batch pin and attempted reinitialization. [Plan](PLAN.md) · [First machine-readable result](first.json)

The model enforces once-only reservation across cohorts that use the same persistent journal. Read-only recovery retrieves a receipt and confers no dispatch authority. Real operating scope, complete transport capture, actual nonce use on the wire and protection from state rollback or a forked journal still need their own evidence. These results qualify a local development control for the authenticated H1 cost method.

## Reproduce

Use Python 3.12.4 and SQLite 3.54.0. The original clean replays and local database files are under `/private/tmp/agentcottage-attempt-nonce-journal.IjHMro`.

```sh
set -eu
cd docs/research/development/attempt-nonce-journal
shasum -a 256 -c FREEZE-SHA256SUMS
timeout 60 python3 -B -m unittest -v test_journal
scratch=$(mktemp -d)
for sample in first second; do
  mkdir -p "$scratch/$sample/study"
  cp -R fixture "$scratch/$sample/study/"
  cp journal.py replay.sh "$scratch/$sample/study/"
  bash "$scratch/$sample/study/replay.sh" "$scratch/$sample/output"
  cmp first.json "$scratch/$sample/output/summary.json"
done
shasum -a 256 -c SHA256SUMS
```

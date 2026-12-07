# Historical research anchor recheck

The independent [scope and expected pins](PLAN.md) were committed at `354c100130de10fbf65ee62cdd6b0537b6ec0c0c`. A current read of the private project's six requested references returned the expected kickoff `main`, methods-only branch and the four R2 and R2.1 protocol and candidate tags. All four local annotated tags resolved to their original commits, their study-key signature checks exited 0, and their tagged protocol or candidate manifest digests matched. [Server reference snapshot](refs.tsv) · [Read timing and exits](recheck.json) · [First signature log](first.log)

The published sanitized R2 and R2.1 first-result summaries still match the exact cited Git objects in both reviewed research heads. The v1.0 Markdown and PDF in the author head match their original published bytes. The check sampled preservation of the current references and those approved artifacts. Prior server receipts retain the historical commitment timing. The historical custody packets and holdout labels were never opened during this check. The study-key signatures and matching references carry their recorded historical scopes. They supply no scope for any new execution. [Structured verification](first.json)

The existing project coordinator completed a separate read-only recheck through `2026-12-07T23:35:56Z`. It compared the previous reply, subsequent readiness and comparator handoff records, and four local workspaces' registration metadata. All 37 direct registered URLs were project PRs. The consulted records supplied zero newly verified operating references. Stage 1 still lacks the distinct authorized comparator operator, launcher observation, separate custodian and external review. M2 still needs the four scoped roles, signed journals and active window. H3 still needs the qualified consenting cohort, evaluator and independent clock, cost and resource scope. [Exact coordinator response](COORDINATOR-RESPONSE.json)

## Reproduce

Use Python 3.12.4 and Git with SSH signature support. The read bracket in `recheck.json` is the local observation time, recorded separately from the original GitHub registration receipts. `git ls-remote` had exit 0. The two local audit wrappers exited 0 and their JSON matched byte for byte. The raw signature logs contain the original arguments and per-tag exits. [Second signature log](repeat.log)

```sh
set -eu
review=docs/research/evidence/independent/historical-preservation-recheck
scratch=$(mktemp -d)
git ls-remote --refs --exit-code origin refs/heads/main \
  refs/heads/ComBba/agentcottage-stage1-methods-v0.11 \
  refs/tags/research/prereg-v2.0 refs/tags/research/prereg-v2.1 \
  refs/tags/research/r2-candidate-v0.2.0 refs/tags/research/r21-candidate-v0.2.1 > "$scratch/refs.tsv"
for run in first repeat; do
  timeout 35 python3 -B "$review/verify.py" "$scratch/refs.tsv" > "$scratch/$run.json" 2> "$scratch/$run.log"
  cmp "$scratch/$run.json" "$review/first.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

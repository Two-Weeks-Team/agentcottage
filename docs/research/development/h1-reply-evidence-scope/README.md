# H1 source judgment with fixed transport observations

The [plan and literal expectations](contract.json) were pinned before comparison at `e5e0e152f3a690c343fe1b76de6a17f3e52a15e8`. The original issued data is the public complete fixture in evidence head `dd5f82e028a369d8374ffcb0aab15e492ba923f5`, using implementation `137fe8700295c20bf3e1a634105e3d772423725d`. The control reproduced the archived score bytes. The two direct replays matched at SHA-256 `44f73d5de7ddb43662257e0c9d715aa6acc17c2699637ffd80a94db8fb9cd6b1`. [Plan](PLAN.md) · [Measured result and input pins](first.json)

The single changed input field is the declared candidate day for `public-ordinary-0`. Three public fixture signatures are regenerated to bind the new run bundle. Their role payloads, plan, oracle, roster, transport scope and signed observer bytes stay identical. Both variants retain 96 matched transport attempts, one pre-send cancellation and 18 candidate charges against 26. There are no transport coverage issues in either variant. The source comparison changes from 12/12 and a passing supplied cell to 11/12 and a failing supplied cell. Both command invocations exit 1 with the same 144-profile assignment and absent profiles still represented.

This demonstrates which claim the existing observer evidence supports. It reconciles the physical attempts and their declared dispositions. A later source judgment also requires an independently bound consumed response and terminal record. The proposed next boundary links the same run and request nonce to authenticated reply bytes, the observed policy input, and its terminal output. It does not replace the separate execution-grant and effect read-back evidence.

## Reproduce

Use Python 3.12.4, cryptography 48.0.0 and the exact archived binary from the [transport coverage review](../../evidence/independent/h1-transport-coverage/README.md). The original private temporary fixture outputs are under `/private/tmp/agentcottage-h1-reply-evidence-scope.oxI9K5`. They were generated from public development records.

```sh
set -eu
study=docs/research/development/h1-reply-evidence-scope
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
head=dd5f82e028a369d8374ffcb0aab15e492ba923f5
bin=/private/tmp/agentcottage-h1-transport-coverage-review.TYCqbQ/clean/docs/research/r2/target/debug/agentcottage-research
scratch=$(mktemp -d)
git -C "$co" show "$head:docs/research/development/h1-transport-coverage/first.tar.gz" > "$scratch/reference.tar.gz"
for run in first replay; do
  timeout 45 python3 -B "$study/replay.py" "$bin" "$scratch/reference.tar.gz" "$scratch/$run"
  cmp "$study/first.json" "$scratch/$run/summary.json"
done
shasum -a 256 -c "$study/SHA256SUMS"
```

# Independent H1 transport coverage review

Evidence head `dd5f82e028a369d8374ffcb0aab15e492ba923f5` matches implementation `137fe8700295c20bf3e1a634105e3d772423725d`; the prospective plan is `ada8afc16fc4edb8d858c51375d9fc1bd5163438`. All 16 manifest entries matched. Clean R2, M2 rehearsal and H3 feasibility archives passed 69, 19 and 28 locked offline tests, formatting and strict Clippy. Both current replays matched the published archive byte for byte. The prior v2 cost intake also reproduced its archived output. [Review plan](REVIEW-PLAN.md) · [Commands, exits and digests](receipt.json)

The independent public-key check verified both closed streams. They contained 94 route attempts, two registry preparation attempts, and one pre-send cancellation with no charge. Removing the acquisition timeout and its retry from the submitting ledger left the signed observer bytes identical. The coverage command found both omitted attempts, retained 96 confirmed charges and emitted no comparative report. Eight invalid cryptographic or stream controls exited 2 before any report. [Independent byte and charge reconciliation](first.json)

A separate valid fixture supplied a different signed observation with an empty registry stream. The 94 remaining entries matched the shortened ledger and the coverage command emitted the partial comparison report. This is the observed limitation of the capture boundary. Actual route exclusivity, complete independently administered observation, an authenticated current nonce checkpoint and operator enrollment remain prerequisites. The synthetic fixture labels and role keys cannot establish field source or cost outcomes. The independent comparator, fresh sealed cases, native M2 and real H3 remain open.

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. The original scratch path is `/private/tmp/agentcottage-h1-transport-coverage-review.TYCqbQ`. The source manifest SHA-256 is `8490ebcc77726ac548d3fd443d8ce1c5031be368f24ecdca4ea56cf13dbcde36`, and the evidence archive SHA-256 is `ae74e7b453438fd6d1dbfefc54d90e2a9ebb109c3f9fcf4d13526794c7995297`.

```sh
set -eu
set -o pipefail
review=docs/research/evidence/independent/h1-transport-coverage
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
study=docs/research/development/h1-transport-coverage
head=dd5f82e028a369d8374ffcb0aab15e492ba923f5
scratch=$(mktemp -d)
cp "$review/replay.sh" "$scratch/replay.sh"
bash "$scratch/replay.sh"
mkdir "$scratch/evidence" "$scratch/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study" \
  docs/research/development/h1-authenticated-costs/probe.py \
  docs/research/development/h1-cost-run-binding/STOP-SHA256SUMS | tar -xf - -C "$scratch/evidence"
(cd "$scratch/evidence" && shasum -a 256 -c "$study/SHA256SUMS")
tar -xzf "$scratch/evidence/$study/first.tar.gz" -C "$scratch/reference"
for pass in first replay; do
  diff -qr "$scratch/reference" "$scratch/$pass"
  timeout 10 python3 -B "$review/check_coverage.py" "$scratch/$pass" > "$scratch/$pass-public-check.json"
  cmp "$review/first.json" "$scratch/$pass-public-check.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

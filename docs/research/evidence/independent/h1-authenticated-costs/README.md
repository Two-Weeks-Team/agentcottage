# Independent authenticated H1 cost review

Evidence head `c958bf3a64e6be1fd8b705a604877a634d52ead2`, implementation `c060e9b0cf856030d76e999e2a44f443dcb98859`, prospective plan `d2c599cf86f25ece1c91a7b004704c5fff2201ff`, and base `eaa7202f89d381ca0f2e414d16bfeb9585927939`. The evidence and implementation heads use identical Rust and replay sources. All 20 manifest entries matched. The R2, M2 rehearsal and H3 feasibility crates passed 67, 19 and 28 locked offline tests, formatting and strict Clippy. Two current replays and the archived legacy H1 and H2 replays matched byte for byte. [Exact commands, exits and digests](receipt.json)

The full synthetic grid reconciled 13,824 fixture attempts across 144 profiles and reported passing results in all 99 primary cells. The outcome rows are generated from the fixture labels, and the fourth arm is an interface test double. The partial grid retained all 144 assignments, including 98 inconclusive primary cells, a failed preparation request and its charged retry, and the charged unrecorded reply. Eleven evidence controls exited 2 with empty score stdout. The ledger binds source roles and charged requests as declared by the fixture. A jointly omitted request still needs an independent completeness boundary to be detected.

## Known budget failure under a missing reply

The independently constructed pair retained the exact fixed 26-contact broadcast denominator and charged 19 candidate contacts in both cases, including three preparation attempts. The 30% threshold allows at most 18 charged contacts. The ordinary replies were recorded in the first case and the scorer marked that cell failed. Changing only a recorded candidate reply into an unrecorded response kept all 19 charges. The program then marked the combined comparison inconclusive and recorded the missing reply reason. The 19-contact lower bound already exceeds the cap in both cases. Preserve the known budget failure alongside the inconclusive comparison when using this report for the prospective study. [Frozen review design](REVIEW-PLAN.md) · [Paired input pins and results](bound-first.json)

No new field source or safety outcome follows from this fixture. Real actor enrollment, reply authentication, complete independent capture, trial-wide nonce custody, an independently operated comparator and untouched holdout remain open. Paired M2 and real H3 retain their operating prerequisites.

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. Logs and disposable outputs are under `/private/tmp/agentcottage-h1-auth-cost-review.GbrHOG`. The exact evidence manifest SHA-256 is `ab08d1fb8b2904e8f687e991c5bedf5fec14ee5d3b778b1bdaa046d897d6b10a`. The evidence archive SHA-256 is `b05171dc75672bfe5670c5b5579efe70a68d30619c3fff49cc8b991097498548`.

```sh
set -eu
review=docs/research/evidence/independent/h1-authenticated-costs
scratch=$(mktemp -d)
cp "$review/replay.sh" "$scratch/replay.sh"
bash "$scratch/replay.sh"
bin="$scratch/clean/docs/research/r2/target/debug/agentcottage-research"
probe="$scratch/clean/docs/research/development/h1-authenticated-costs/probe.py"
for run in first replay; do
  timeout 40 python3 -B "$review/check_bound.py" "$bin" "$scratch/$run-bound" "$probe" > "$scratch/$run-bound.json"
  cmp "$review/bound-first.json" "$scratch/$run-bound.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

# Independent H1 interrupted-inquiry correction review

Evidence head `1f70bdf387e8cecd0b3d52c191750a3c7ad69ff2` matches implementation `42e328158549e9c6ecc995ee4121c2c027111122`. The prospective red tests were pinned at `9e2ceea491e54185e84fd7178259f3c03a0410d1` against `f0b3981fc6753c507908f989d2ffe8e8f5935226`. All 14 stop manifest entries matched. Clean archived R2, M2 rehearsal and H3 feasibility crates passed 69, 19 and 28 locked offline tests. Formatting and strict Clippy passed. [Commands, exits and digests](receipt.json)

The unchanged independent fixture from `4a557205d52cce1da2382a3bfe81f3bf98a4ad42` reproduced the published corrected output twice. A broadcast that ended at its first unrecorded inquiry retained 24 charges, its unresolved source and exit 1. The synthetic continuation retained 25 physical records in the signed input but exited 2 with empty score stdout because the missing terminal was unsupported after a later delivered inquiry. The preregistered unit cases also reject using a pre-episode preparation gap to justify an absent terminal. [Independent fixture result](first.json) · [Prior fixture and pre-correction finding](../h1-semantic-admission/README.md)

The original 144-profile control and all 15 refusal records retained their archived bytes. The earlier three-arm H1 score and prior H2 isolation replay also matched. The fixed-denominator bound of 19 charges against 26 still reproduces, preserving the budget failure alongside a withheld comparison when a reply is unrecorded. [Budget bound evidence](../h1-semantic-admission/budget-bound.json)

This qualifies the signed development scorer's interrupted-run rule. Actual stop and pending-dispatch receipts, source authenticity, independent complete metering, comparator operation and sealed study custody remain due.

## Reproduce

Use Rust and Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. Original local logs are under `/private/tmp/agentcottage-h1-stop-validation-review.bwDyhU`. The current stop manifest SHA-256 is `8d9c3d75f26176305f82d3b32abc98539e7edf1b15453915441c8a8cd341523b`.

```sh
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review=docs/research/evidence/independent/h1-stop-validation
study=docs/research/development/h1-cost-run-binding
head=1f70bdf387e8cecd0b3d52c191750a3c7ad69ff2
out=$(mktemp -d)
cp "$review/replay.sh" "$out/replay.sh"
bash "$out/replay.sh"
mkdir "$out/evidence" "$out/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study" | tar -xf - -C "$out/evidence"
(cd "$out/evidence" && shasum -a 256 -c "$study/STOP-SHA256SUMS")
tar -xzf "$out/evidence/$study/first.tar.gz" -C "$out/reference"
check=docs/research/evidence/independent/h1-semantic-admission/check_stop.py
git show "4a557205d52cce1da2382a3bfe81f3bf98a4ad42:$check" > "$out/check_stop.py"
bin="$out/clean/docs/research/r2/target/debug/agentcottage-research"
probe="$out/clean/docs/research/development/h1-authenticated-costs/probe.py"
for run in first replay; do
  diff -qr "$out/reference" "$out/$run"
  timeout 25 python3 -B "$out/check_stop.py" "$bin" "$out/$run-stop" "$probe" > "$out/$run-stop.json"
  cmp "$review/first.json" "$out/$run-stop.json"
  cmp "$out/evidence/$study/stop-peer-replay.json" "$out/$run-stop.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

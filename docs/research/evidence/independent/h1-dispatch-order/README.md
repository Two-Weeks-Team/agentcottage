# Independent H1 dispatch-order review

The evidence head `243eefdf685aa60286eedc59ba8f45d40f1b287b` matches implementation `bed94e2088b5730acd093f1caa6a8fae71ed94be`. The prospective plan and red controls are pinned at `457afc16816db5619b35e49db7c0d92b1a3fc38f` and `f446832e267420d8fe1e1ec1d8b67f95fb3bbcf4`. All 18 evidence entries matched. Clean archived R2, M2 rehearsal and H3 feasibility crates passed 71, 19 and 28 locked offline tests, formatting and strict Clippy. Both v2 replays matched the evidence archive byte for byte; the older authenticated cost fixture also reproduced. [Exact heads, commands, exits and hashes](receipt.json)

The initial v1 scorer at `dd5f82e028a369d8374ffcb0aab15e492ba923f5` emitted a partial comparison when the observer reversed the preparation request and its retry. The new v2 replay records the independently stated order as 2 then 1, keeps the 96 confirmed attempts and withholds comparison. A conflicting ordinal and a conflicting phase separately produce the same order-mismatch disposition. The signed window and within-run, within-phase observed sequence constrain admission in the development fixture. [Prior red result](baseline-red.log) · [Independent outcome check](first.json)

In the jointly omitted-charge and invalid-allocation control, the report retained 96 observed attempts, two transport-only attempts and the separate invalid allocation that omitted the payer. The comparison remained withheld. This qualifies the ability to preserve both integrity findings in one report.

Actual observer clocks, coverage, response payload provenance, valid current journal state and authority to run any of the field experiments remain open. The generated dispatches and fixture roles neither certify the independent comparator nor supply fresh sealed observations.

## Reproduce

Use macOS, Rust/Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0. Logs and temporary archives are under `/private/tmp/agentcottage-h1-dispatch-order-review.CFgeHt`. Manifest SHA-256 is `ba3ca10668722d588897099d66d74139713b3be5043e09a8377b32b3e1cecb08`. The published dispatch replay archive SHA-256 is `908acf92addb8c497042824984844eba93a3c4d72abb07cd2c7e7da232acd110`.

```sh
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review=docs/research/evidence/independent/h1-dispatch-order
study=docs/research/development/h1-transport-coverage
head=243eefdf685aa60286eedc59ba8f45d40f1b287b
scratch=$(mktemp -d)
cp "$review/replay.sh" "$scratch/replay.sh"
bash "$scratch/replay.sh"
mkdir "$scratch/evidence" "$scratch/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study" \
  docs/research/development/h1-authenticated-costs/probe.py | tar -xf - -C "$scratch/evidence"
(cd "$scratch/evidence" && shasum -a 256 -c "$study/DISPATCH-SHA256SUMS")
tar -xzf "$scratch/evidence/$study/dispatch-first.tar.gz" -C "$scratch/reference"
diff -qr "$scratch/reference" "$scratch/first"
diff -qr "$scratch/reference" "$scratch/replay"
shasum -a 256 -c "$review/SHA256SUMS"
```

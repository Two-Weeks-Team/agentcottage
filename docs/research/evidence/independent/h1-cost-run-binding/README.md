# Independent H1 meter run-binding implementation review

Reviewed implementation `20bc1cdfe26808b81f928d5a14d1fca5d267464c` against evidence head `c958bf3a64e6be1fd8b705a604877a634d52ead2`. The prospective run-binding correction is `1aaaaa47a2510d973ac9a7b5680b0d8f91c589d4`. Two exact implementation-archive runs matched byte for byte. The R2, M2 rehearsal and H3 feasibility crates passed 67, 19 and 28 locked offline tests. Formatting and strict Clippy passed. This verifies the implementation archive at the stated head. The follow-up semantic-admission plan at `09040c0538d9c73b46869ca41605e1fefa8bea54` is a separate revision. [Exact commands, heads and exits](receipt.json)

The v1 scorer admitted a re-signed relocation of a failed preparation attempt and its charged retry to another profile of the same arm and root. The two candidate totals changed from 18 and 17 to 16 and 19. The old command exited 1 and emitted a score because its partial grid already had inconclusive cells. In the v2 input the independent meter retains its original run. The matching preparation relocation and a separate meter-only run substitution each exit 2 with empty score stdout. The original meter observations, request bytes, nonces and retry reference are retained in the relocation. [Baseline red transcript](baseline-red.log)

The full 144-profile control and partial report agree with their v1 reports after separating the versioned wrapper. The partial report retains 98 inconclusive primary profiles. The 11 existing refusal controls and both new run-binding refusals reproduce. The retained cost lower-bound probe also works with the v2 request format. It charges 19 against a fixed broadcast denominator of 26 whether the selected candidate reply was recorded or unrecorded. The cost exceeds the 18-contact cap in both cases. The unrecorded reply still withholds the combined comparison. [v2 bound result](budget-bound.json)

The meter's run attribution matters only if the separate observer acquires that value at the actual boundary. These development roles use public keys. Actual coverage, independently observed assignment and run provenance, global nonce custody and the separately operated comparator remain prerequisites. [Proposed capture coverage checks](../../../TRANSPORT-COVERAGE-DESIGN.md)

## Reproduce

Use macOS, Rust/Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0. Original logs and clean archives are under `/private/tmp/agentcottage-h1-run-binding-review.0gWHUI`. The baseline command uses the exact binary rebuilt by the [previous H1 cost review](../h1-authenticated-costs/README.md).

```sh
set -eu
review=docs/research/evidence/independent/h1-cost-run-binding
scratch=$(mktemp -d)
cp "$review/replay.sh" "$scratch/replay.sh"
bash "$scratch/replay.sh"
base=/private/tmp/agentcottage-h1-auth-cost-review.GbrHOG/clean/docs/research/r2/target/debug/agentcottage-research
study=docs/research/development/h1-cost-run-binding
rc=0
(cd "$scratch/clean" && timeout 60 python3 -B "$study/replay.py" "$base" "$scratch/base-red" --old-format) \
  > "$scratch/base-red.log" 2>&1 || rc=$?
test "$rc" -eq 1
test "$(cat "$scratch/base-red/relocated-preparation/exit.txt")" -eq 1
git show e3b7d1e00232d79db7ec5b7232bb4e3ecffd2d31:docs/research/evidence/independent/h1-authenticated-costs/check_bound.py \
  | sed -e 's/gaps=True)/gaps=True, meter_version=2)/' \
        -e 's/physical-cost-signature\.v1/physical-cost-signature.v2/' > "$scratch/v2-bound-check.py"
bin="$scratch/clean/docs/research/r2/target/debug/agentcottage-research"
probe="$scratch/clean/docs/research/development/h1-authenticated-costs/probe.py"
timeout 40 python3 -B "$scratch/v2-bound-check.py" "$bin" "$scratch/v2-bound" "$probe" > "$scratch/v2-bound.json"
cmp "$review/budget-bound.json" "$scratch/v2-bound.json"
shasum -a 256 -c "$review/SHA256SUMS"
```

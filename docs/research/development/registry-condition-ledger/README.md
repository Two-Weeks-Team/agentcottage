# Development registry condition ledger

The literal [fixture contract](contract.json), test suite and red result were frozen at `d28814db02f8edc2ef2bbbf36b3ccb8dbdade84d`. The new Python verifier lives only in this development path. It uses generated Ed25519 custody, meter and observer keys with distinct trusted public-key slots. It binds signed attempts and reply observations to the same pinned inventory and checks the balanced intermittent roots against the frozen choice. No actual endpoint, actor, cost, holdout or work episode was used.

## Fixture results

| Category | Controls | Result |
| --- | --- | --- |
| Consistent | Complete with one or four reached roots, balanced intermittent and unavailable with the scheduled timeout | Reached replies agree with the pinned inventory. Metered attempts and roots without an observation remain separate. |
| Assignment only | Complete inventory with every root skipped | The assignment is recorded with zero attempts. No reached delivery is available to check. |
| Missing evidence | Unrecorded reply or missing observer receipt | Each retains its one signed contact and withholds condition qualification. |
| Adverse | Different proof snapshot, response bound to another run, changed preassigned balanced pair, duplicate receipt, or changed inventory pin | Each retains its one signed contact and withholds condition qualification with a typed issue. |
| Role integrity | Bad observer signature or meter and observer share a key | A bad observer signature retains the valid meter's one contact. A shared key withholds attribution to independent roles. |

The 14 deterministic tests all failed on the red scaffold with exit 1, all passed after the implementation with exit 0, and all passed again after refactoring with exit 0. Both report replays exited 0 and matched byte for byte at SHA-256 `210f2eb9c2b40dc744c8ced1a518529baa3d1f536c9a906b32599f6bb75d4f51`. The report retains distinct hashes for the signed custody, meter and observer fixtures. [First report](first.json) · [Red log](red.log) · [Green log](green.log) · [Refactor log](refactor.log)

`condition_consistent` qualifies agreement with the generated assignment for the observed requests. It supplies no actual operational availability finding for skipped roots. The test-only timeout rule for the unavailable state, proof snapshot placeholders, fixed intermittent group and distinct fixture keys must be instantiated with independently verified commitments and observation in an actual run. Complete coverage of the actual dispatch universe, attributable issuance and refresh charges, real role enrollment, comparator independence and sealed confirmation remain separate prerequisites. The original cost threshold and no-proof counterexample remain part of H1.

## Exact commands

Use Python 3.12.4 and cryptography 48.0.0. Run from the worktree root. The initial test scaffold and the literal oracle are held in the frozen Git head above. Raw scratch outputs are under `/private/tmp/agentcottage-registry-condition-ledger.oyAS8a`.

```sh
set -eu
set -o pipefail
root=$PWD
study=docs/research/development/registry-condition-ledger
scratch=$(mktemp -d)
mkdir "$scratch/red"
git archive d28814db02f8edc2ef2bbbf36b3ccb8dbdade84d -- "$study" | tar -xf - -C "$scratch/red"
rc=0
(cd "$scratch/red/$study" && timeout 15 python3 -B -m unittest -v test_registry_condition) \
  > "$scratch/red.log" 2>&1 || rc=$?
test "$rc" -eq 1
rg '^Ran 14 tests|^FAILED \(failures=14\)' "$scratch/red.log"
cd "$root/$study"
timeout 15 python3 -B -m unittest -v test_registry_condition
for run in first replay; do
  timeout 15 python3 -B replay.py > "$scratch/$run.json"
  cmp first.json "$scratch/$run.json"
done
cd "$root"
shasum -a 256 -c "$study/SHA256SUMS"
```

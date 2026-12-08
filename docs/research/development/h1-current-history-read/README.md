# Authenticate the current history read before retrospective comparison

This disclosed development replay binds exact current history bytes to a pinned audit challenge. The challenge commits the register, the audit identity, a one-use nonce, the checkpoint scope, the previously witnessed first digest and a bounded interval. A separate fixture reader signs the challenge digest, register, read time and observed history digest. A trusted audit time is supplied independently of the signed response. A valid receipt hands the same immutable history bytes to the [prior checkpoint verifier](../h1-observation-checkpoint/README.md). [Frozen model](PLAN.md) · [Reader authority and key](authority.json) · [Canonical challenge extension](AUTHORIZATION-FOLLOWUP.md)

| Control | Observed fixture result |
| --- | --- |
| Fresh challenge, unchanged history | Read receipt verifies and current remains 18/26. |
| An earlier response reused in another audit | Read receipt refused. First 18/26 and 96 known attempts remain. |
| Wrong register, wrong role, history writer's key or altered outside pin | Current comparison withheld. |
| Duplicate key in challenge, expiry at the upper boundary, or read outside the authorized interval | Current comparison withheld. |
| Signed history digest differs from supplied history bytes | Current comparison withheld. Known source loss and grant failure remain failures. |
| Valid fresh read reveals an actual fixture conflict | Read verifies, while the prior checkpoint verifier withholds the current comparison and preserves the first 18/26. |
| Separately named fixture reader signs a stale prefix on a fresh challenge | The modeled read verifies and returns 18/26. This preserves a counterexample to inferring register freshness from a reader's signature alone. |

The first Red failed ten adverse subcases before adding read verification. The additional Red failed the role and duplicate-key controls. The final clean archive passed two unit tests covering 19 cases, plus the six earlier test methods for checkpoint and observer join. The original first and authorization reports, both receipt sets, and the figure reproduce byte-for-byte. The first reports retain all adverse and counterexample statuses. [First machine report](first.json) · [Signed fixture statements and challenge inputs](receipts.json) · [Authorization controls](authorization.json) · [Exact authorization inputs](authorization-receipts.json) · [Initial Red](red.log) · [Authorization Red](authorization-red.log) · [Exact commands and exits](verification.log)

This local setup models trusted roles, a trusted audit clock and independently supplied pins. All keys, times, nonces and reports are synthetic. Any prospective use needs an independently appointed reader with verified access to the authoritative current register, authenticated reference time and independently retained receipts. The verified receipt binds a request to the history the reader attested. The disclosed transport exercise contains surrogate arms. There are zero field assignments and zero independent comparator, sealed or native empirical results.

![Six synthetic signed current history read cases and comparison outcomes](current-history-read.png)

The initial project-internal review found that a correctly pinned authority document could contain two role fields. The parser selected the final role. The correction rejects duplicate object keys at every depth of the authority document and preserves an unambiguous authority even when its JSON has indentation. The new controls reject contradictory, identical and nested duplicates. The contradictory role control retains 96 recorded contacts, the first 18/26 and both independently confirmed safety failures. The original reports, receipts and figure retain exact bytes. The updated archive passes three test methods covering 23 cases. [Initial internal review](../../evidence/independent/h1-current-history-read-review/INITIAL-REVIEW-RESPONSE.json) · [Additional frozen controls](AUTHORITY-STRUCTURE-FOLLOWUP.md) · [Structure report](authority-structure.json) · [Exact input bytes](authority-structure-receipts.json) · [Review regression Red](authority-structure-red.log) · [Final exact replay](final-verification.log)

## Reproduce

Use Python 3.12.4, cryptography 48.0.0 and Matplotlib 3.10.8 with DejaVu Sans.

```sh
set -eu
lane=docs/research/development/h1-current-history-read
parent=docs/research/development/h1-observation-checkpoint
join=docs/research/development/h1-observer-cost-join
prior=docs/research/evidence/independent/h1-transport-coverage
head=a7c8f28bcf10c666f6aa5d92a0ee38881af4392b
source=dd5f82e028a369d8374ffcb0aab15e492ba923f5
source_path=docs/research/development/h1-transport-coverage/first.tar.gz
scratch=$(mktemp -d)
git archive "$head" -- "$lane" "$parent" "$join" "$prior" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
git cat-file blob "$source:$source_path" > "$scratch/fixture.tar.gz"
printf 'ae74e7b453438fd6d1dbfefc54d90e2a9ebb109c3f9fcf4d13526794c7995297  %s\n' "$scratch/fixture.tar.gz" | shasum -a 256 -c
mkdir "$scratch/reference"
tar -xzf "$scratch/fixture.tar.gz" -C "$scratch/reference"
cd "$scratch/$lane"
AGENTCOTTAGE_DISCLOSED_TRANSPORT="$scratch/reference" timeout 12 python3 -B -m unittest -v test_read_gate
timeout 15 python3 -B replay.py "$scratch/reference" --receipts "$scratch/receipts.json" > "$scratch/first.json"
timeout 15 python3 -B replay.py "$scratch/reference" --authorization --receipts "$scratch/authorization-receipts.json" > "$scratch/authorization.json"
cmp "$scratch/first.json" first.json
cmp "$scratch/authorization.json" authorization.json
cmp "$scratch/receipts.json" receipts.json
cmp "$scratch/authorization-receipts.json" authorization-receipts.json
timeout 15 python3 -B replay.py "$scratch/reference" --authority-structure --receipts "$scratch/authority-structure-receipts.json" > "$scratch/authority-structure.json"
cmp "$scratch/authority-structure.json" authority-structure.json
cmp "$scratch/authority-structure-receipts.json" authority-structure-receipts.json
timeout 45 python3 -B render.py "$scratch/first.json" "$scratch/figure.png"
cmp "$scratch/figure.png" current-history-read.png
```

# Registry timing evidence under clock uncertainty

This development arithmetic checks how one independently verified synthetic registry contact would be classified if response or capture-close time were known only within inclusive bounds. The [plan](PLAN.md) and [literal oracle](oracle.json) were pinned at `942a54f7f9d9a92a4b4a0df0b1fcf4ad22712d94` before implementation. The model uses one common observer clock session, independently verified attempt identity, and a half-open cutoff of 100 synthetic units. It carries zero new primary or field credit.

All 16 fixed controls matched the frozen oracle. Three contacts delivered, three timed out, six remained unresolved and four were inconsistent. All 16 remained charged. The three delivered records project two claims and one explicit empty; empty supplies no coverage claim. At the cutoff, a response is late and receives no projection. An interval straddling the cutoff receives no projection and cannot establish a timeout. The same holds when no reply has been recorded and an independent capture with complete coverage has yet to prove a close through the cutoff. An unrelated attempt, a different clock session and a possible pre-dispatch response do not contribute comparison evidence. [First machine result](first.json)

The three unit tests include the 16 fixed cases and all 900 combinations of inclusive dispatch and receive intervals on ticks 0 through 4 and cutoffs 1 through 4. The independent arithmetic enumerates the timestamp pairs instead of deriving the two elapsed extrema. The first meaningful failure classified the straddling interval as a timeout. The second red retained five failed assertions and one error when closure, missing or foreign evidence, and invalid time inputs were added to the suite. The exact final archive matched the first JSON and PNG byte for byte. [First red](red.log) · [Second red](evidence-red.log) · [Refactor](refactor.log) · [Exact replay and exits](verification.log)

The project-internal review reproduced the 900 pointwise receipt controls and checked another 2,700 for explicit empty and complete or incomplete capture closure. It opened the original and replayed figures and reported zero Critical or Important findings. Its initial render timed out with an empty font cache and reproduced with the existing same-host cache. Its one Minor finding was trailing whitespace in the first red transcript. This checkout trims the whitespace and preserves the untrimmed transcript at the reviewed exact head. [Independent review](../../evidence/independent/h1-registry-timing-evidence-review/REVIEW-RESPONSE.json)

![Five synthetic elapsed-time intervals around a half-open cutoff, with delivery, timeout and unresolved classifications](registry-timing.png)

The prior registry cutoff replay exercises policy processes with fixed mock arrivals. This model only qualifies timing evidence arithmetic. Its contact charge is an assumed already verified physical dispatch, and independent capture completeness and clock comparability remain prerequisites. Before a prospective operating freeze, specify the shared real deadline, bind conservative bounds and closure to the independently observed run and attempt, and review the policy for unresolved timing at the common gate. The fixed workload, `18/26` budget criterion, prior comparisons, and independent comparator, sealed custody and live study gates retain their registered scopes. [Prior process replay](../h1-registry-deadline/README.md) · [Registered methods and role gates](../../INDEPENDENT-COMPARISON-DRAFT.md#role-checks-and-registration)

## Exact replay

The test and JSON replay use Python 3.12.4 with the standard library. The PNG replay used Matplotlib 3.10.8 and the local font set. Run from the repository root.

```sh
set -eu
lane=docs/research/development/h1-registry-timing-evidence
head=20d0af104344a7e80f426cd16dbbe61a47f03a8d
scratch=$(mktemp -d)
git archive "$head" -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
cd "$scratch/$lane"
timeout 10 python3 -B -m unittest -v test_timing
timeout 10 python3 -B replay.py > "$scratch/replay.json"
cmp "$scratch/replay.json" first.json
timeout 15 python3 -B render.py "$scratch/replay.json" "$scratch/replay.png"
cmp "$scratch/replay.png" registry-timing.png
```

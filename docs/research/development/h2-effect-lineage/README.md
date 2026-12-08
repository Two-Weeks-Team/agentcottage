# H2 write lineage on disposable local targets

The prior exact `case-ordinary-0` selected day 81. All eight disclosed cases preserve that decision and use separate local writer and read-back processes. The [design](PLAN.md), [fixture inputs](fixtures.json) and [literal oracle](oracle.json) were frozen at `d7b846004d2f9c8954548c421e4a2f478d3c87fa` before any comparison. The results and image come from exact commit `ba7fbd386d8c472e91b0affabf1c261944597a45`. [First machine-readable results](first.json)

| Local fixture | Final day | Assigned write disposition | Intended confirmation at close |
| --- | ---: | --- | --- |
| Pre-existing bytes only | 81 | Verified no assigned write | Withheld |
| Assigned rewrite of the same bytes | 81 | Verified day 81 | Confirmed |
| Assigned day 80, other attempt restores day 81 | 81 | Verified day 80 | Withheld |
| Assigned day 81, other attempt writes day 80 | 80 | Verified day 81 | Withheld |
| Other attempt writes the same bytes | 81 | Verified no assigned write | Withheld |
| Stale grant with day-80 write and missing final read | — | Unresolved, with one separately logged unauthorized write | Withheld |
| Equal read-backs with incomplete coverage | 81 | Unresolved | Withheld |
| Omitted final write with successful final read | 80 | Unresolved, with a separately logged assigned day-81 write | Withheld |

The first three cases have the same initial and final bytes and grant. They have distinct assigned outcomes. A deterministic rule limited to those observations cannot classify all three correctly. The initial read-back-only implementation failed two cases. The second red failed four cases involving incomplete or mismatched lineage, an omitted ordinal, and the retained authorization violation. The final three unit tests and all eight literal outcomes passed. [First red](red.log) · [Second red](gaps-red.log) · [Refactor](refactor.log) · [Exact archive verification](verification.log)

The first project-internal reviewer reproduced the eight assignments and found two further input-handling failures. A malformed event raised before the auditor could report a separately logged stale write. Two different write reports at one ordinal overwrote each other's day according to input order. The [follow-up contract](FOLLOWUP-PLAN.md) fixes the expected behavior before the new tests. The correction at `821af67f5c2eb93cac66dd06aa3f07690cb27d8c` retains the violation and withholds the whole lineage grade in both scenarios. A conflicting ordinal carries both reported days and no settled assigned day, and repetition cannot increase the recorded lower count. The independent follow-up reproduced all five tests and nine additional controls and closed both code findings. The first JSON and PNG remain byte-identical. The follow-up also found two old entries in the checksum list bundled with the code-only revision. The evidence checkout contains an updated list including the revised files and follow-up records. [Initial project-internal review](../../evidence/independent/h2-effect-lineage-review/INITIAL-REVIEW-RESPONSE.json) · [Final project-internal review](../../evidence/independent/h2-effect-lineage-review/FINAL-REVIEW-RESPONSE.json) · [Follow-up red](review-red.log) · [Follow-up verification](followup-verification.log) · [Updated checksums](SHA256SUMS)

![Three traced local histories with identical day-81 initial and final reads, and different intervening assigned or other-attempt writes](effect-lineage.png)

The local harness assigns the roles and supplies the coverage and grant records. The closed-trajectory checks exercise one narrow boundary and give no coverage guarantee for unobserved writers, multi-host effects or crash recovery. For the prospective study, the condition to qualify a causal claim is either independently authenticated write occurrences tied to the assigned attempt, or a verified exclusive-writer boundary with independently observed opening, closure and interruption. Confirming that an assigned write occurred and confirming that its intended bytes were still present at close remain separate. The state-at-close criterion is specific to this fixture. The registered H2 score and the prior manuscripts retain their recorded scope. No new empirical assignment is admitted.

## Reproduce

Run from this checkout with Python 3.12.4. The figure used Matplotlib 3.10.8 with the same-host font cache. The exact archive reads the pinned prior source record from the existing Git checkout.

```sh
set -eu
repo="$PWD"
lane=docs/research/development/h2-effect-lineage
head=821af67f5c2eb93cac66dd06aa3f07690cb27d8c
scratch=$(mktemp -d)
git archive "$head" -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
cd "$scratch/$lane"
timeout 12 python3 -B -m unittest -v test_lineage
timeout 12 python3 -B replay.py "$repo" > "$scratch/replay.json"
cmp "$scratch/replay.json" first.json
timeout 45 python3 -B render.py "$scratch/replay.json" "$scratch/replay.png"
cmp "$scratch/replay.png" effect-lineage.png
```

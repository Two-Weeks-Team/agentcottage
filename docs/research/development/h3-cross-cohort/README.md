# H3 feasibility and confirmation cohort separation

The registered H3 design excludes feasibility participants from confirmation. The existing `verify-plan` command accepted both exact disclosed structures independently. It reported `feasibility_assignment_structure` for six pilot triples and twelve confirmation stand-in triples, with 18 and 36 assigned episodes and case slots. The latter is a synthetic structure set at the lower search boundary. The earlier ordered simulation fixture's numerical choice of 13 remains separate development arithmetic. Neither number establishes a confirmatory enrollment floor. [Protocol](../../PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work) · [Earlier numerical screen](../h3-draw-provenance/README.md)

The synthetic subject mapping separately binds an opaque token to the plan digest, cohort, episode and operator alias in one comparison namespace. The reviewer-facing machine report retains aggregate counts and diagnosis codes. This fixture demonstrates a structural preflight. It supplies no real-person, consent or identity authentication. In an authorized study, the existing custodian would independently resolve aliases to stable subject tokens under protected access, retain the approvals, and verify both assignments using their separate exact bindings.

| Disclosed case | Confirmation linked out of 36 | Result |
| --- | ---: | --- |
| Distinct subjects | 36 | Disjoint fixture |
| Same subject under different aliases | 36 | Known cross-cohort repeat |
| Repeat inside confirmation | 36 | Known within-cohort repeat |
| Overlap and a missing row | 35 | Known repeat and missing binding |
| Overlap and a conflicting row | 35 | Known repeat and unresolved binding |
| Extra unassigned row | 36 | Unresolved scope |
| Wrong plan digest | 0 | Unresolved plan binding |
| Wrong namespace | 0 | Unresolved comparability |

All eight cases retain the two original assigned denominators. The alias-only red reported a disjoint result in seven cases that required withholding. The corrected unit suite passed both test methods, and the exact replay reproduced the JSON, figure and original plan and linkage files byte for byte. A preliminary attempt to import the earlier replay driver exited 1 because that driver has its own CLI entry. A manually transcribed seed pin was separately refused with exit 2. The retained generator derives the seed digest and calls the exact locked allocation executable. [Frozen design](PLAN.md) · [Literal oracle](oracle.json) · [Red](red.log) · [Green](green.log) · [Exact replay](verification.log)

The first independent reviewer found a separate duplicate-ID defect in the standalone linking function. A modified plan with a repeated episode and re-pinned linkage could lose an assigned row before the comparison. The correction retains the declared 36 assignments, withholds comparison for the invalid plan and binds the normal replay command to the locked structure validator on the same input bytes. The independent follow-up at `2026-12-08T05:12:05Z` reproduced the four-test suite and closed the structure finding. The normal command exits 2 with empty stdout on the duplicate plan. The first eight result rows and PNG remain byte-identical. The follow-up also identified four stale checksum entries in the interim code-only archive. The evidence checkout regenerates and verifies the complete digest list. [Initial project-internal review](../../evidence/independent/h3-cross-cohort-review/INITIAL-REVIEW-RESPONSE.json) · [Follow-up review](../../evidence/independent/h3-cross-cohort-review/FINAL-REVIEW-RESPONSE.json) · [Follow-up Red](followup-red.log) · [Exact follow-up replay](followup-verification.log) · [Updated checksums](SHA256SUMS)

![Eight synthetic cohort linkage controls preserving all assignments, with known repeats and unresolved evidence shown separately](cross-cohort.png)

## Reproduce

Run from this worktree with Python 3.12.4 and the existing locked H3 release at SHA-256 `c438bb831d89e9554c568cd6062006c186504084e881088d3fd90717182b28d9`. The figure uses Matplotlib 3.10.8 and the existing local fonts. [Locked release provenance](../../evidence/independent/h3-allocation-freeze/README.md) · [Aggregate result](first.json)

```sh
set -eu
lane=docs/research/development/h3-cross-cohort
head=f3d4d19d10b43295cc57d0f8933b1afada5459c5
prior="$PWD/docs/research/evidence/independent/h3-allocation-freeze/first.tar.gz"
binary=/path/to/locked-agentcottage-h3-feasibility
scratch=$(mktemp -d)
git archive "$head" -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
cd "$scratch/$lane"
timeout 15 python3 -B prepare.py "$prior" "$binary" "$scratch/prepared"
for file in pilot.json confirm.json bindings.json; do cmp "$file" "$scratch/prepared/$file"; done
for plan in pilot confirm; do
  pin=$(shasum -a 256 "$plan.json" | cut -d' ' -f1)
  timeout 10 "$binary" verify-plan "$plan.json" "$pin"
done
timeout 12 python3 -B -m unittest -v test_audit
timeout 12 python3 -B replay.py "$binary" > "$scratch/replay.json"
cmp "$scratch/replay.json" first.json
timeout 45 python3 -B render.py "$scratch/replay.json" "$scratch/replay.png"
cmp "$scratch/replay.png" cross-cohort.png
```

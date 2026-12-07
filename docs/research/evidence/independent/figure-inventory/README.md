# Claim-to-evidence figure inventory

Package preparation at exact evidence cutoff `d2f07100e93802f9e98a1fece7937b743dd6e1bf`. The [audit scope and shareable paths](PLAN.md) were frozen at `fd8f877d3771befb27c8a37a26edb9f324cf1ea5`. The checker was pinned at `6059b6b096c67714bc8a374e20e57954dff06284`. Both runs verified the same 14 schema-based manifests without issues, including all 123 repository reference occurrences and 121 distinct exact Git sources. Five custody references were counted from metadata and left unopened. [Per-manifest inventory and checks](first.json)

| Scope | Records with existing verification attestations | Earlier draft records awaiting an asset |
| --- | ---: | ---: |
| Historical sealed fixture observations | 6 | 0 |
| Development fixture observations | 16 | 0 |
| Conditional arithmetic | 4 | 1 |

The 26 verified entries point to 14 distinct image digests. The historical example's one `awaiting_asset` record is `R21-H1-CONDITIONAL-BUDGET`. Its separately [verified successor record](../image-manifest.r21-conditional.json) has the same claim ID and its own evidence and figure. Preserve the planned record as history and use the verified record for the conditional figure. This audit checks metadata and Git bytes. Visual and numeric review dispositions come from the referenced attestations. Native device captures and observed field results have zero entries in this schema-based inventory. Figures described through other sidecars retain their own scopes and reviews.

The additional scratch control removed the authorized shareable path for `AgentCottage-H2-Shared-Assignment.png` from a copy of the audit list. The checker withheld that one source and exited 1 while keeping the other entries and leaving all protected references unopened. The original list and manifest retained their exact bytes. [Recorded control output](excluded-path-control.json)

## Reproduce

Use Python 3.12.4 and `jsonschema` 4.26.0 from the independent worktree with the exact Git objects present. The two inventory runs exited 0 with empty stderr and identical output. The `first.json` SHA-256 is `f1c833f83a77a436cc94fe89a305fdff425f7320916a0d196dafd6ed2f8f7738`.

```sh
set -eu
review=docs/research/evidence/independent/figure-inventory
scratch=$(mktemp -d)
for run in first repeat; do
  timeout 40 python3 -B "$review/verify.py" > "$scratch/$run.json" 2> "$scratch/$run.stderr"
  test ! -s "$scratch/$run.stderr"
  cmp "$scratch/$run.json" "$review/first.json"
done
mkdir "$scratch/excluded-path-control"
cp "$review/verify.py" "$scratch/excluded-path-control/verify.py"
awk '$0 != "output/figures/AgentCottage-H2-Shared-Assignment.png"' "$review/shareable-locators.txt" \
  > "$scratch/excluded-path-control/shareable-locators.txt"
code=0
timeout 40 python3 -B "$scratch/excluded-path-control/verify.py" > "$scratch/excluded-path-control.json" || code=$?
test "$code" -eq 1
cmp "$scratch/excluded-path-control.json" "$review/excluded-path-control.json"
shasum -a 256 -c "$review/SHA256SUMS"
```

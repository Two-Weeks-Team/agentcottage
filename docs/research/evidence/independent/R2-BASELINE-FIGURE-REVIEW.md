# R2 historical baseline figure

This illustration uses the published sanitized R2 first result at `628699fcf3caf4bf8dc06aea52ec981fb0c5f207`, candidate `73481db4a349425e095f1e1e8ff09e83b06e21ee`. It reports the observed historical deterministic fixture. The R2.1 figure and both original first scores remain separate.

| Record | SHA-256 |
| --- | --- |
| Sanitized `R2-FIRST-RESULT.md` | `a50c0c84fdd56304bec3d403d4bfac6388696151e09f0842e4a41c6098be821f` |
| `render_r2_evidence.py` | `d76b906c63463acb1e7e597bc6a5f5ef994f2dabcac3d1e86b3d5ab19fe0c3a5` |
| R2 baseline sidecar | `9ad4c8657f344c9cd25252f0c0c7c480231f39257d5f293c810652272301ceb0` |
| R2 baseline PNG | `7197019281962ba067baca99e462d875974aa8cfae2b0023c90fa437224d7410` |

Two clean copies using Python 3.12.12 and Matplotlib 3.10.8 with `Agg` rendered byte-identical images and sidecars. The original source file matched the exact Git object. Appending one newline to a disposable source file made the renderer exit 1 with a digest error and no image or sidecar. No original study file was changed. [Image](../../../../output/figures/AgentCottage-R2-Baseline.png) · [Machine-readable source projections](../../../../output/figures/AgentCottage-R2-Baseline.json)

Visual and numerical review checked 29 versus 36 contacts on 24 granted pairs, the derived 25-contact cap at the 30% threshold, and 20/24 selective source decisions with four paired losses. On identical schedule contact sets the source counts were 28/32 and 20/32. The right panel shows the descriptive sum of unsupported and missed confirmations, zero versus four. The frozen first gate used unsupported confirmations, zero versus three. No real workload, repeat holdout or native capture enters the figure. [Frozen result record](../../R2-FIRST-RESULT.md)

Run from a checkout containing the renderer and exact historical object. `MPLCONFIGDIR` may point to an existing cache with the recorded toolchain. The exact copies were under `/private/tmp/agentcottage-r2-figure-review.ihOLs6`. Both rendering and byte comparisons exited 0.

```sh
set -eu
scratch=$(mktemp -d)
render=docs/research/manuscript/render_r2_evidence.py
source=docs/research/R2-FIRST-RESULT.md
out=output/figures/AgentCottage-R2-Baseline.png
renderer=${AGENTCOTTAGE_R2_RENDERER:-python3}
mkdir "$scratch/config"
git show "628699fcf3caf4bf8dc06aea52ec981fb0c5f207:$source" > "$scratch/pinned.md"
cmp "$scratch/pinned.md" "$source"
for run in first replay; do
  mkdir -p "$scratch/$run/docs/research/manuscript"
  cp "$scratch/pinned.md" "$scratch/$run/$source"
  cp "$render" "$scratch/$run/$render"
  (cd "$scratch/$run" && MPLCONFIGDIR="$scratch/config" timeout 60 "$renderer" -B "$render" "$out")
  cmp "$scratch/$run/$out" "$out"
  cmp "${scratch}/${run}/${out%.png}.json" "${out%.png}.json"
done
cp "$scratch/pinned.md" "$scratch/altered.md"
printf '\n' >> "$scratch/altered.md"
status=0
MPLCONFIGDIR="$scratch/config" timeout 60 "$renderer" -B "$render" "$scratch/refused.png" --source "$scratch/altered.md" || status=$?
test "$status" -eq 1
test ! -e "$scratch/refused.png"
test ! -e "$scratch/refused.json"
```

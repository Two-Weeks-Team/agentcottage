# R2.1 conditional registry-cost figure

The figure derives three conditional contact totals from the frozen sanitized first-result record at `911707590b25d3ef649c68aa3000960bfccb7cdc`, SHA-256 `b96eb49a63f3bc3fcb56e680cede0689d67563b75d79d1b8eea43f448cf2090c`. The fixed 12-case workload uses 26 schedule-broadcast contacts. Four valid replies give 16 candidate contacts. One missing reply adds either three or four schedule contacts, giving 19 or 20. The resulting reductions are 38.5%, 26.9% and 23.1%. The 30% threshold allows at most 18 integer contacts.

The figure labels the bars as conditional arithmetic. The caption gives the separate historical observation of 19 contacts in the actual first run. No probability is assigned to a scenario, and the chart leaves the historical outcome and the prospective 30% test unchanged. [Conditional image](../../../../output/figures/AgentCottage-R21-Conditional-Budget.png) · [Machine-readable sidecar](../../../../output/figures/AgentCottage-R21-Conditional-Budget.json) · [Observed historical image review](R21-BASELINE-FIGURE-REVIEW.md)

| Artifact | SHA-256 |
| --- | --- |
| Renderer | `abdde4cd01c46b0a1755e550bec547e7d8b4974a95d1273a696656017d06b380` |
| PNG | `33eebcd308a8c813edd91d39b21d8ae1fbc3433ee0daed5d804c734b1d2f98fb` |
| Sidecar | `03cddb26a3a741815a42fd5cecdae27688b5c1d27f4527ae115b437169f1191d` |

Two clean copies rendered with Python 3.12.12, Matplotlib 3.10.8 and `Agg`; both runs exited 0 and matched PNG and sidecar bytes. The final first PNG's write time was `2026-12-07T16:17:10Z`. Appending a newline to a disposable source copy produced exit 1 with the expected digest error and no artifact. The clean checks used `/private/tmp/agentcottage-r21-conditional-review.QErbYZ`. The visual check confirmed the unit labels, conditional scope, threshold line, and the separation of the observed result from the bars.

```sh
set -eu
scratch=$(mktemp -d)
renderer=docs/research/manuscript/render_r21_conditional_budget.py
source=docs/research/2026-12-07-R21-FIRST-RESULT.md
image=output/figures/AgentCottage-R21-Conditional-Budget.png
interpreter=${AGENTCOTTAGE_R21_RENDERER:-python3}
mkdir "$scratch/config"
git show "911707590b25d3ef649c68aa3000960bfccb7cdc:$source" > "$scratch/pinned.md"
cmp "$scratch/pinned.md" "$source"
for run in first replay; do
  mkdir -p "$scratch/$run/docs/research/manuscript"
  cp "$scratch/pinned.md" "$scratch/$run/$source"
  cp "$renderer" "$scratch/$run/$renderer"
  (cd "$scratch/$run" && MPLCONFIGDIR="$scratch/config" timeout 60 "$interpreter" -B "$renderer" "$image")
  cmp "$scratch/$run/$image" "$image"
  cmp "$scratch/$run/${image%.png}.json" "${image%.png}.json"
done
cp "$scratch/pinned.md" "$scratch/altered.md"
printf '\n' >> "$scratch/altered.md"
render_exit=0
MPLCONFIGDIR="$scratch/config" timeout 60 "$interpreter" -B "$renderer" "$scratch/refused.png" --source "$scratch/altered.md" || render_exit=$?
test "$render_exit" -eq 1
test ! -e "$scratch/refused.png"
test ! -e "$scratch/refused.json"
```

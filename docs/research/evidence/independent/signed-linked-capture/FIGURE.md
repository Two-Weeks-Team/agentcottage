# Signed H2 fixture coverage figure

The image uses the [independent replay rows](first.json) at `e5e559ad2bda5e5843ab0081656be096f38455fc`. All 24 assignments contribute source and grant decisions. The effect bar preserves 23 judgments and the one unresolved read-back. The wrong-write control shows the attributed day-80 write, unsupported day-81 executor claim and withheld independent confirmation. The two-arm development fixture and all counts appear directly on the image. [Figure](../../../../../output/figures/AgentCottage-H2-Signed-Coverage.png) · [Machine-readable values](../../../../../output/figures/AgentCottage-H2-Signed-Coverage.json)

The first final run started and finished at `2026-12-07T17:03:36Z` from `/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`. Python 3.12.4 and Matplotlib 3.10.8 used the Agg backend and the existing project paper environment. The renderer SHA-256 is `f89f40da4f7eaf64281fcb3016ac1c598f37d98df95ffeb1da717a53bed2495d`. Two separately staged input copies reproduced the PNG and JSON byte for byte. The altered-input control exited 1 before emitting either artifact. The renderer author inspected the image and checked the bars, unresolved label and distinction between attribution and confirmation. Independent visual review remains pending.

```sh
set -eu
scratch=$(mktemp -d)
interpreter=${AGENTCOTTAGE_H2_RENDERER:-python3}
renderer=docs/research/manuscript/render_signed_h2_coverage.py
source=docs/research/evidence/independent/signed-linked-capture/first.json
asset=output/figures/AgentCottage-H2-Signed-Coverage.png
mkdir "$scratch/config"
git show "e5e559ad2bda5e5843ab0081656be096f38455fc:$source" > "$scratch/pinned.json"
cmp "$scratch/pinned.json" "$source"
for pass in first second; do
  mkdir -p "$scratch/$pass/$(dirname "$renderer")" "$scratch/$pass/$(dirname "$source")"
  cp "$renderer" "$scratch/$pass/$renderer"
  cp "$scratch/pinned.json" "$scratch/$pass/$source"
  (cd "$scratch/$pass" && MPLCONFIGDIR="$scratch/config" timeout 60 "$interpreter" -B "$renderer" "$asset")
  cmp "$asset" "$scratch/$pass/$asset"
  cmp "${asset%.png}.json" "$scratch/$pass/${asset%.png}.json"
done
cp "$scratch/pinned.json" "$scratch/altered.json"
printf '\n' >> "$scratch/altered.json"
run_rc=0
MPLCONFIGDIR="$scratch/config" timeout 60 "$interpreter" -B "$renderer" "$scratch/refused.png" \
  --source "$scratch/altered.json" || run_rc=$?
test "$run_rc" -eq 1
test ! -e "$scratch/refused.png"
test ! -e "$scratch/refused.json"
```

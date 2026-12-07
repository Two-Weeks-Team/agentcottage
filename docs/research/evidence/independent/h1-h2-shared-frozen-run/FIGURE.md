# Shared inquiry and effect assignment figure

The two panels use the independent replay data in [first.json](first.json), pinned at `ad44f67f8dd4e3f36030e14e06b4bc91d8b417d4`. Panel A gives the first-audit dispositions of all 48 disposable assignments. Panel B shows the day-80 policy selection, the actual independently attributed day-79 write and withheld confirmation of the intended effect. The synthetic counterfactual start record stays in the [separate delta](delta.json). The author checked the two panels against the archived records and the declared development scope.

Both renders ran between `2026-12-07T19:11:33Z` and `2026-12-07T19:11:51Z` on arm64 macOS with Python 3.12.4 and Matplotlib 3.10.8. Outputs exited 0 and matched in both formats. Appending a newline to the pinned input caused exit 1 with no figure or sidecar. The raw render directory is `/private/tmp/agentcottage-joint-figure.iMJxHN`. The PNG SHA-256 is `0da68a6e20231e03255947cdbae152ec7c6efb128aa807a18d48209ff56e5943`. The sidecar SHA-256 is `5483d8a33bd082a20d77c93ae592fff7ea31aafff49b7bd100ebd589f553e123`. The renderer SHA-256 is `e41e71f60aec4cbe4f4498522b8a264196452102527d48e8b3c91ce9b5764c5c`.

```sh
set -eu
scratch=$(mktemp -d)
python=${AGENTCOTTAGE_FIGURE_PYTHON:-python3}
render=docs/research/manuscript/render_h2_shared_assignment.py
input=docs/research/evidence/independent/h1-h2-shared-frozen-run/first.json
asset=output/figures/AgentCottage-H2-Shared-Assignment
for run in first replay; do
  MPLCONFIGDIR="$scratch/config" timeout 45 "$python" -B "$render" "$scratch/$run.png"
  cmp "$asset.png" "$scratch/$run.png"
  cmp "$asset.json" "$scratch/$run.json"
done
cp "$input" "$scratch/altered.json"
printf '\n' >> "$scratch/altered.json"
rc=0
MPLCONFIGDIR="$scratch/config" timeout 30 "$python" -B "$render" --source "$scratch/altered.json" \
  "$scratch/refused.png" > "$scratch/refused.stdout" 2> "$scratch/refused.stderr" || rc=$?
test "$rc" -eq 1
test ! -s "$scratch/refused.stdout"
test ! -e "$scratch/refused.png"
test ! -e "$scratch/refused.json"
rg -F 'differs from its pinned bytes' "$scratch/refused.stderr"
```

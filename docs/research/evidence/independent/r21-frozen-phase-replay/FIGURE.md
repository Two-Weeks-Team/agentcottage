# Frozen R2.1 phase replay figure

The two panels use the [independent phase replay](first.json) pinned at `427a2ffb5b02b9a9a71b48bf1573e531f4a6c10a`. They show the addressed callbacks and observed child phases for the one three-route root shared by the two frozen arms. The unrecorded registry condition retains the selective arm's charged inquiry and single directory phase, with unresolved source. The separate full-fixture confirmed-attempt counts of 94 or 97 are outside the plotted root. The author checked the six paired bars, legend, footer and fixture labels against the data.

Both renders ran between `2026-12-07T18:42:36Z` and `2026-12-07T18:42:54Z` on arm64 macOS with Python 3.12.4 and Matplotlib 3.10.8. Both exited 0 and produced identical PNG and JSON bytes. A source modified by one newline exited 1 before emitting either artifact. The scratch results are under `/private/tmp/agentcottage-r21-phases-figure.eh01nF`. The PNG SHA-256 is `55067cde366b4554e473d7d8df2ed2d222487d035137b0c879ba65b77dbe5001`. The sidecar SHA-256 is `612d724d47ac7f4a630ca7a4484da80349e5718744833cc452e3e1b4a08afaed`. The renderer SHA-256 is `68cdb13f47b7450b760f5023d39c513cb84ef7cac3e7d828c785ba49f59175ee`.

```sh
set -eu
scratch=$(mktemp -d)
python=${AGENTCOTTAGE_FIGURE_PYTHON:-python3}
render=docs/research/manuscript/render_r21_frozen_phases.py
source=docs/research/evidence/independent/r21-frozen-phase-replay/first.json
asset=output/figures/AgentCottage-R21-Frozen-Phases
for run in first replay; do
  MPLCONFIGDIR="$scratch/config" timeout 45 "$python" -B "$render" "$scratch/$run.png"
  cmp "$asset.png" "$scratch/$run.png"
  cmp "$asset.json" "$scratch/$run.json"
done
cp "$source" "$scratch/altered.json"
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

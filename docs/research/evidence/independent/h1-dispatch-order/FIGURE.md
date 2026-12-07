# H1 transport and source controls figure

The two panels render separate public development replays. Panel A shows the 12 exact decisions in the original supplied cell and 11 after changing one submitted source. The signed transport observations, 96 confirmed attempts and 18 charged candidate contacts were the same. Panel B shows four integrity controls on the later dispatch-order implementation. All retained their 96 confirmed attempts and withheld comparison. The panel's last row preserved two transport-only attempts as well as an independently invalid allocation. Both panels use synthetic fixture roles and data. [Fixed-transport replay](../../../development/h1-reply-evidence-scope/README.md) · [Dispatch-order replay](README.md)

The author visually checked the PNG for both exact-decision counts, all four rows, the charge and attempt labels, the supplied-cell denominator, and the synthetic scope line. Separate figure review remains open.

## Build and replay

Use macOS arm64, Python 3.12.4, Matplotlib 3.10.8 and the bundled DejaVu Sans font. The two renders ran in separate Matplotlib configurations between `2026-12-07T18:09:04Z` and `2026-12-07T18:09:38Z`. Both exited 0. Both PNGs and both JSON sidecars matched byte for byte. Each source was also changed separately in a scratch copy by appending a newline. Each changed input exited 1 with a source SHA-256 mismatch, empty stdout and no PNG or JSON sidecar.

```sh
set -eu
scratch=$(mktemp -d)
python=${AGENTCOTTAGE_H1_RENDERER:-python3}
render=docs/research/manuscript/render_h1_capture_controls.py
asset=output/figures/AgentCottage-H1-Capture-Controls
for pass in first replay; do
  MPLCONFIGDIR="$scratch/config-$pass" timeout 30 "$python" -B "$render" "$scratch/$pass.png"
  cmp "$scratch/$pass.png" "$asset.png"
  cmp "$scratch/$pass.json" "$asset.json"
done
for changed in docs/research/development/h1-reply-evidence-scope/first.json \
  docs/research/evidence/independent/h1-dispatch-order/first.json; do
  root=$(mktemp -d "$scratch/altered.XXXXXX")
  for input in docs/research/development/h1-reply-evidence-scope/first.json \
    docs/research/evidence/independent/h1-dispatch-order/first.json; do
    mkdir -p "$root/$(dirname "$input")"
    cp "$input" "$root/$input"
  done
  printf '\n' >> "$root/$changed"
  rc=0
  MPLCONFIGDIR="$scratch/config-first" timeout 30 "$python" -B "$render" \
    --root "$root" "$root/refused.png" > "$root/stdout.log" 2> "$root/stderr.log" || rc=$?
  test "$rc" -eq 1
  test ! -s "$root/stdout.log"
  test ! -e "$root/refused.png"
  test ! -e "$root/refused.json"
  rg -F "source SHA-256 mismatch: $changed" "$root/stderr.log"
done
```

The original scratch directory is `/private/tmp/agentcottage-h1-capture-figure.tZlTz9`. The PNG SHA-256 is `f6f2290d9b8d10113244a1204ed9e95cbf338f6aa4d13ec3bf0c2b11616306fa`. The sidecar SHA-256 is `e32acbd343f13ecce68cb651ae77185e2b86edd0bafd1dd836c2df405821b80b`. The renderer SHA-256 is `cbcf529a38cc5ef546283949af56d90bbd7ebe481bad1efafdca41a3f0ba77e1`.

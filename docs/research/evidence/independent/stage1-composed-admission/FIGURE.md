# Composed Stage 1 admission figure

The two panels use the three raw composed receipts in the independently replayed [public development archive](../../development/stage1-admission-qualification/evidence/native-first.tar.gz). Panel A gives the aggregate inquiry contacts and admitted comparisons for each supplied profile. Panel B retains all 48 assigned effect audits in each fixture. The third row uses a re-signed counterfactual unauthorized-start record. The primary grid remains inconclusive and the fourth arm is modeled. [Image and source manifest](../image-manifest.stage1-composed-admission.json) · [Development qualification](../../development/stage1-admission-qualification/README.md)

On arm64 macOS, Python 3.12.4 and Matplotlib 3.10.8 rendered both outputs byte for byte on two invocations and a clean archive replay. The 2040 × 951 PNG has SHA-256 `fec44b5be5a41431a8401e2c53009594f9ba5761affb4a03743f78fe06897b85`. The source projection JSON has SHA-256 `d207aeac8259816126bb8abce02b69d345ddccba2588bdee1a1cdfc26b8bed5b`. An extra newline on the source archive triggered the expected digest refusal and created neither output. The verifier separately checked the image dimensions, the archive member digests, every plotted count and its scope, the manifest schema and the Git object references. [First render commands and exits](FIGURE.log) · [Exact archive commands](FIGURE-ARCHIVE-REPLAY.log) · [First verifier-size correction](FIGURE-VERIFY-FIRST.log)

From the root of the independent-validation checkout, use the rendering environment with the recorded versions. The pinned figure and manuscript text are both at `bf473c0a5c5dd135557b075234c9f72e3defe226`.

```sh
set -eu
scratch=$(mktemp -d)
renderer=docs/research/manuscript/render_stage1_composed_admission.py
asset=output/figures/AgentCottage-Stage1-Composed-Admission
python=${AGENTCOTTAGE_FIGURE_PYTHON:-python3}
MPLCONFIGDIR="$scratch/config" timeout 45 "$python" -B "$renderer" "$scratch/replay.png"
cmp "$asset.png" "$scratch/replay.png"
cmp "$asset.json" "$scratch/replay.json"
python3 -B docs/research/evidence/independent/stage1-composed-admission/verify_figure.py
```

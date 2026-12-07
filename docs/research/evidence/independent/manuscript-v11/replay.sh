#!/usr/bin/env bash
set -euo pipefail

repo=$1
scratch=$2
python=$3
head=58ddc90ec981ae02ff7a96cb6bda7eb8d9159793
base=aa65608db1d0cf4f9555a5027b1f3a995f4e25db
historical=cc68212672b6daa7d9d12aa8f1f775d2b7b62b54
paper=docs/research/manuscript
manifest=$paper/PAPER-V1.1-SHA256SUMS
pdf=output/pdf/AgentCottage-Manuscript-v1.1.pdf
old_pdf=output/pdf/AgentCottage-Manuscript.pdf
figure=docs/research/development/h1-inline-relay/h1-inline-relay.png

set -x
test "$(git -C "$repo" rev-parse "$head^")" = "$base"
git -C "$repo" diff --exit-code "$historical" "$head" -- "$paper/AGENTCOTTAGE.md" "$old_pdf"
git -C "$repo" diff --exit-code "$base" "$head" -- \
  docs/research/PREREGISTRATION-V2.md docs/research/PREREGISTRATION-V2.1.md \
  docs/research/R2-FIRST-RESULT.md docs/research/2026-12-07-R21-FIRST-RESULT.md \
  docs/research/evidence/v2 docs/research/evidence/v21

mkdir "$scratch/archive" "$scratch/pages"
git -C "$repo" show "$head:$manifest" > "$scratch/input-manifest"
paths=()
while read -r _ path; do
  paths+=("$path")
done < "$scratch/input-manifest"
git -C "$repo" archive "$head" -- "$manifest" "${paths[@]}" | tar -x -C "$scratch/archive"

cd "$scratch/archive"
"$python" -c 'import sys, markdown, reportlab, PIL; print(sys.version.split()[0], markdown.__version__, reportlab.Version, PIL.__version__)'
shasum -a 256 -c "$manifest"
SOURCE_DATE_EPOCH=1796688000 "$python" "$paper/render.py" "$scratch/v1.1.pdf" \
  --source "$paper/AGENTCOTTAGE-V1.1.md" --flow-appendix
cmp "$scratch/v1.1.pdf" "$pdf"
env -u SOURCE_DATE_EPOCH "$python" "$paper/render.py" "$scratch/v1.0.pdf"
cmp "$scratch/v1.0.pdf" "$old_pdf"
shasum -a 256 "$manifest" "$pdf" "$old_pdf" "$figure"
pdfinfo "$pdf"
pdftotext -layout "$pdf" "$scratch/manuscript.txt"
pdftoppm -r 120 -png "$pdf" "$scratch/pages/page"
pdfimages -list "$pdf"
pdfimages -f 6 -l 6 -png "$pdf" "$scratch/embedded"
"$python" - "$figure" "$scratch/embedded-000.png" "$scratch/embedded-001.png" <<'PY'
from pathlib import Path
import sys

from PIL import Image

source = Image.open(sys.argv[1]).convert('RGBA')
embedded = Image.open(sys.argv[2]).convert('RGBA')
alpha_path = Path(sys.argv[3])
if alpha_path.exists():
    embedded.putalpha(Image.open(alpha_path).convert('L'))
assert source.size == embedded.size
assert source.tobytes() == embedded.tobytes()
print(f'embedded image matches every RGBA pixel at {source.width}x{source.height}')
PY

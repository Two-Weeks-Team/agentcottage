# Local private review archive

The [package scope and builder](PLAN.md) were pinned at `17b7894d5ce4cd1c8c650aed92759b2b1a62f8d6`. The archive name is `AgentCottage-private-evidence-e2b2ef2.tar.gz`. It assembles the two versioned manuscripts, the approved sanitized first summaries and methods, the reviewed working addenda, the 14 audited figure manifests and their exact Git sources, and selected development and operating-admission evidence. The top-level `README.md` links the collected artefacts. `catalogue.json` retains the exact Git heads, original paths, byte counts and hashes.

Two clean builds produced identical 5,377,139-byte archives at SHA-256 `dcb34d99c909a3e37791d039b45f98941de9c2f9c17be74e445e78bf0aac4f7b`. The package contains 179 files, including 176 exact Git members. Extraction and all 178 checksum entries passed. Appending one space to an extracted manifest triggered one checksum refusal and exit 1 in the scratch control. The retained archive still matches the first build. [Archive and checks receipt](receipt.json)

The archive is stored locally under this worktree's Git metadata. The original protected references remain opaque in the manifests, with zero custody originals included. The packet records the already reviewed historical and development evidence, including the open experimental gates. The distinct independent comparator, fresh custody, actual M2 and H3 evidence, and final external review remain due. The archive has no public or remote registration.

## Reproduce and inspect

Run from the independent worktree with Python 3.12.4 and the referenced local Git objects. The builder pins the exact figure inventory and selected source heads. Both build commands, their archive comparison, extraction and the intact file checks exited 0. The modified-copy control is retained separately.

```sh
set -eu
review=docs/research/evidence/independent/private-review-package
scratch=$(mktemp -d)
for run in first repeat; do
  timeout 55 python3 -B "$review/build.py" "$scratch/$run.tar.gz" > "$scratch/$run.json"
done
cmp "$scratch/first.tar.gz" "$scratch/repeat.tar.gz"
cmp "$scratch/first.json" "$scratch/repeat.json"
mkdir "$scratch/extracted"
tar -xzf "$scratch/first.tar.gz" -C "$scratch/extracted"
(cd "$scratch/extracted" && shasum -a 256 -c SHA256SUMS)
altered=$(jq -r '.figures[0].member' "$scratch/extracted/catalogue.json")
printf ' ' >> "$scratch/extracted/$altered"
code=0
(cd "$scratch/extracted" && shasum -a 256 -c SHA256SUMS) > "$scratch/control.log" 2>&1 || code=$?
test "$code" -eq 1
rg 'FAILED' "$scratch/control.log"
shasum -a 256 "$scratch/first.tar.gz"
shasum -a 256 -c "$review/SHA256SUMS"
```

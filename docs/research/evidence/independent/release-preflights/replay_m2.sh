#!/usr/bin/env bash
set -euo pipefail

author=$1
scratch=$2
head=2901a64f8ebedb90d040389333aff178c1e21399
authored=70f653d83b5568aed0700aa311bacf484af7ca79
source=5a2a4e7c2dd55adeadb7509e448021c6923f308b
stage=docs/research/development/m2-release-preflight
manifest=docs/research/m2-rehearsal/Cargo.toml

set -x
git -C "$author" diff --check "$authored" "$head"
git -C "$author" diff --exit-code "$source" "$head" -- docs/research/m2-rehearsal
test "$(git -C "$author" rev-parse "$source:docs/research/m2-rehearsal")" = 975d9ef55dc647cd0c7bf64f50822042c748c1c5
for exact in "$authored" "$head"; do
  folder="$scratch/$exact"
  mkdir "$folder"
  git -C "$author" archive "$exact" -- docs/research/{GOAL.md,M2-ENROLLED-JOURNALS.md,m2-rehearsal,development/m2-release-preflight} > "$folder/archive.tar"
  tar -xf "$folder/archive.tar" -C "$folder"
  (cd "$folder" && shasum -a 256 -c "$stage/SHA256SUMS" && shasum -a 256 "$stage/SHA256SUMS")
done
git -C "$author" show 1460755873575c1ef73734065f27cad6402078ad:README.md > "$scratch/kickoff.README.md"
printf '%s  %s\n' 5d960fe610b32ecfccd03304b97b6b7c178c3d7abb7db968a1d321d77f82f824 "$scratch/kickoff.README.md" | shasum -a 256 -c
cmp "$scratch/$authored/$stage/verification.log" "$scratch/$head/$stage/verification.log"

for copy in a b; do
  folder="$scratch/$copy"
  mkdir "$folder"
  git -C "$author" archive "$source" -- docs/research/m2-rehearsal > "$folder/archive.tar"
  tar -xf "$folder/archive.tar" -C "$folder"
  (
    cd "$folder"
    root=$(pwd -P)
    RUSTFLAGS="--remap-path-prefix=$root=/source/agentcottage" timeout 55 cargo build --offline --locked --release \
      --manifest-path "$manifest" --target-dir "$root/target" --bin m2-wire --bin m2-verify-anchor
  )
done
(
  cd "$scratch/a"
  root=$(pwd -P)
  RUSTFLAGS="--remap-path-prefix=$root=/source/agentcottage" timeout 55 cargo test --offline --locked --release \
    --manifest-path "$manifest" --target-dir "$root/target"
)
for bin in m2-wire m2-verify-anchor; do
  path="$scratch/a/target/release/$bin"
  cmp "$path" "$scratch/b/target/release/$bin"
  wc -c < "$path"
  file -b "$path"
  /usr/bin/vtool -show-build "$path"
  /usr/bin/otool -L "$path"
  /usr/bin/codesign --verify --strict "$path"
  rc=0
  timeout 6 "$path" > "$scratch/$bin.stdout" 2> "$scratch/$bin.stderr" || rc=$?
  printf '%s no-argument exit %s\n' "$bin" "$rc"
  test "$rc" -eq 2
  test ! -s "$scratch/$bin.stdout"
  cat "$scratch/$bin.stderr"
done
(cd "$scratch/a/target/release" && shasum -a 256 -c "$scratch/$head/$stage/BINARIES.sha256")

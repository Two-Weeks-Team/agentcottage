# Stage 1 exact-evidence revision wording

Read-only follow-up for `53869076d5574b736337c8114c9dd68e657d883b` against `a08fc946dff66aceabdffd59270166345110579a`. The delta updates the README and its manifest line. The command, binary pins, source and original verification log are unchanged. All eight exact archive entries verified at manifest SHA-256 `27fe16dbeacdfd7fbce028529f055b4e96ae3dc2eaefacc1203303cf0db5f3bb`. The [full independent replay](README.md#stage-1) covers those unchanged inputs.

The revised instruction requires the exact preflight evidence checkout because `GOAL.md` is pinned. In an independent scratch archive, adding one line to that file caused the manifest check to report `GOAL.md: FAILED` and exit 1 before temporary build allocation, archive creation or Cargo execution. The unmodified archive check exited 0. [Refusal transcript](stage1-wording-refusal.log)

```sh
set -eu
author=$(cd ../hypothesis-validation && pwd -P)
stage=docs/research/development/stage1-binary-preflight
base=a08fc946dff66aceabdffd59270166345110579a
head=53869076d5574b736337c8114c9dd68e657d883b
scratch=$(mktemp -d)
git -C "$author" diff --exit-code "$base" "$head" -- \
  docs/research/r2 docs/research/GOAL.md "$stage"/{reproduce.sh,BINARIES.sha256,verification.log}
git -C "$author" archive "$head" -- docs/research/{GOAL.md,2026-12-08-METHODS-ANCHOR-REGISTRATION.md,r2/Cargo.toml,r2/Cargo.lock,development/stage1-binary-preflight} > "$scratch/inputs.tar"
tar -xf "$scratch/inputs.tar" -C "$scratch"
cd "$scratch"
shasum -a 256 -c "$stage/SHA256SUMS"
printf '\nLocal wrong-evidence-revision control.\n' >> docs/research/GOAL.md
common=$(git -C "$author" rev-parse --path-format=absolute --git-common-dir)
result=0
GIT_DIR="$common" GIT_WORK_TREE="$scratch" timeout 8 sh -x "$stage/reproduce.sh" > "$scratch/refusal.log" 2>&1 || result=$?
test "$result" -eq 1
rg 'GOAL.md: FAILED' "$scratch/refusal.log"
if rg -n 'git archive|mktemp|cargo (test|build)' "$scratch/refusal.log"; then exit 1; fi
```

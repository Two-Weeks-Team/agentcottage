#!/bin/sh
set -eu

repo=$(git rev-parse --show-toplevel)
cd "$repo"
stage=docs/research/development/stage1-binary-preflight
shasum -a 256 -c "$stage/SHA256SUMS"
out=$(mktemp -d)
source_head=53b760f3e5d7f51d81c54115fe381cb285f4baa3
source_tree=57bd49ca8b31cee00f67a0054cf00c3916925ce8
tag=research/r21-candidate-v0.2.1
test "$(git rev-parse "$source_head:docs/research/r2")" = "$source_tree"
test "$(git rev-parse "$tag")" = c5bff0b55be6e37261740082b231c78c7b152300
test "$(git rev-parse "$tag^{commit}")" = 4a54d16c42006f2ffdcbcfb36e419efa0b325f38

export_research() {
  head=$1
  location=$2
  shift 2
  mkdir "$location"
  git archive "$head" "$@" | tar -xf - -C "$location"
}

build_release() (
  cd "$1"
  root=$(pwd -P)
  RUSTFLAGS="--remap-path-prefix=$root=/source/agentcottage" \
    timeout 55 cargo build --offline --locked --release \
    --manifest-path docs/research/r2/Cargo.toml --target-dir "$root/target"
)

for copy in a b; do
  export_research "$source_head" "$out/$copy" docs/research/r2 docs/research/development/h1-signed
  build_release "$out/$copy"
done
bin="$out/a/target/release/agentcottage-research"
cmp "$bin" "$out/b/target/release/agentcottage-research"
/usr/bin/codesign --verify "$bin"
(
  cd "$out/a"
  root=$(pwd -P)
  RUSTFLAGS="--remap-path-prefix=$root=/source/agentcottage" \
    timeout 55 cargo test --offline --locked --release \
    --manifest-path docs/research/r2/Cargo.toml --target-dir "$root/target"
)
cmp "$bin" "$out/b/target/release/agentcottage-research"

export_research "$tag^{commit}" "$out/frozen" docs/research
git -c gpg.ssh.allowedSignersFile="$out/frozen/docs/research/evidence/v2/allowed-signers" verify-tag "$tag"
(cd "$out/frozen" && shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS)
build_release "$out/frozen"
mkdir "$out/qualified"
cp "$bin" "$out/qualified/r2-stage1"
cp "$out/frozen/target/release/agentcottage-research" "$out/qualified/r21-frozen"
(cd "$out/qualified" && shasum -a 256 -c "$repo/$stage/BINARIES.sha256")

export_research "$source_head" "$out/source-comparator" docs/research
(
  cd "$out/source-comparator"
  evidence=docs/research/development/independent-comparator-admission
  shasum -a 256 -c "$evidence/SHA256SUMS"
  timeout 55 python3 -B "$evidence/replay.py" "$bin" "$out/replay-comparator"
  mkdir "$out/reference-comparator"
  tar -xzf "$evidence/first.tar.gz" -C "$out/reference-comparator"
  diff -qr "$out/reference-comparator" "$out/replay-comparator"
)

export_research 0bab6d0c6469164be4f4bfe096b54a0222084138 "$out/source-h1" docs/research
(
  cd "$out/source-h1"
  evidence=docs/research/development/h1-inline-relay
  shasum -a 256 -c "$evidence/SHA256SUMS"
  mkdir "$out/reference-h1" "$out/replay-h1"
  for role in 1 2 3; do
    timeout 55 python3 -B "$evidence/replay.py" "$bin" "$role" "$out/replay-h1/$role"
  done
  tar -xzf "$evidence/first.tar.gz" -C "$out/reference-h1"
  diff -qr "$out/reference-h1" "$out/replay-h1"
)

export_research eaa7202f89d381ca0f2e414d16bfeb9585927939 "$out/source-h2" docs/research
(
  cd "$out/source-h2"
  isolation=docs/research/development/h2-confirmation-isolation
  canonical=docs/research/development/canonical-h2
  shasum -a 256 -c "$isolation/SHA256SUMS"
  timeout 55 python3 -B "$isolation/probe.py" "$bin" "$out/replay-h2"
  timeout 55 python3 -B "$canonical/probe.py" "$bin" "$out/replay-canonical"
  mkdir "$out/reference-h2"
  tar -xzf "$isolation/first.tar.gz" -C "$out/reference-h2"
  diff -qr "$out/reference-h2/isolation" "$out/replay-h2"
  diff -qr "$out/reference-h2/canonical" "$out/replay-canonical"
)
printf 'Verified local binaries and public replays: %s\n' "$out"

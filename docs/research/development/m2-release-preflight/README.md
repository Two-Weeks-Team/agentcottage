# Reproducible M2 pilot executables

2026-12-08 · Local release build and paired read-only preflight

The M2 source is pinned to independently reviewed PR #48 head
`5a2a4e7c2dd55adeadb7509e448021c6923f308b`, Rust tree
`975d9ef55dc647cd0c7bf64f50822042c748c1c5`. Two separate clean exports
of that commit produced byte-identical arm64 executables. The Mach-O
files identify macOS 11.0 as their minimum, macOS SDK 27.2 and two system
library dependencies. The origin verified both binaries' embedded
signatures and executed their no-argument refusal paths. All 22 locked
M2 release-mode tests passed from the same source and remapped build path.

| Executable | Bytes | SHA-256 |
| --- | ---: | --- |
| `m2-wire` | 2,839,200 | `be61ca8ba416969bc9207fb6480415aaaef6a9c09d0e725ce772008955e8a688` |
| `m2-verify-anchor` | 707,520 | `6f34fa5c20124c4cc7d6ea20ad25b3240db7b227ba1d1353437965c0f49c5f61` |

A fresh command in the existing paired preflight shell reported arm64,
macOS 27.2.1 and the pinned kickoff HEAD. The actual README digest
matched the [allowlisted baseline](../../M2-PREFLIGHT.md) and the path had
no Git status entries. The full checkout status remains a separate run
precondition. Orca accepted the read-only input. A readback
using the prior cursor captured the command's complete marked output, and
the mutation lookup returned `terminal.send` in state `completed`. The
transport receipt and observed command output are recorded separately.
They establish the read-only check. The live enrolled route, transfer of
the executable, receiver verification and execution, isolated offline
probe, typed start, target effect, independent observer and successor
remain open. [Build and paired preflight transcript](verification.log)

## Reproduce the local release

Run in a Git checkout that contains the pinned commit. Use the recorded
arm64 macOS toolchain, Rust and Cargo 1.95.0, SDK 27.2 and linker 27106.1.
The local recipe creates no paired-host state.

```sh
set -eu
stage=docs/research/development/m2-release-preflight
source_head=5a2a4e7c2dd55adeadb7509e448021c6923f308b
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
test "$(git rev-parse "$source_head:docs/research/m2-rehearsal")" = 975d9ef55dc647cd0c7bf64f50822042c748c1c5
for copy in a b; do
  mkdir "$out/$copy"
  git archive "$source_head" docs/research/m2-rehearsal | tar -xf - -C "$out/$copy"
  (
    cd "$out/$copy"
    root=$(pwd -P)
    RUSTFLAGS="--remap-path-prefix=$root=/source/agentcottage" \
      timeout 55 cargo build --offline --locked --release \
      --manifest-path docs/research/m2-rehearsal/Cargo.toml \
      --target-dir "$root/target" --bin m2-wire --bin m2-verify-anchor
  )
done
(
  cd "$out/a"
  root=$(pwd -P)
  RUSTFLAGS="--remap-path-prefix=$root=/source/agentcottage" \
    timeout 55 cargo test --offline --locked --release \
    --manifest-path docs/research/m2-rehearsal/Cargo.toml --target-dir "$root/target"
)
for binary in m2-wire m2-verify-anchor; do
  cmp "$out/a/target/release/$binary" "$out/b/target/release/$binary"
  /usr/bin/codesign --verify "$out/a/target/release/$binary"
  result=0
  timeout 6 "$out/a/target/release/$binary" > "$out/$binary.stdout" 2> "$out/$binary.stderr" || result=$?
  test "$result" -eq 2
  test ! -s "$out/$binary.stdout"
done
pins="$(pwd -P)/$stage/BINARIES.sha256"
(cd "$out/a/target/release" && shasum -a 256 -c "$pins")
```

After approval of the enrolled route, the receiver verifies the hash of
the exact bytes delivered and records local startup separately from a
typed run. Keep the source pin, sender and recipient references and both
hash checks with the existing run anchor.

# Independent review of the M2 origin CLI

Reviewed `6a5ca33b02d02b231d2c3745c1d190cc08154b80` against `f5e74db6b3038fa35f385e110372c04b4fc3953e`. The M2 Rust change adds integration coverage. The wire implementation and lockfile are unchanged in this delta. All six source manifest entries matched. The source manifest SHA-256 is `814d8b94c7e0b15bd20561dba36bce2820b23f43d8fb84f37b0746651f226664`.

The full rehearsal suite passed 19 locked offline tests. The focused CLI test and its replay each passed. That test reserves and issues one start in a disposable origin journal and denies a repeat in the same epoch. After revocation advances the persisted epoch, an identical issue request exits 2 with empty stdout and one signed envelope on stderr. `verify-revocation-denial` returns the digest of the original preparation and both epochs. `recover-start` returns the original start bytes after revocation. The earlier lease still governs the receiver's handling of that start. The test creates no receiver journal and observes no target effect.

In a separate archive, changing the signed refusal from stderr to stdout made the focused test fail at `denial.stdout.is_empty()` with Cargo exit 101. This confirms that the test detects a regression in the output channel. Each run uses ephemeral role keys and a temporary journal. The replay checks the same outcomes across fresh fixtures and byte equality of recovery within each fixture.

With the extraction path remapped, two clean locked offline release builds produced identical `m2-wire` bytes, SHA-256 `a2be85011a2b73126abc0a68d81cf2378e925b1fb4b4cf2a8f094b516136872a`. The artifact is Mach-O arm64 with a deployment target of macOS 11.0. Local strict signature verification passed for the ad hoc signature. This establishes local build reproducibility on the recorded toolchain. An authorized transfer and verification at the actual receiver remain required. [Machine-readable findings and log digests](first.json)

## Commands and exits

Run from a local checkout containing the two commits. The reviewed archive used Rust and Cargo 1.95.0 on arm64 macOS 27.2, build `26B123`. Raw local logs are in `/private/tmp/agentcottage-m2-cli-review.o0hW6d`. The manifest check, full and focused tests, format, strict Clippy, both builds and binary comparisons exited 0. The mutated archive returned the expected exit 101.

```sh
set -eu
set -o pipefail
head=6a5ca33b02d02b231d2c3745c1d190cc08154b80
base=f5e74db6b3038fa35f385e110372c04b4fc3953e
scratch=$(mktemp -d)
git diff --check "$base" "$head"
for directory in source release-replay negative; do
  mkdir "$scratch/$directory"
  git archive "$head" -- docs/research | tar -xf - -C "$scratch/$directory"
done
manifest=docs/research/m2-rehearsal/Cargo.toml
checksums=docs/research/evidence/m2-cli-revocation/SHA256SUMS
probe=origin_cli_persists_one_start_and_emits_a_verifiable_refusal_on_stderr
(
  cd "$scratch/source"
  test "$(shasum -a 256 "$checksums" | cut -d ' ' -f 1)" = 814d8b94c7e0b15bd20561dba36bce2820b23f43d8fb84f37b0746651f226664
  shasum -a 256 -c "$checksums"
  export CARGO_TARGET_DIR="$scratch/target"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest" > "$scratch/test.log" 2>&1
  timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  timeout 60 cargo clippy --offline --locked --manifest-path "$manifest" --all-targets -- -D warnings > "$scratch/clippy.log" 2>&1
  for run in first replay; do
    timeout 60 cargo test --locked --offline --manifest-path "$manifest" --test anchor "$probe" -- --exact > "$scratch/$run.log" 2>&1
  done
)
(
  cd "$scratch/negative"
  python3 - <<'PY'
from pathlib import Path

path = Path('docs/research/m2-rehearsal/src/bin/m2-wire.rs')
source = path.read_text()
old = 'eprintln!("{}", json!(denial.envelope()));'
new = 'println!("{}", json!(denial.envelope()));'
assert source.count(old) == 1
path.write_text(source.replace(old, new, 1))
PY
  result=0
  CARGO_TARGET_DIR="$scratch/negative-target" timeout 60 cargo test --locked --offline --manifest-path "$manifest" --test anchor "$probe" -- --exact > "$scratch/negative.log" 2>&1 || result=$?
  test "$result" -eq 101
  rg 'panicked at tests/anchor.rs:334:5' "$scratch/negative.log"
)
for directory in source release-replay; do
  (
    cd "$scratch/$directory"
    RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" timeout 60 cargo build --release --locked --offline --manifest-path "$manifest" --bin m2-wire > "$scratch/$directory-release.log" 2>&1
  )
done
bin=docs/research/m2-rehearsal/target/release/m2-wire
first="$scratch/source/$bin"
replay="$scratch/release-replay/$bin"
shasum -a 256 "$first" "$replay"
cmp "$first" "$replay"
file "$first"
/usr/bin/codesign --verify --strict "$first"
/usr/bin/codesign -dv --verbose=2 "$first"
/usr/bin/otool -l "$first" | awk '/LC_BUILD_VERSION/{found=1} found && /minos/{print;exit}'
```

The last documented live preflight is the [7 December 2026 checkpoint](../../../2026-12-07-LIVE-GATE-CHECKPOINT.md). This review adds local fixture evidence. The current signed role and scope bindings, approved journal pair and delivery receipt, one actual effect with independent before and after read-back, real offline and post-revocation refusals, and accepted successor handoff remain due.

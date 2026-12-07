#!/bin/bash
# Reconstruct the two development executables and verify disclosed replay bytes.
set -euo pipefail

current=$1
historical=$2
out=$3
mkdir "$out"
out=$(cd "$out" && pwd -P)
candidate=c5b7638544402635987d62ac5066be60c6259103
evidence=241c8216f6231102e243894a09648a1e51c01117
frozen=4a54d16c42006f2ffdcbcfb36e419efa0b325f38
tag=c5bff0b55be6e37261740082b231c78c7b152300
frozen_binary=9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83
manifest=docs/research/r2/Cargo.toml
study=docs/research/development/stage1-composed-admission
old_evidence=docs/research/evidence/v21
binary=release/agentcottage-research

record() {
    printf '$'
    printf ' %q' "$@"
    printf '\n'
    local code=0
    "$@" || code=$?
    printf 'exit=%s\n' "$code"
    return "$code"
}

archive() {
    local repository=$1 head=$2 target=$3
    shift 3
    mkdir "$target"
    printf '$ git -C %q archive %q --' "$repository" "$head"
    printf ' %q' "$@"
    printf ' | tar -xf - -C %q\n' "$target"
    local code=0
    git -C "$repository" archive "$head" -- "$@" | tar -xf - -C "$target" || code=$?
    printf 'exit=%s\n' "$code"
    return "$code"
}

build_release() (
    local source=$1 target=$2
    cd "$source"
    printf 'source=%s\n' "$(pwd -P)"
    local flags=--remap-path-prefix=$(pwd -P)=/source/agentcottage
    record env -u CARGO_ENCODED_RUSTFLAGS "RUSTFLAGS=$flags" "CARGO_TARGET_DIR=$target" \
        CARGO_BUILD_JOBS=2 timeout 60 cargo build --release --locked --offline --manifest-path "$manifest"
    record shasum -a 256 "$manifest" docs/research/r2/Cargo.lock "$target/$binary"
)

{
    record sw_vers
    record uname -m
    record rustc -vV
    record cargo -vV
    record xcodebuild -version
    record xcrun --sdk macosx --show-sdk-version
    record xcrun --find ld
    record xcrun ld -v
    record python3 --version
    record python3 -c 'import cryptography; print("cryptography", cryptography.__version__)'
    record git -C "$current" diff --exit-code "$candidate" "$evidence" -- \
        docs/research/r2 "$study/replay.py" \
        docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json}
    archive "$current" "$candidate" "$out/A" docs/research/r2 \
        docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json}
    mkdir "$out/second-distinct-source"
    archive "$current" "$evidence" "$out/second-distinct-source/longer-archive" \
        docs/research/GOAL.md docs/research/r2 "$study" \
        docs/research/development/h1-frozen-input/first.tar.gz \
        docs/research/development/h1-h2-joint-assignment/{first.tar.gz,replay.py} \
        docs/research/development/h1-registry-condition-admission/{first.tar.gz,freshness-first.tar.gz} \
        docs/research/development/h2-effects/target-fixture.py
    archive "$historical" "$frozen" "$out/frozen" docs/research/r2 \
        docs/research/PREREGISTRATION-V2.1.md "$old_evidence" docs/research/evidence/v2/allowed-signers
} > "$out/preparation.log" 2>&1

second="$out/second-distinct-source/longer-archive"
(
    cd "$second"
    record shasum -a 256 -c "$study/SHA256SUMS"
    record shasum -a 256 "$study/SHA256SUMS"
) > "$out/candidate-evidence.log" 2>&1
(
    cd "$out/frozen"
    record test "$(git -C "$historical" rev-parse "$tag^{}")" = "$frozen"
    record git -C "$historical" -c "gpg.ssh.allowedSignersFile=$PWD/docs/research/evidence/v2/allowed-signers" \
        verify-tag "$tag"
    record shasum -a 256 -c "$old_evidence/R21-SHA256SUMS"
    record shasum -a 256 "$old_evidence/R21-SHA256SUMS"
) > "$out/frozen-evidence.log" 2>&1

build_release "$out/A" "$out/target-a" > "$out/build-a.log" 2>&1 &
first_pid=$!
build_release "$second" "$out/independent-target-b" > "$out/build-b.log" 2>&1 &
second_pid=$!
first_code=0
second_code=0
wait "$first_pid" || first_code=$?
wait "$second_pid" || second_code=$?
test "$first_code" = 0 && test "$second_code" = 0
build_release "$out/frozen" "$out/target-frozen" > "$out/build-frozen.log" 2>&1

candidate_a="$out/target-a/$binary"
candidate_b="$out/independent-target-b/$binary"
baseline="$out/target-frozen/$binary"
(
    record cmp "$candidate_a" "$candidate_b"
    record shasum -a 256 "$candidate_a" "$candidate_b" "$baseline"
    record test "$(shasum -a 256 "$baseline" | cut -d ' ' -f 1)" = "$frozen_binary"
    record file "$candidate_a" "$candidate_b" "$baseline"
    record wc -c "$candidate_a" "$candidate_b" "$baseline"
    record dwarfdump --uuid "$candidate_a" "$candidate_b" "$baseline"
    record xcrun vtool -show-build "$candidate_a"
    record codesign --verify --strict --verbose=2 "$candidate_a"
    record codesign --verify --strict --verbose=2 "$candidate_b"
) > "$out/artifacts.log" 2>&1

(
    cd "$second"
    mkdir "$out/public-reference"
    record tar -xzf "$study/first.tar.gz" -C "$out/public-reference"
    record timeout 55 python3 -B "$study/replay.py" "$candidate_a" "$out/replay-a"
    record timeout 55 python3 -B "$study/replay.py" "$candidate_b" "$out/replay-b"
    record diff -qr "$out/public-reference" "$out/replay-a"
    record diff -qr "$out/public-reference" "$out/replay-b"
    record diff -qr "$out/replay-a" "$out/replay-b"
    record shasum -a 256 "$study/first.tar.gz" "$out/replay-a/summary.json" "$out/replay-b/summary.json"
) > "$out/candidate-replay.log" 2>&1

(
    cd "$out/A"
    flags=--remap-path-prefix=$(pwd -P)=/source/agentcottage
    record env -u CARGO_ENCODED_RUSTFLAGS "RUSTFLAGS=$flags" "CARGO_TARGET_DIR=$out/target-a" \
        CARGO_BUILD_JOBS=2 timeout 60 cargo test --release --locked --offline --manifest-path "$manifest"
) > "$out/candidate-tests.log" 2>&1

(
    cd "$out/frozen"
    printf '$ timeout 30 %q run docs/research/r2/development/cases.json > %q\n' \
        "$baseline" "$out/frozen-traces.json"
    timeout 30 "$baseline" run docs/research/r2/development/cases.json > "$out/frozen-traces.json"
    printf 'exit=0\n'
    record cmp "$old_evidence/r21-development-traces.json" "$out/frozen-traces.json"
    record shasum -a 256 "$out/frozen-traces.json"
) > "$out/frozen-replay.log" 2>&1

printf 'Verified candidate release, public replay and frozen R2.1 binary\n'

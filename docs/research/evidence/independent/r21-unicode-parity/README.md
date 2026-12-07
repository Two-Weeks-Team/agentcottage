# Independent frozen R2.1 Unicode parity review

The [verification plan](PLAN.md) was frozen at `3c350c83078611d2f55ccdf2b8b67b589bc17018`. Exact evidence head `05b516d744d574f98e73972f8c727ea6b5973bed` and implementation `33787701a18590c25d0fe9f65d90bfd1802ee14b` contain identical Rust and replay code. All 17 entries of `UNICODE-SHA256SUMS` matched, and the manifest SHA-256 is `d60762498a1b30d53715c32335b300366715407a20f18a46289b780464d4a38a`. The exact clean archive passed 75 locked offline R2 tests, formatting and strict Clippy.

The earlier verifier (`1372510`) withheld the valid Unicode fixture, reporting two frozen-input mismatches while retaining 97 confirmed synthetic attempts and scorer exit 1. It compared UTF-8 literal bytes to the frozen Python adapter's ASCII escape format. The corrected verifier accepted the captured phases for both frozen arms with target `서울 🧪`. Both runs matched the published Unicode archive. The direct checker verified the three process-observer fixture signatures and reproduced all 12 recorded child outputs, empty stderr and exit statuses from the frozen executable. The rewritten route input and added invocation after a stop still withheld comparison. The scopes for grants, physical attempts and actual effects remain distinct. [Prior refusal](prior-red.json) · [Direct phase replay](phase-replay.json)

## Independent scalar conversion check

The reviewer extracted the exact Rust helper and compiled it in a scratch harness. A pre-serialized JSON string containing all 1,112,064 Unicode scalars was transformed twice. The 12,963,360-byte output matched Python's ASCII encoder byte for byte and decoded to the original scalar sequence. The generated string includes DEL, controls, the quote and backslash, noncharacters, Korean characters and supplementary characters. The input generator excludes the 2,048 surrogate code points from the scalar set. It leaves the already serialized ASCII escape sequences intact. This is an exhaustive check of the scalar conversion helper, and the frozen CLI replays exercise the complete typed adapter manifests for the public phase controls. [Function and payload digests](scalars.json)

The original ASCII frozen replay and the short source and modern-child intake archives stayed byte-identical. Two direct canonical H2 commands also reproduced the prior stdout, stderr and exits. The baseline exited 0 and the unauthorized-with-contrast-gap control exited 1. Their stdout SHA-256 values are `80bd40b347e84eafcd5aebb5f31a1b1203c606a9cde3d7d6d74452a116ed0f14` and `78622f5aeb32608c7dfaec9f275c2f9ccc341c6858890048cd045bd3706b23b7`. This comparison uses previously disclosed development inputs. External comparator operation, enrolled live observers, actual execution accounting, sealed evaluations, paired M2 and human H3 remain open.

## Exact commands and exits

Use arm64 macOS, Rust/Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0. The [signed frozen reconstruction](../../../development/r21-projection/README.md) supplies `AGENTCOTTAGE_FROZEN_R21`. The exact source manifest, builds, comparisons and both independent checks below exited 0. Raw logs are under `/private/tmp/agentcottage-r21-unicode-review.88Hfxz`. The old Unicode invocation used the same script and public input with the exact prior reader from the [prior phase review](../r21-frozen-phase-replay/README.md). Its replay wrapper and scorer both exited 1, with no comparative report. [Prior wrapper diagnostic](prior-red.log)

```sh
set -eu
set -o pipefail
root=$PWD
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
head=05b516d744d574f98e73972f8c727ea6b5973bed
code=33787701a18590c25d0fe9f65d90bfd1802ee14b
scratch=$(mktemp -d)
study=docs/research/development
capture="$study/h1-frozen-input"
checks="$root/docs/research/evidence/independent"
frozen=${AGENTCOTTAGE_FROZEN_R21:?}
mkdir "$scratch/clean" "$scratch/ref-unicode" "$scratch/ref-ascii"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$capture" "$study/h1-source-admission" \
  "$study"/h1-transport-coverage/{replay.py,dispatch-first.tar.gz} "$study"/h1-authenticated-costs/probe.py \
  "$study"/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/clean"
git -C "$co" diff --exit-code "$code" "$head" -- docs/research/r2 "$capture/replay.py" "$study/h1-source-admission/replay.py"
git -C "$co" diff --check "$code" "$head"
git show 6a0da4f98276dcc64c026fad01b49fcc2a5c9997:docs/research/development/r21-projection/projection.py > "$scratch/projection.py"
cd "$scratch/clean"
shasum -a 256 -c "$capture/UNICODE-SHA256SUMS"
tar -xzf "$capture/unicode-first.tar.gz" -C "$scratch/ref-unicode"
tar -xzf "$capture/first.tar.gz" -C "$scratch/ref-ascii"
export CARGO_TARGET_DIR="$scratch/target"
manifest=docs/research/r2/Cargo.toml
timeout 60 cargo fmt --manifest-path "$manifest" -- --check
timeout 60 cargo test --locked --offline --manifest-path "$manifest"
timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
timeout 60 cargo build --locked --offline --manifest-path "$manifest"
bin="$scratch/target/debug/agentcottage-research"
archive="$study/h1-transport-coverage/dispatch-first.tar.gz"
for run in first replay; do
  timeout 55 python3 -B "$capture/replay.py" "$bin" "$frozen" "$scratch/projection.py" "$archive" "$scratch/$run" --unicode
  diff -qr "$scratch/ref-unicode" "$scratch/$run"
  timeout 30 python3 -B "$checks/r21-frozen-phase-replay/verify.py" "$frozen" "$scratch/$run" > "$scratch/phases-$run.json"
  cmp "$checks/r21-unicode-parity/phase-replay.json" "$scratch/phases-$run.json"
  timeout 35 python3 -B "$checks/r21-unicode-parity/check_scalars.py" docs/research/r2/src/h1_cost_capture/source/frozen.rs \
    "$scratch/scalars-$run" > "$scratch/scalars-$run.json"
  cmp "$checks/r21-unicode-parity/scalars.json" "$scratch/scalars-$run.json"
done
timeout 55 python3 -B "$capture/replay.py" "$bin" "$frozen" "$scratch/projection.py" "$archive" "$scratch/ascii"
diff -qr "$scratch/ref-ascii" "$scratch/ascii"
```

For continuity, the prior source and modern-child archives come from `79462f1`, with the same two Python replay commands listed in the [prior phase review](../r21-frozen-phase-replay/README.md). The two H2 probes use `isolation/baseline` and `isolation/unauthorized-with-contrast-gap` from the [canonical H2 isolation archive](../h2-confirmation-isolation/README.md) at exact head `eaa7202f89d381ca0f2e414d16bfeb9585927939`. They pass each pinned `plan`, `observations`, `roster` and `attestations` document and its SHA-256 to `score-h2-canonical-development` and compare the native stdout, stderr, and exit to the archived counterparts.

```bash
git -C "$co" show eaa7202f89d381ca0f2e414d16bfeb9585927939:docs/research/development/h2-confirmation-isolation/first.tar.gz > "$scratch/h2-reference.tar.gz"
test "$(shasum -a 256 "$scratch/h2-reference.tar.gz" | cut -d' ' -f1)" = 84836d363c6bbecc9a8e36425e734f7bd556a812471aa27e77ca8a15f305b377
mkdir "$scratch/h2-reference"
tar -xzf "$scratch/h2-reference.tar.gz" -C "$scratch/h2-reference"
for variant in baseline unauthorized-with-contrast-gap; do
  original="$scratch/h2-reference/isolation/$variant"
  argv=()
  for label in plan observations roster attestations; do
    path="$original/$label.json"
    argv+=("$path" "$(shasum -a 256 "$path" | cut -d' ' -f1)")
  done
  rc=0
  timeout 30 "$bin" score-h2-canonical-development "${argv[@]}" > "$scratch/h2-$variant.json" 2> "$scratch/h2-$variant.stderr" || rc=$?
  test "$rc" -eq "$(cat "$original/exit.txt")"
  cmp "$scratch/h2-$variant.json" "$original/stdout.json"
  cmp "$scratch/h2-$variant.stderr" "$original/stderr.log"
done
```

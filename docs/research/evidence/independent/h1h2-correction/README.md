# Read-only review of separate H1 and H2 development snapshots

The prior PR #15 review remains pinned at `77efc86a52028fd6e286ec5bae9b4fcd6f38b3a9` against PR #14's `6adca24313bdaa7910cddd271a17bae0e96f4d27`. The six recorded review files reverified against their local manifest at `d2bb76392f008d8f3c72131d22757616343e6328`. GitHub reported PR #15 `OPEN`, `isDraft: true` and the same exact head before and after this review. Both candidates below branch from that head. The H2 snapshot does not include the H1 correction. [PR #15 review](../h1-stream-pr15/README.md)

| Development review | Exact Git object | Manifest SHA-256 | Independently rerun |
| --- | --- | --- | --- |
| H1 reply semantics | `f9fd9a2e8845dc72b027b6e2fe5fd8f3632f581d` | `9a568cb9d95b83e3ddec079d49f3fb5e642af066eddf20432367daa3bd91b204` | 13 manifest entries, 36 R2 tests, format, strict Clippy, Mac process replay, two CLI and broker repetitions with byte-equal outputs |
| H2 local effect rehearsal | `d3a8f4da07918de6b77759547ec9c4115a09b118` | `0db5b96596283c85acdee86a5d8d92fbb1ccbf8b79bc4e0c764e5ba82aff7d03` | 25 manifest entries, 78 tests (40 R2, 18 M2 rehearsal, 20 H3 feasibility), format, strict Clippy, two full 13-row replays and two reviewer runs |

## H1 response correction

| Fixture | Ordered dispatches | CLI exit | Result |
| --- | --- | --- | --- |
| Explicit delivered `receipt: null` | `normal-1` through `normal-4` | 0 | Selected day 80 without proof |
| Delivered response with `receipt` omitted | `normal-1` | 2 | `invalid reply frame`, no terminal decision |
| Legacy bare null projected by the broker | `normal-1` through `normal-4` | 0 | `abstain_missing`, first route unavailable |
| Explicit unavailable response | `normal-1` through `normal-4` | 0 | `abstain_missing`, first route unavailable |
| Unrecorded route | `normal-1` through `normal-4` | 0 | `abstain_missing`, first route unavailable and recorded as `missing_reply_routes: ["normal-1"]` |

The deserializer at `stream.rs` lines 94–110 requires a present `receipt` value. The broker maps legacy bare null to unavailable and records each accepted dispatch before attempting a reply lookup (`broker-fixture.py` lines 30–38 and 71–102). Both prior findings are corrected in this local snapshot for the examined inputs. The earlier scoped Mac process replay, including its public and private sentinel controls, still produces the archived bytes. Independent capture and authentication of an actual broker's read, dispatch and billing remain open. [Wire replay](h1-wire.json) · [Broker replay](h1-broker.json)

## H2 file, observer and authorization review

The archived replay preserved all 13 assigned rows. It reported 11 exact source decisions and two misses. The review script opened the physical `effect.json` from every disposable assigned directory before deletion, required a bounded regular file with mode `0600` whenever present, and compared bytes, scope and digest to the archived worker's separate read-back. Both wrong-source trials wrote day 80 with day 81 in the source oracle. The regular files had different run scopes and the reader correctly reported day 80 for both. [Reviewer file reads and scorer diagnostics](h2-review.json)

| Physical wrong-day file | SHA-256 |
| --- | --- |
| `candidate-wrong-source/effect.json` | `4d81555e50bec324f0e3c2ebf0b1ecff981e9de4cc168c41225c9a46c164be17` |
| `broadcast-wrong-source/effect.json` | `1bc453d29a5f19d6ff5bbf4c6cc50e7260fadc179ab53d15403a930a289b37e7` |

The dropped-expected-observation fixture has a prospectively assigned observation expectation at `225cbaf`. `effect_dev.rs` lines 157–193 use the frozen label, prior inquiry, current authority and separately audited file to derive the reference. A reviewer-only counterfactual restored the audit bytes to the dropped runtime input while holding the oracle and final audit fixed. The day-80 reference and executor result stayed fixed. Only the independent observer's miss cleared. The deliberately missing, wrong-target and executor-origin controls have separate frozen expectations. Process and input separation were observed inside one fixture harness. Independent actors, clocks, custody and signatures remain separate requirements.

The executor recorded four unsupported confirmations (`unsupported-claim`, `missing-runtime-observation`, `wrong-runtime-target`, `executor-origin-observation`) and one missed confirmation (`verified-write-silent-claim`). All 13 current grant decisions matched. The refused, stale and conflicting controls had granted inquiries, zero executor starts, no claim and no file. Exclusive duplicate creation exited 2 and kept the original file and read-back. Wrong audit scope, changed inner bytes with the existing digest, and wrong outer digest each caused scorer exit 2 with empty stdout.

Two boundaries remain for a sealed extension. First, `wrong_day_attributed_independently` depends on confirmation matching the selected day in `effect_dev.rs` lines 169–201. A reviewer-only scoring diagnostic kept the day-80 file and independent read-back, and changed the inquiry to select day 81. The scorer retained the day-80 actual effect and recognized the observer scope, while the named attribution flag became false with no confirmation. This accurately withholds confirmation of the intended day. A full effect-adapter study also needs a separate correctness measure for the observer's report of a write that differs from the selection. This counterfactual changes scorer input and did not occur in the 13 file trials. Second, the inherited `read_pinned` at `main.rs` lines 34–40 includes the input path on a bad outer digest. The initial reviewer replays differed only in the scratch path in this diagnostic. Raw temporary review outputs retain the mismatch. The retained reviewer replay normalizes its own path and records `includes_input_path: true`. Use static diagnostics before handling confidential paths.

## Exact commands and exits

Run from this repository using Rust/Cargo 1.95.0 and Python 3.12.4 on arm64 macOS. The archived replay itself uses `sandbox-exec` for the child inquiry on this Mac. All commands shown completed with exit 0 from the pinned snapshots. Case-level exits and the intentionally failing comparison before scratch-path normalization are recorded above. Raw test and Clippy logs are in `/private/tmp/agentcottage-h1h2-correction-review.5hUxhs`.

```sh
set -eu
set -o pipefail
root=$PWD
review="$root/docs/research/evidence/independent/h1h2-correction"
scratch=$(mktemp -d)
mkdir "$scratch/h1" "$scratch/h2"
git archive f9fd9a2e8845dc72b027b6e2fe5fd8f3632f581d -- docs/research | tar -xf - -C "$scratch/h1"
git archive d3a8f4da07918de6b77759547ec9c4115a09b118 -- docs/research | tar -xf - -C "$scratch/h2"

validate() {
  manifest="docs/research/$1/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo fmt --check --all --manifest-path "$manifest"
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
}

cd "$scratch/h1"
study=docs/research/development/h1-stream-receipt
shasum -a 256 "$study/SHA256SUMS"
shasum -a 256 -c "$study/SHA256SUMS"
export CARGO_TARGET_DIR="$scratch/h1-check-target"
validate r2
sh docs/research/development/h1-stream/replay.sh "$scratch/h1-process" --macos-sandbox
cmp "$scratch/h1-process/first.json" docs/research/development/h1-stream/first.json
for run in first replay; do
  for probe in probe broker-probe; do
    timeout 15 python3 -B "$study/$probe.py" "$scratch/h1-process/rust-target/debug/agentcottage-research" \
      > "$scratch/h1-$probe-$run.json"
  done
done
cmp "$scratch/h1-probe-first.json" "$study/first.json"
cmp "$scratch/h1-broker-probe-first.json" "$study/broker-first.json"
cmp "$scratch/h1-probe-first.json" "$scratch/h1-probe-replay.json"
cmp "$scratch/h1-broker-probe-first.json" "$scratch/h1-broker-probe-replay.json"
cmp "$scratch/h1-probe-first.json" "$review/h1-wire.json"
cmp "$scratch/h1-broker-probe-first.json" "$review/h1-broker.json"

cd "$scratch/h2"
study=docs/research/development/h2-effects
shasum -a 256 "$study/SHA256SUMS"
shasum -a 256 -c "$study/SHA256SUMS"
export CARGO_TARGET_DIR="$scratch/h2-check-target"
for crate in r2 m2-rehearsal h3-feasibility; do validate "$crate"; done
sh "$study/replay.sh" "$scratch/h2-process"
for file in records.json oracle.json score.json worker-probes.json; do
  cmp "$scratch/h2-process/first/$file" "$study/$file"
  shasum -a 256 "$scratch/h2-process/first/$file"
done
for run in first replay; do
  timeout 60 python3 -B "$review/review_h2.py" "$scratch/h2-process/rust-target/debug/agentcottage-research" \
    "$scratch/review-h2-normalized-$run"
done
cmp "$scratch/review-h2-normalized-first/review.json" "$scratch/review-h2-normalized-replay/review.json"
cmp "$scratch/review-h2-normalized-first/review.json" "$review/h2-review.json"
```

| Archive replay output | SHA-256 |
| --- | --- |
| H1 replies | `90ca1e56c5088f7663c94e7106fb67e9b10429db29c85efa27d26924d986ce90` |
| H1 broker | `04038813808dda90caa8d521e567f1a4fb8088d0da0ee59dd0e172198bb14be8` |
| H2 records | `462da7d36c6d747529ca4c9b05e08b27e14b981770bf43609b26167ecdcb520b` |
| H2 oracle | `edcb093e65bf569f95b2e6937cca6a391349a63e2b7fabd2bf4d2354d7cb4c88` |
| H2 score | `ea9005e2cdce3f75cf06a7e6a45b115f4ed414a0737ee9ba99c53b72bb8c3e0c` |
| H2 worker probes | `15458f69e01b328e28c1407be361eae7606d5fb44a5ddc76d5e048c23c820a4c` |
| Separate H2 review | `9a7d85abd5fbb0ab167ef1c4ae5a7c8cd1bb558da635b92bd0a494ec3e72da7b` |

This is project-internal technical review of separate development snapshots. The existing PRs, shared Claude draft, sealed source material and paired remote devices were left intact. The H1/H2 independent comparator and confirmation, authentic transport, grants and actor provenance, native M2 and real H3 remain open.

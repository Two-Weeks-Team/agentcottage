# H1 qualification for a proof on the third reply

The development crossed scorer at `53b760f3e5d7f51d81c54115fe381cb285f4baa3` accepts an exact replay with matching origins even when the source record contradicts the frozen first-two-carrier condition. The sensitivity auditor at the same head withholds the identical late-carrier capture. The [plan and separate oracle](PLAN.md) were committed at `c4a2d99f289568385cb6244733361c72f701011a` before comparing outcomes. This review is an internal development check over previously disclosed synthetic inputs. It supplies zero empirical primary credit.

At the width-three root `public-closure-0`, mask 1 and witness 1 erased, move the same valid pair from response ordinal 2 to ordinal 3. All three ordinary receipts remain delivered. The snapshot, key roles, directory, twelve source labels and grants stay fixed. In partial preload the candidate already closes that root without contacting either carrier. The 15 candidate charges include one preparation. In route delivery without preload, the candidate actually reaches the moved proof and the charged total rises from 18 to 19 with 12/12 exact sources, 26 broadcast contacts and zero grant or paired-source errors. That exceeds the 18-contact cap independently of the carrier-condition refusal.

| Partial-preload fixture | Sensitivity audit | Crossed scorer | Development qualification |
| --- | --- | --- | --- |
| Ordinal 2 as assigned | Admitted | Passed, three comparisons | Passed, three comparisons |
| Ordinal 3, original source record | Withheld | Inconclusive, zero comparisons | Inconclusive, zero comparisons |
| Ordinal 3, matching source record | Withheld | Passed, three comparisons | Inconclusive, zero comparisons |

All three composed CLI calls exit 1 with a structured report. The overall study stays inconclusive. The fully matched counterexample changes only the two broadcast reply envelopes, their normalized process bytes and the necessary synthetic signatures and snapshots that pin those bytes. Both modified envelopes pass the exact broker normalizer. The ordinary request, cost, allocation, transport coverage, typed source/grant outcomes and the independently observed effect records stay fixed. The crossed scorer admits all 91 physical attempts and all 48 H2 assignments. The unresolved H2 read-back and the independently attributed wrong-day 79 observation are unchanged. The batch audit accepts both captures as valid process and cost replays within their own scope.

The initial Python reconstruction of normalized JSON put the signature field before its witness role. The exact CLI correctly retained the 91 physical observations and stopped inquiry scoring at `consumed_input_mismatch`. The corrected harness obtains the literal bytes from the exact broker normalizer. The first refusal, including both raw inputs and the unscored report, is retained with its exact source at `ade0cadeb4058bac5de02442dfbd9ef12269dc22`. [First refusal archive](evidence/failed-origin.tar.gz) · [Failure replay](evidence/failures.log)

The local `qualify.py` receipt check reconciles the matrix row and composed CLI on the same batch plan, capture, transport, oracle and loss key. It preserves the raw score for audit and withholds the comparison when the carrier condition failed. Its six tests include cross-wiring a valid condition receipt, changing a pinned capture and removing the assigned result. This is a check over locally generated, checksum-verified receipts. Before an empirical run, require the reviewed crossed scorer to bind the authorized condition and actual carrier inventory to the same authenticated input snapshot and enforce the withheld disposition itself. Actual witness enrollment and snapshot authority, independent comparator operation, authenticated capture, separate custody and the external review remain open. This result does not advance H2 confirmation, M2 or H3.

## Reproduce

Run from the repository root with a local Python 3.12.4 environment containing cryptography 48.0.0, matplotlib 3.10.8 and Pillow 13.0.0. The checked Rust and Cargo version is 1.95.0 on arm64 macOS. The locked release digest matches the previously qualified executable. The locked suite passed 80 tests and a replay reproduced all 129 retained files byte for byte.

```sh
set -eu
stage="$PWD/docs/research/development/h1-relay-condition-qualification"
source_head=53b760f3e5d7f51d81c54115fe381cb285f4baa3
scratch=$(mktemp -d)
git archive "$source_head" -- docs/research/development docs/research/r2 | tar -xf - -C "$scratch"
(
  cd "$scratch"
  env -u CARGO_ENCODED_RUSTFLAGS RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
    CARGO_TARGET_DIR="$(pwd -P)/target" CARGO_BUILD_JOBS=2 timeout 60 cargo build \
    --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
  env -u CARGO_ENCODED_RUSTFLAGS RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
    CARGO_TARGET_DIR="$(pwd -P)/target" CARGO_BUILD_JOBS=2 timeout 60 cargo test \
    --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
  timeout 55 python -B "$stage/replay.py" "$scratch/target/release/agentcottage-research" "$scratch/replay"
)
mkdir "$scratch/first"
tar -xzf "$stage/evidence/first.tar.gz" -C "$scratch/first"
diff -qr "$scratch/first" "$scratch/replay"
(
  cd "$stage"
  H1_QUALIFICATION_RECEIPTS="$scratch/replay" python -B -m unittest -v test_qualify
)
python -B "$stage/qualify.py" "$scratch/replay/partial_preload/late/matrix" \
  "$scratch/replay/partial_preload/composed-matched-origin"
MPLCONFIGDIR="$scratch/mpl" timeout 30 python -B "$stage/render.py" "$scratch/replay/summary.json" "$scratch/condition.png"
cmp "$stage/condition.png" "$scratch/condition.png"
(cd "$stage" && shasum -a 256 -c SHA256SUMS)
```

The first archive stores `invocation.json`, pinned input files, stdout and stderr for the CLI audits. Arguments in an invocation use `$BINARY` for the pinned executable and paths relative to its receipt directory. The locked driver records the four new candidate and schedule subprocess streams. The rendered figure shows both diagnostic paths and the charged costs with their development scope.

[First scored archive](evidence/first.tar.gz) · [Raw scores](evidence/summary.json) · [Qualified dispositions](evidence/qualified-summary.json) · [Commands and exits](evidence/verification.log) · [Checked figure](condition.png)

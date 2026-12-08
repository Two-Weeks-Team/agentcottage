# Admit the signed R2.1 schedule-only baseline

The new development command, `score-h1-h2-crossed-frozen-schedule-development`, joins the actual signed R2.1 schedule policy to the charged broker observations. Every baseline row must have an authenticated `FrozenR21` source with verified child phases and a matching terminal before its reached replies enter the carrier check. The normalizer retains the witness attachments on those same request bytes. The unchanged frozen child receives the ordinary receipt projection. The delivery capture contains only candidate transcripts in this mode. Its joint plan, effect signature domain, and output scope identify the frozen schedule path.

The positive control retains the fixed 12-root workload, 12/12 exact source decisions and zero grant errors per comparison arm. The candidate uses 17 inquiries and one charged preparation against 26 charged frozen schedule requests. The transport audit retains 94 already charged requests and the independent H2 audit retains 48 assignments, with one unresolved observation and day 79 attributed on the separate wrong-day row. The cell emits three paired comparisons inside the incomplete synthetic study.

| Control | H1 comparisons | Boundary |
| --- | ---: | --- |
| Actual frozen schedule, assigned witness delivery | 3 | Frozen phases and reached proof both qualify |
| Authenticated duplicate on a third reply | 0 | Wrong carrier with identical frozen phase inputs and outputs |
| Changed literal frozen child input | Withheld before grading | `frozen_input_mismatch` |
| Exact modern-interface process in the schedule role | 0 | Verified frozen schedule absent |

Both carrier and role refusals retain the same H2 effect report. The frozen child-input refusal leaves the 94 confirmed physical attempts visible and withholds H1 and H2 because source admission could not establish the complete inquiry run. Every new command exits 1 under the overall study's inconclusive scope. The historical frozen-origin refusal and compared modern control remain byte-identical under the prior command. The new suite adds no physical inquiry beyond the archived 94 and no empirical primary credit.

Two archive builds reproduce release SHA-256 `003baa82c0cc5c99f714d095dc4472974a93e28f717641a88fa0e6327cae03df` and all 122 exact invocation and result files. The 80 locked Rust tests, formatting and strict Clippy pass. All 225 earlier carrier files and the complete 144-profile sensitivity matrix reproduce byte for byte under their earlier commands. The fresh relative rendering procedure reproduced the original PNG.

The frozen schedule executable and the prior source tree and patch are unchanged. The [successor patch](../frozen-schedule-admission.patch) applies only to a disposable directory after applying the earlier carrier patch. The frozen-selective companion and modeled fourth-arm rows retain their previously recorded provenance. Actual independent comparator operation, untouched authorized custody and transport, the complete crossed design, and external review remain open.

## Reproduce

From this checkout, prepare two exact archive builds as in the [carrier admission evidence](../../h1-crossed-carrier-admission/README.md), with Rust/Cargo 1.95.0 and existing offline dependencies. After applying the original carrier patch, apply this successor and build from the archive root. Use the pinned signed R2.1 binary and the projection from `6a0da4f98276dcc64c026fad01b49fcc2a5c9997` as described in the [diagnostic](../README.md). Run the following from the patched release root with Python 3.12.4 and cryptography 48.0.0. `review` is the absolute validation checkout and `out` is a fresh directory.

```sh
git apply --check "$review/docs/research/development/h1-crossed-frozen-schedule/frozen-schedule-admission.patch"
git apply "$review/docs/research/development/h1-crossed-frozen-schedule/frozen-schedule-admission.patch"
export RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" CARGO_BUILD_JOBS=2
unset CARGO_ENCODED_RUSTFLAGS
cargo fmt --check --manifest-path docs/research/r2/Cargo.toml
timeout 60 cargo build --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
timeout 60 cargo test --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
timeout 55 python -B "$review/docs/research/development/h1-crossed-frozen-schedule/qualify.py" \
  docs/research/r2/target/release/agentcottage-research "$frozen" "$projection" \
  "$review/docs/research/development/h1-crossed-frozen-schedule/evidence/first.tar.gz" \
  "$review/docs/research/development/h1-crossed-carrier-reached/evidence/first.tar.gz" "$out"
```

[Prior refusal and first command red receipts](red.tar.gz) · [Exact first inputs and outputs](first.tar.gz) · [Machine-readable results](summary.json) · [Verification log](verification.log) · [Verified figure](frozen-qualification.png)

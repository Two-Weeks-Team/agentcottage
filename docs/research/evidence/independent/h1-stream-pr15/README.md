# H1 process-boundary review for draft PR #15

Reviewed `77efc86a52028fd6e286ec5bae9b4fcd6f38b3a9` against PR #14's reviewed `6adca24313bdaa7910cddd271a17bae0e96f4d27`. GitHub reported PR #15 as an open draft at the requested head. Both Git objects were extracted into clean archives. [Private draft](https://github.com/Two-Weeks-Team/agentcottage/pull/15)

## Findings

**Important before sealed transport. Require explicit empty evidence.** In `docs/research/r2/src/stream.rs` lines 94–101, `Delivered.receipt` is a Serde `Option<Receipt>`. A delivered reply that omits the field deserializes exactly like one with `receipt: null`. Lines 157–188 credit either as a completed read. On the four-route fixture with no proof, omitting the second reply's receipt returned exit 0 and selected day 80, with exactly the same transcript as explicit null. Marking the same route `unavailable` correctly yielded `abstain_missing`. Require an explicit wire field or a distinct empty variant and keep all three cases in the regression suite. Impact is incomplete evidence being counted as covered when a broker or adapter omits a value. [Probe and transcript](probe-first.json)

The archived broker also converts a legacy `receipt: null` into `delivered` at `broker-fixture.py` lines 30–38. The legacy schema calls null a silent route in `docs/research/r2/README.md` line 28. The broker replay produced the same day-80 selection without a quorum. Use an explicit fixture outcome from the broker, backed by a completed read for an empty reply. [Broker adapter transcript](broker-probe-first.json)

**Medium accounting gap.** In `broker-fixture.py` lines 71–77, the reply lookup occurs before the verified dispatch is appended to `contacts`. Removing the second reply entry raised `KeyError` after the child issued that dispatch and produced no broker transcript. Preserve the authorized attempt and its terminal outcome in the meter even if lookup or reply decoding fails. [Broker adapter transcript](broker-probe-first.json)

**Retained authority prerequisite.** `stream.rs` lines 124–131 check trust bytes against a digest supplied in the same start frame. Route reachability also comes from that frame and is filtered before contacts in `resilient.rs` lines 128–131 and 179–187. An intentional fixture change setting the third route `reachable: false` changed broadcast's selection from day 81 to day 80 and left the unavailable list empty. The production comparison must pin the authorized roster and trust data independently and express transient losses on eligible routes as unavailable replies. The changed roster is a sensitivity diagnostic outside the fixed fair-comparison envelope. The streamed trace supplies no independently authenticated meter or snapshot enrollment.

## Reproduced behavior

- The review broker sent only a start frame and withheld each reply until it observed the matching flushed dispatch. Startup rejected route receipts, coverage, observer fault and false-claim fields with zero dispatches. Wrong route and wrong ordinal each exited 2 after the first dispatch. EOF while awaiting a reply exited 2 without a finished frame.
- The candidate made two contacts and selected day 80. The first two dispatches and finished frame were identical when the broker's unreleased third response held a newer receipt or malformed data. With the same changed response, broadcast selected day 81 after four contacts. Malformed data caused broadcast to exit 2 after the third dispatch with no finished frame. The changed receipt probe intentionally holds the proof snapshot fixed and tests isolation of unreleased bytes.
- A denied grant made zero dispatches and returned `not_evaluated`. A missing route without qualifying proof caused a four-dispatch `abstain_missing`. The Mac fixture under `sandbox-exec` read a public sibling sentinel and refused reading the synthetic private sentinel. The private-file result covers the tested profile and directory on this Mac. [Mac two-process transcript](macos-first.json)
- All 73 locked offline tests passed with Rust/Cargo 1.95.0 on macOS arm64. R2 passed 35, M2 rehearsal passed 18 and H3 feasibility passed 20. Strict Clippy and formatting passed on all three manifests. The supplied 15-file manifest verified, with SHA-256 `72591dbb1231075a2bc720bef385e294121db07aa7f94306d0a2a6132c1d9fb3`. Supplied, first and repeated Mac transcripts were byte-identical. The 17 independent pipe cases also replayed byte-identically. An initial reviewer invocation selected a test-only Cargo target and failed to find the CLI. A second invocation used the wrong serialized spelling of `select` in the assertion. Both were corrected in the review harness before the retained run.

## Compatibility replay

Each listed file was generated separately from both input commits and compared with `cmp`. The witness and signed replay scripts also compared the generated ledger bytes with their tracked fixture.

| Output | SHA-256 |
| --- | --- |
| Witness unsigned statement report | `d46916c98e65abf71591e3906276a7f970436dfddf3e6cad8bb86530abf41f1e` |
| Witness-signed fixture | `1c1a9fde9419ce4f6f5e3f87b70de3373fdce5f54074443a405dc494e47d0c71` |
| Witness candidate trace | `6ce47a5c42e94181389319bf0d8a33071b4cb0fac005f4310d831fa369ad2208` |
| Policy request trace | `df57c53b92d5986fec66201c9356b6db2f5e0d75d57a9712f797bf6ffb5d907e` |
| Ledger audit | `fca7839b73710895890531d863960c69bedde563133188b18cd2ce23c6bd92fe` |
| Earlier signed trace | `6967ec4d29eb56994ed654ac44b9288e163b8776e988f3753daa669783679f2e` |
| R2.1 visible development trace | `7b2bb50410b7db16d05c3404124330919a91e9fef6c7701c015b19fe94a5c582` |

## Reproduce locally

Review used Python 3.12.4, cryptography 48.0.0, Rust/Cargo 1.95.0 and macOS arm64. Use a shell with `pipefail`. Raw command logs remain in `/private/tmp/agentcottage-pr15-review.vt5Q2v`.

```sh
set -eu
set -o pipefail
review_dir=$(mktemp -d)
review_files="$PWD/docs/research/evidence/independent/h1-stream-pr15"
mkdir "$review_dir/base" "$review_dir/head"
git archive 6adca24313bdaa7910cddd271a17bae0e96f4d27 | tar -xf - -C "$review_dir/base"
git archive 77efc86a52028fd6e286ec5bae9b4fcd6f38b3a9 | tar -xf - -C "$review_dir/head"
cd "$review_dir/head"
shasum -a 256 docs/research/development/h1-stream/SHA256SUMS
shasum -a 256 -c docs/research/development/h1-stream/SHA256SUMS
for crate in r2 m2-rehearsal h3-feasibility; do
  export CARGO_TARGET_DIR="$review_dir/$crate-target"
  manifest="docs/research/$crate/Cargo.toml"
  cargo test --locked --offline --manifest-path "$manifest"
  cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
  cargo fmt --check --all --manifest-path "$manifest"
done
sh docs/research/development/h1-stream/replay.sh "$review_dir/stream-replay" --macos-sandbox
cmp "$review_dir/stream-replay/first.json" docs/research/development/h1-stream/first.json
for output in first replay; do
  timeout 30 python3 -B "$review_files/probe.py" "$review_dir/head" \
    "$review_dir/stream-replay/rust-target/debug/agentcottage-research" > "$review_dir/probe-$output.json"
done
cmp "$review_dir/probe-first.json" "$review_dir/probe-replay.json"
cmp "$review_dir/probe-first.json" "$review_files/probe-first.json"
for output in first replay; do
  timeout 30 python3 -B "$review_files/broker_probe.py" "$review_dir/head" \
    "$review_dir/stream-replay/rust-target/debug/agentcottage-research" > "$review_dir/broker-probe-$output.json"
done
cmp "$review_dir/broker-probe-first.json" "$review_dir/broker-probe-replay.json"
cmp "$review_dir/broker-probe-first.json" "$review_files/broker-probe-first.json"
for archive in base head; do
  cd "$review_dir/$archive"
  export CARGO_TARGET_DIR="$review_dir/$archive-replay-target"
  sh docs/research/development/h1-witness/replay.sh "$review_dir/$archive-witness"
  sh docs/research/development/h1-signed/replay.sh "$review_dir/$archive-signed"
  cargo run --manifest-path docs/research/r2/Cargo.toml --quiet --offline --locked -- \
    run docs/research/r2/development/cases.json > "$review_dir/$archive-r21.json"
done
for item in prepared-first.json fixtures-first.json candidate-first.json policy.json audit.json; do
  cmp "$review_dir/base-witness/$item" "$review_dir/head-witness/$item"
done
for item in first.json audit.json; do
  cmp "$review_dir/base-signed/$item" "$review_dir/head-signed/$item"
done
cmp "$review_dir/base-r21.json" "$review_dir/head-r21.json"
```

The pre-existing `research-kickoff` Codex session independently reproduced the wire ambiguity and found the legacy-silent translation and missing-entry meter issues. Orca request `5f757783-4935-4786-8599-07dec665c78c` ended with `turn: own` and `outcome: success`. This session re-ran both adapter probes and retained their first and byte-identical replay. The sole shared Claude terminal's draft was preserved.

This is project-internal review of synthetic development evidence. The independently operated comparator, authenticated transport and cost capture, actual witness enrollment and snapshot agreement, clean H1/H2 custody and effect adapters, live paired M2 and human H3 remain open. The separate development cache and availability accounting lane remains separate from this review.

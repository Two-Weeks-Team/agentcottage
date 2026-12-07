# Independent common reply and charged-stop review

Reviewed public development evidence at `2f7273117faf9be93fa710c0029cd09497a73532`. Git object `612404ecd11b16c3356c5bf2f2fbdc80357eade3` supplies its implementation. The 16-file source manifest matched at SHA-256 `1ad101d74b0becbb980a0a4928401ce528f8562a851ebb49e6d95acd744a5624`. A clean locked archive passed 52 R2, 18 M2 rehearsal and 20 H3 intake tests. Strict Clippy and format passed in each crate. The historical signed frozen release was independently verified at SHA-256 `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83`. [Review controls](PLAN.md)

| Paired response condition | Charged per arm | Current schedule arm | Frozen schedule arm |
| --- | ---: | --- | --- |
| Valid ordinary receipt | 4 | Day 81 | Day 81 |
| Malformed first receipt | 1 | Stopped, no source | Stopped, no source |
| Wrong origin on first route | 1 | Stopped, no source | Stopped, no source |
| Missing first broker entry | 1 | Integrity stop, no source | Integrity stop, no source |
| Explicitly empty first route | 4 | Day 81 | Day 81 |
| First route timeout | 4 | Abstained for missing evidence | Day 81 |

The two paths produced identical event tapes for each paired condition. The modern process exits 2 when the broker stops it before delivery. The legacy adapter records its own invalid broker reply and withholds the terminal inquiry. This revises the earlier legacy materialization behavior for the tested ordinary faults. It does not change the frozen binary's policy or its ordinary-loss interpretation. The separate candidate control obtained two valid fixture signatures on a completed empty second response and selected day 80 in two charges. The previous stream transcript stayed byte-identical at `c91d17f743015ea28161510cefd9062b518cad284bd20a358957a7b164befa7c`.

The literal legacy claim selected day 80 in one registry lookup while the fixture held day 81 on a skipped route. The wrong tick, wrong origin and omitted-revision fixtures each recorded one registry contact and four route contacts, then selected day 81. Wrong tick went through the literal projection. The rejected origin and unrepresentable claim were separately labeled. The paired tape reproduced at SHA-256 `1affca43f313da3d2e06d02b2832922bd56467a43b40bc4a5c4eb02910a3fc79`. The independent result reproduced at SHA-256 `0108685ba8742bce9c62166cab9c8cec0b7134ad421aaa2f0ca0be5c8c4db487`. [Paired dispositions and exact decoder exits](first.json)

## Open methods findings

The candidate's route origin and registry scope checks establish equality to fixture references supplied by the harness. `broker_reply.rs` lines 11–39 and 79–92 bind the directory digest, sequence and endpoint. Keep the independently authenticated run, arm, assigned condition, per-delivery freshness, and endpoint roster bound to the transport and assessment before sealing. Equal directory bytes across arms or conditions may be appropriate. The digest alone supplies no distinct delivery identity. Handler-side parse and stop equivalence is separate from authenticated transport and cost evidence.

The supplementary variant probe held the expected registry origin and dispatch fixed. With a wrong origin, `DeliveredRegistry` normalized to `origin_rejected`, null coverage and continuation (exit 0), while `Empty` produced the static `broker empty origin mismatch` diagnostic and exit 2. Matching-origin empty normalized to `empty` with no coverage; a mismatched directory reference exited 2. The behavior follows `broker_reply.rs` lines 117–142. Explicitly freeze the accounting and fallback/stop disposition for failed origin authentication on both registry forms. Treat unresolved delivery separately from a valid empty read. This difference is currently outside the paired route controls and the complete/timeout primary registry cross.

## Reproduce

Run from the `independent-validation` repository root. Rust/Cargo 1.95.0 and Python 3.12.4 on arm64 macOS were used. Use the signed frozen binary built following the [crossed condition review](../../development/crossed-intake-audit/README.md), and set `AGENTCOTTAGE_FROZEN_R21` to its absolute path. The commands below exited 0; expected per-probe refusals exited 2 as recorded in `first.json`. Raw local logs are in `/private/tmp/agentcottage-common-boundary-review.Xa3vhZ`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/evidence/independent/common-reply-boundary"
work=$(mktemp -d)
mkdir "$work/current"
frozen=${AGENTCOTTAGE_FROZEN_R21:?}
head=2f7273117faf9be93fa710c0029cd09497a73532
git archive "$head" -- docs/research | tar -xf - -C "$work/current"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$work/projection.py"
git diff --check c82772c.."$head"
test "$(shasum -a 256 "$frozen" | cut -d ' ' -f 1)" = 9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83
cd "$work/current"
study=docs/research/development/common-reply-boundary
shasum -a 256 "$study/SHA256SUMS"
shasum -a 256 -c "$study/SHA256SUMS"
export CARGO_TARGET_DIR="$work/target"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
  timeout 60 cargo fmt --check --all --manifest-path "$manifest"
done
timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml --locked --offline
binary="$work/target/debug/agentcottage-research"
sh "$study/replay.sh" "$work/play" "$binary" "$frozen" "$work/projection.py"
cmp "$work/play/first.json" "$study/first.json"
for run in first replay; do
  timeout 25 python3 -B "$review/verify.py" "$binary" "$work/play/$run.json" > "$work/review-$run.json"
done
cmp "$work/review-first.json" "$work/review-replay.json"
cmp "$work/review-first.json" "$review/first.json"
```

The project-internal check covers the two public comparison paths and selected synthetic faults. The independent fourth arm, real endpoint provenance, empirical cost capture, reviewed private protocol freeze and fresh custody remain open.

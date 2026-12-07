# Independent replay of linked H1 and H2 capture admission

Reviewed preparation `cc538df8bed7b479a5703c4be39a32987b45f6c4`, registered procedure `3ac5f1fe63c552e162347fbb37d43549433b8f29`, implementation `a6210420e3671f9fb0daf96599f6eb11262eab21` and evidence head `b762c9db808a2d5499af6ce0b0d8943f2e30052e`. Two disposable preparations matched archived `plan.json` and `observations.json` byte for byte. Their digests are `c2687c5cbbdf89f7f175c2ffff221e796530cc3baa00a86e3ff648ec3c199d32` and `aa1a7f02d977c553c29428d94e9dec2a1875608d9bfdc5ecd0df27bdd2c42d8c`. The prepared bundle has 24 distinct run/target assignments, each joined to the expected arm, root, case and broker cell. These are previously disclosed public fixture inputs and newly created disposable local effects.

All 18 evidence manifest entries verified. The evidence archive passed 110 locked offline tests (64 R2, 19 M2 rehearsal, 27 H3), format and strict Clippy. The implementation replays and the evidence-head replay matched all 29 original files and the summary SHA-256 `45924cc729a4fc8bebdd5f9cda1b303c95577b6af43cfbf472755487b904e7cb`. The joined score exited 1 and reported H1 **18/26**, **24/24** exact source decisions, 16 starts, and 1 unresolved H2 audit in 24 assignments. Independent recount from the prepared inputs found 15 verified writes and eight verified absences in addition to the unresolved audit. The candidate's first ordinary root selected day 81, independently attributed the actual day 80 fixture write, and withheld confirmation of the intended effect.

The standalone H1 and H2 admission commands on the same inputs exited 0 and 1 and returned report objects exactly equal to the corresponding parts of the linked score. All six registered linked negatives exited 2 with empty stdout. They cover swapped arms with equal decisions, a foreign broker cell, a missing origin, a reused origin run, a changed source, and substituted H2 capture terminal output. A separately prepared reused-target probe in the plan also exited 2 with empty stdout. The independent summaries and probe files match across replays. [Independent contract](contract.json) · [Machine-readable result](first.json)

This project-internal verification covers the two-arm preloaded fixture. The separate four-arm crossed study still requires an authenticated condition and origin commitment, controlled custody, authenticated effect actors and equivalent granted access. The linked report uses supplied fixture roots and observed disposable effects. [Prospective comparison](../../../INDEPENDENT-COMPARISON-DRAFT.md)

## Exact replay

Use Rust/Cargo 1.95.0 and Python 3.12.4. The preparation manifest SHA-256 is `c3685de417e46613dce8b3e57c1abea484bfaba45e13ccc08f2b8aec920eb381`. The complete manifest SHA-256 is `8d3984c7d668e6359504846d3cfd64b978f8886febc2e0b33937cef7fd3461ec`. The scored archive SHA-256 is `33141d7564071ed801ad8f8394dbb958696b2057dc1677506c4d4c26d9a5d36b`. The top-level builds, replay, comparisons and probes below exited 0. The two preparation replays and separate score checks are recorded in `/private/tmp/agentcottage-linked-preparation-review.QH4ivE`; scored replays and independent probes are in `/private/tmp/agentcottage-linked-capture-review.Gf8Rtn`. The linked CLI form is `score-h1-h2-linked-development PLAN PLAN_SHA OBSERVATIONS OBSERVATIONS_SHA`.

```sh
set -eu
set -o pipefail
checkout=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review="$PWD/docs/research/evidence/independent/linked-capture-admission"
head=b762c9db808a2d5499af6ce0b0d8943f2e30052e
scratch=$(mktemp -d)
mkdir "$scratch/evidence" "$scratch/reference" "$scratch/prepared"
study=docs/research/development/linked-capture-admission
git -C "$checkout" diff --check cc538df "$head"
git -C "$checkout" diff --exit-code a621042 "$head" -- docs/research/r2 "$study/replay.py" "$study/prepared-inputs.tar.gz"
git -C "$checkout" archive "$head" -- docs/research/{r2,m2-rehearsal,h3-feasibility} "$study" \
  docs/research/development/{h1-capture-admission,h2-capture-admission,h2-effects,h2-unresolved-audit,h1-stream} \
  docs/research/development/h1-signed/{trust.fixture.json,signed.fixture.json} | tar -xf - -C "$scratch/evidence"
cd "$scratch/evidence"
shasum -a 256 -c "$study/SHA256SUMS"
shasum -a 256 -c "$study/PREPARED-SHA256SUMS"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
tar -xzf "$study/prepared-inputs.tar.gz" -C "$scratch/prepared"
export CARGO_TARGET_DIR="$scratch/target"
for crate in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$crate/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo fmt --manifest-path "$manifest" -- --check
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
done
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml
bin="$CARGO_TARGET_DIR/debug/agentcottage-research"
for run in first replay; do
  timeout 60 python3 -B "$study/prepare.py" "$scratch/$run-preparation"
  diff -qr "$scratch/$run-preparation" "$scratch/prepared"
  timeout 60 python3 -B "$study/replay.py" "$bin" "$scratch/$run"
  diff -qr "$scratch/$run" "$scratch/reference"
  timeout 60 python3 -B "$review/verify.py" "$bin" "$scratch/$run" "$review/contract.json" "$scratch/$run-probes" > "$scratch/$run-independent.json"
  cmp "$scratch/$run-independent.json" "$review/first.json"
done
diff -qr "$scratch/first-probes" "$scratch/replay-probes"
```

# Admit the carrier condition inside the crossed scorer

The patched development command `score-h1-h2-crossed-carrier-development` requires a separately custody-signed condition in the joint plan. The signed condition covers the complete crossed key, the preload mode, the four closure roots in their frozen order and the standalone matrix rules. Those rules pin the oracle, witness trust, preparation and ordinary reply bytes. The signature also binds the inquiry plan, physical role roster and broker roster. The scorer checks the custody signature and matches the declared key and closure order to the authenticated crossed run. It replays the same pinned batch material, reconciles the physical preparation charge and checks the normalized reached replies against the admitted source. It applies the reused matrix carrier test to that capture before scoring H1. Observed delivery disagreements withhold comparison while keeping available physical and H2 records.

The [frozen plan](PLAN.md) uses the previously disclosed partial-preload fixture with mask 1, witness 1 erased and complete registry. The valid pair moves from the second to the third reached reply on one closure root. Both signatures and every ordinary receipt are retained. The matched-origin control has consistent re-signed synthetic broker observations for the actual third reply.

| Capture | Legacy paired comparisons | New paired comparisons | New H1 cell |
| --- | ---: | ---: | --- |
| Assigned carrier on the second reply | 3 | 3 | Passed |
| Third reply with original origin | 0 | 0 | Inconclusive, source record mismatch |
| Third reply with matching origin | 3 | 0 | Inconclusive, assigned carrier mismatch |

All three remain local development results and return exit 1 because the overall study is incomplete. All retain 91 physical attempts, exact source counts and candidate/broadcast charges of 15/26. The joint report is identical to the admitted fixture, including the 48 assignments, one unresolved read-back and separately attributed wrong-day 79 effect. The old plan, wrong assigned key and changed closure order each exit 2 with empty scoring stdout, as does the invalid custody signature. These integrity errors remain separate from an observed carrier mismatch.

The unchanged release rejects the new development command. Its archived matched-origin control still emits all three comparisons. The [red input and transcripts](evidence/red.tar.gz) preserve both results. The first patched build passed the behavioral checks and exceeded Clippy's enum size threshold. The final patch boxes the optional signed condition. The two final patched release builds match byte for byte, as do all 225 first and replay files. All 80 locked Rust tests and strict Clippy pass. The three legacy crossed controls and the complete 144-profile standalone sensitivity replay keep their previous bytes, including the matrix's five withheld, one missing and two input-integrity controls. [Initial lint failure](evidence/clippy-first.log)

This patch applies only to disposable copies of the pinned source. The project worktree retains the patch and reproducible inputs. It changes no existing candidate, historical commands or frozen evidence. The patch and figure were verified by the implementation worktree. Independent review of this exact patch, enrollment for real custody, actual snapshot and delivery capture, and a genuinely independent fourth comparator are still required for primary assessment. The evidence covers the fixed synthetic complete-registry cell and admits zero empirical primary results. Actual H2 effects, paired M2 and H3 remain open.

## Reproduce

Use installed Python 3.12.4 with cryptography 48.0.0 and matplotlib 3.10.8, and Rust/Cargo 1.95.0 on arm64 macOS. No network access is needed for the pinned Rust build. Run from the repository root.

```sh
set -eu
stage="$PWD/docs/research/development/h1-crossed-carrier-admission"
input="$PWD/docs/research/development/h1-relay-condition-qualification/evidence/first.tar.gz"
source_head=53b760f3e5d7f51d81c54115fe381cb285f4baa3
build=$(mktemp -d)
git archive "$source_head" -- docs/research/development docs/research/r2 | tar -xf - -C "$build"
(
  cd "$build"
  git apply --check "$stage/carrier-admission.patch"
  git apply "$stage/carrier-admission.patch"
  export RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" CARGO_BUILD_JOBS=2
  unset CARGO_ENCODED_RUSTFLAGS
  cargo fmt --check --manifest-path docs/research/r2/Cargo.toml
  timeout 60 cargo build --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
  timeout 60 cargo test --release --locked --offline --manifest-path docs/research/r2/Cargo.toml
  timeout 55 python -B "$stage/check.py" docs/research/r2/target/release/agentcottage-research "$input" ./replay
)
mkdir "$build/first"
tar -xzf "$stage/evidence/first.tar.gz" -C "$build/first"
diff -qr "$build/first" "$build/replay"
MPLCONFIGDIR="$build/mpl" timeout 25 python -B "$stage/render.py" \
  "$build/replay/summary.json" "$stage/evidence/first.tar.gz" "$build/replay.png"
cmp "$stage/carrier-admission.png" "$build/replay.png"
(cd "$stage" && shasum -a 256 -c SHA256SUMS)
```

Each receipt directory contains the exact pinned arguments, exit, stderr and stdout. `$BINARY` denotes the remapped release executable. File arguments are relative to that receipt directory. The release executable SHA-256 is `63781e740c661be0f6000fbde36cf8be8f5e50697159ec7f3c85f82375ccde6d`. The [verification log](evidence/verification.log) covers the standalone matrix comparison. The [red replay log](evidence/red.log) verifies the retained original refusal.

[Source patch](carrier-admission.patch) · [First patched transcripts](evidence/first.tar.gz) · [Machine-readable results](evidence/summary.json) · [Matrix results](evidence/matrix-summary.json) · [Verified figure](carrier-admission.png)

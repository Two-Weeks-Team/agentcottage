# Independent check of crossed H1 conditions

The three-arm development replay at `c82772c8773f22c1f02134ef208724ece9e3f347` reproduced all six preserved output files byte for byte. The signed R2.1 release rebuilt to the expected SHA-256, `9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83`. All 16 integrated manifest entries verified against manifest SHA-256 `8c98ce2f1c3e2dbfe86b9a0945ac0ecba759fc6a6531504b1f512b0190806180`. Locked offline tests passed in all three crates (49 R2, 18 M2 rehearsal, 20 H3 intake), as did strict Clippy and format.

The independent checker compared 5,184 root-by-arm projections with their pinned observed contacts and frozen source labels. The underlying data reuse 48 paired candidate/broadcast fixture captures and 36 frozen R2.1 inquiries. The assigned cross has 144 cells and 99 primary cells. Each observed arm scored 12/12 exact sources in every cell. Every cell remained inconclusive because the independently operated comparator was absent. The scorer exited 1 on both clean replays. Frozen R2.1 used 16, 23 and 30 contacts under complete, intermittent and unavailable direct-registry conditions. The schedule comparator used 26 each time. These are constructed development cells on twelve roots. [Source-pinned review result](first.json)

## Condition binding finding

The existing aggregate scorer reconciles contact accounting and checks the grid key, frozen directory and arm inventory. The development input carries `planned_registry_roots` separately from its metered delivery outcomes. In the single predeclared counterexample, the archived complete registry trace was substituted for only the frozen R2.1 arm in the matching unavailable cell. The plan, source oracle, cell key and both other arms stayed fixed. With the modified run freshly hashed, the existing scorer reported 16 frozen contacts with an empty planned registry list. It still exited 1 for the missing independent comparator. Its partial column can therefore carry a validly reconciled ledger from the wrong condition. The independent checker compared the ledger to the observed condition-specific tape and refused the substitution with exit 2 before scoring it. [Frozen diagnostic procedure](PLAN.md)

The original three-arm replay matches its archived observations and has no identified condition mismatch. Before fresh scoring, require the custodian's independently anchored assignments and broker promise to bind each cell, root, arm, ordered roster, proof availability, erasure and allowed response. The verifier must check actual delivery and attempts against those promises, including the separate preparation ledger. Keep internally reconciled material, but flag a mismatch or unverifiable cell as inconclusive. The development checker uses the exact archived records to exercise this distinction. Actual transport authentication, comparator ownership, fresh custody and review remain open.

## Exact commands and exits

The review freeze is `fe1148c4dc3d191473a3fbf71385b15ba8789f14`. The checker and first result were recorded at `64b13597eb6ad3161d968cac4bfdf71badd87df1`. The clean compile/replay commands below exited 0. The scorer's expected exit 1 and reviewer refusal exit 2 are preserved in `first.json`. Both reviewer runs matched bytes at SHA-256 `d31221137e8112cf4c188c494d855e8f72230ee94485cdf7fa5b77fe30229346`. An initial archive verification attempted to read a directory named `repeat`. The replay script outputs `replay`; using that name completed the check. The original crossed score hash is `781b927cd32744ed999b02434fa3fbf4d2eaf9e8b471e76f6301d0e0dcbc9909`. Use Rust/Cargo 1.95.0 and Python 3.12.4 on arm64 macOS. The review's raw command output is in `/private/tmp/agentcottage-crossed-review.VqKyWQ`.

```sh
set -eu
set -o pipefail
review="$PWD/docs/research/development/crossed-intake-audit"
scratch=$(mktemp -d)
mkdir "$scratch/frozen" "$scratch/crossed" "$scratch/reference"
git archive c82772c8773f22c1f02134ef208724ece9e3f347 -- docs/research | tar -xf - -C "$scratch/crossed"
git archive 4a54d16c42006f2ffdcbcfb36e419efa0b325f38 -- docs/research/r2 docs/research/PREREGISTRATION-V2.1.md \
  docs/research/evidence/v21 docs/research/evidence/v2/allowed-signers | tar -xf - -C "$scratch/frozen"
git -c gpg.ssh.allowedSignersFile="$scratch/frozen/docs/research/evidence/v2/allowed-signers" \
  verify-tag c5bff0b55be6e37261740082b231c78c7b152300
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$scratch/projection.py"
cd "$scratch/frozen"
shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS
RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
  timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml --release --locked --offline
binary="$PWD/docs/research/r2/target/release/agentcottage-research"
test "$(shasum -a 256 "$binary" | cut -d ' ' -f 1)" = 9f38fa7411c89aa6373467d1a1f4cf294e84a9168ed4c48b74ebc448a1d60b83
cd "$scratch/crossed"
study=docs/research/development/h1-crossed-integration
shasum -a 256 "$study/SHA256SUMS"
shasum -a 256 -c "$study/SHA256SUMS"
export CARGO_TARGET_DIR="$scratch/scorer"
for suite in r2 m2-rehearsal h3-feasibility; do
  manifest="docs/research/$suite/Cargo.toml"
  timeout 60 cargo test --locked --offline --manifest-path "$manifest"
  timeout 60 cargo clippy --locked --offline --manifest-path "$manifest" --all-targets -- -D warnings
  timeout 60 cargo fmt --check --all --manifest-path "$manifest"
done
timeout 60 cargo build --manifest-path docs/research/r2/Cargo.toml --locked --offline
scorer="$scratch/scorer/debug/agentcottage-research"
sh "$study/replay.sh" "$scratch/replay" "$scorer" "$binary" "$scratch/projection.py"
tar -xzf "$study/first.tar.gz" -C "$scratch/reference"
diff -qr "$scratch/reference" "$scratch/replay/first"
archive="$PWD/docs/research/development/h1-stream-ledger/first.tar.gz"
for run in first replay; do
  timeout 60 python3 -B "$review/audit.py" "$scratch/replay/$run" "$archive" "$scorer" \
    "$scratch/review-$run" > "$scratch/review-$run.json"
done
cmp "$scratch/review-first.json" "$scratch/review-replay.json"
cmp "$scratch/review-first.json" "$review/first.json"
```

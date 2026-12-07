# Cost of one addressed H1 proof batch

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) at `357cfa0` retains PR #35's
public workload, first-attachment loss, erased witness role and
comparators. The candidate prepared four case-specific coverage
statements through one local addressed Rust process. The snapshots
were already available as pinned local inputs. The process verified
each case, root, authority epoch, snapshot and eligible route scope
through the same single-case witness rules. It returned the four
statements in the requested order after validating the entire batch.
Each returned directory digest and statement matched the retained
single-root output for that case.

![Charged inquiry and preparation contacts in the public synthetic profile](h1-batch-contacts.png)

| Observed preparation on the public profile | Inquiry | Preparation | Total | Reduction versus 26 | Sources |
| --- | ---: | ---: | ---: | ---: | ---: |
| One shared batch | 17 | 1 | 18 | 30.8% | 12/12 |
| Shared batch and separate refresh | 17 | 2 | 19 | 26.9% | 12/12 |
| Prior single-root preparation and refresh | 17 | 5 | 22 | 15.4% | 12/12 |

The new bundle matches all 48 originating inquiry records between the
two profiles and with the historical run. The candidate's 12 subprocesses
used four proofs. Both frozen R2.1 arms were observed at the selected root.
Companion records retain the disclosed development fixture scope. The
first reached attachment at the selected root remains absent. Its second
route supplies the two witness signatures. Both new profiles have zero
source losses relative to schedule broadcast.

The preparation request ID incorporates the exact batch digest. Every
actual request is charged to the candidate. The selected root anchors
the physical ledger entry. The preparation transcript lists all four
beneficiary case statements. A second invocation records a distinct
refresh request and returns the same statement bytes. Re-signing the
ledger with the refresh removed leaves all 95 attempts visible in the
independent fixture transport inventory and suppresses the score. Empty
and duplicate batches, swapped readbacks and a changed batch under the
original pin each exit 2 with empty stdout. The report keeps all 48
assigned H2 fixture rows and none is unresolved in these controls.

The 30% threshold is met for one public crossed profile with one
addressed preparation call and pre-positioned synthetic readbacks. The
same profile fails on cost after a charged refresh. Both full H1 matrices
remain inconclusive with 98 primary profiles absent. Witness enrollment,
external proof issuance and acquisition, equivalent comparator access,
independent operation and untouched custody remain necessary for the
comparative study. Actual M2 and human H3 remain open. These invocations
incur no external charges.

## Reproduce

Use Rust and Cargo 1.95.0, Python 3.12.4, cryptography 48.0.0 and the
existing offline Matplotlib 3.10.8 cache. Run from a Git checkout with
the pinned history and tags. Supply `AGENTCOTTAGE_FROZEN_R21` to reuse
the historical release binary after digest verification. The replay
checks the binary and adapter itself as well. The [figure receipt](figure-evidence.json)
binds the PNG to the three exact archived scores.

```sh
set -eu
set -o pipefail
stage=docs/research/development/stage1-batch-preparation
prior=docs/research/development/stage1-proof-replay
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
baseline=4a54d16c42006f2ffdcbcfb36e419efa0b325f38
tag=c5bff0b55be6e37261740082b231c78c7b152300
test "$(git rev-parse "$tag^{}")" = "$baseline"
git show "$baseline:docs/research/evidence/v2/allowed-signers" > "$out/allowed-signers"
git -c "gpg.ssh.allowedSignersFile=$out/allowed-signers" verify-tag "$tag"
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
if [ -z "${AGENTCOTTAGE_FROZEN_R21:-}" ]; then
  mkdir "$out/frozen"
  git archive "$baseline" -- docs/research/r2 | tar -xf - -C "$out/frozen"
  (
    cd "$out/frozen"
    RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
      timeout 60 cargo build --offline --locked --release --manifest-path docs/research/r2/Cargo.toml
  )
fi
frozen=${AGENTCOTTAGE_FROZEN_R21:-"$out/frozen/docs/research/r2/target/release/agentcottage-research"}
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" \
  "$frozen" "$out/projection.py" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
timeout 20 uv run --offline --no-project --python 3.12 --with matplotlib==3.10.8 python -B \
  "$stage/render.py" "$stage/first.tar.gz" "$prior/first.tar.gz" "$out"
cmp "$stage/h1-batch-contacts.png" "$out/h1-batch-contacts.png"
cmp "$stage/figure-evidence.json" "$out/figure-evidence.json"
```

[First inputs and receipts](first.tar.gz) · [Score summary](summary.json) ·
[Verification log](verification.log) · [Test-first failure](red.log)

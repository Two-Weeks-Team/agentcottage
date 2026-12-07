# M2 signed request enforcement across start paths

Project-internal review of `5a2a4e7c2dd55adeadb7509e448021c6923f308b` against `eb3b7b0e65c5ef9b061bc54e6e0b38c841cf464e`. The [review criteria](PLAN.md) precede execution at `3371543a1ebbd8416a6a7c100573c7194616941a`. All 15 developer manifest entries verified. The manifest SHA-256 is `5b599c5e07719d92882b83e41c13a6db432b8c2c29a40ecb06d409cbb816e79e`. The unchanged archive passed 22 locked offline Rust tests, format and strict Clippy, each with exit 0. [Clean archive log](verification.log)

- The non-wire anchored issuance and application calls now deny a required-request anchor at their shared state transitions. The new developer fixture preserves the unused reservation, prepared receiver and target baseline. The ordinary legacy fixture and the enrolled CLI signed-request and recovery tests still pass.
- The separate signed-path fixture reproduced one local append, two replays on the same reopened receiver journal, observer-signed settlement and successor acceptance before revocation. It recovered the original start and handoff pair after revocation and verified the signed stale-epoch refusal. The simulated offline call leaves no recoverable start. The signed start binds the new executor request digest.
- The previous three deadline and attribution controls reproduced byte for byte. The signed refusal authenticates the preparation and revoked epoch. The exact offline transport disposition and its linkage to the individual executor request still need independent observed evidence. The four added scratch controls passed separately and together with the original suite, totaling 26 tests. [Combined log](combined.log) · [Canonical machine-readable outcomes](first.jsonl) · [Prior exact-denial finding](../m2-expiring-request/README.md)

The added tests use local role keys, journals and targets. The actual paired route, scoped actor enrollment, clock agreement, independent live read-back, single real effect and authenticated successor return remain open.

## Replay

From the independent worktree, use Rust and Cargo 1.95.0 with the adjacent author checkout. The following rebuild, both test suite invocations, format, strict Clippy, and byte comparisons exited 0. The scratch test source's original SHA-256 is `19eaae23e66791c8956d0dcd58a5d562e074680c22c33fbd4a4974e6d733e451`.

```sh
set -eu
root=$(pwd -P)
review=$root/docs/research/evidence/independent/m2-request-path-gate
prior=$root/docs/research/evidence/independent/m2-expiring-request
author=$(cd ../hypothesis-validation && pwd -P)
head=5a2a4e7c2dd55adeadb7509e448021c6923f308b
parent=eb3b7b0e65c5ef9b061bc54e6e0b38c841cf464e
scratch=$(mktemp -d)
manifest=docs/research/m2-rehearsal/Cargo.toml
source=docs/research/m2-rehearsal/src/tests.rs
test "$(git -C "$author" rev-parse "$head^")" = "$parent"
git -C "$author" diff --check "$parent" "$head"
git -C "$author" archive "$head" -- \
  docs/research/{GOAL.md,M2-PREFLIGHT.md,M2-REVOCATION-EVIDENCE.md,M2-RUN-ANCHOR.md,M2-WIRE-RECEIPTS.md,m2-rehearsal,development/m2-expiring-request} \
  > "$scratch/input.tar"
tar -xf "$scratch/input.tar" -C "$scratch"
cd "$scratch"
shasum -a 256 -c docs/research/development/m2-expiring-request/SHA256SUMS
timeout 55 cargo test --locked --offline --manifest-path "$manifest" --target-dir "$scratch/target"
timeout 40 cargo fmt --check --manifest-path "$manifest"
timeout 55 cargo clippy --locked --offline --all-targets --manifest-path "$manifest" \
  --target-dir "$scratch/target" -- -D warnings
printf '%s  %s\n' 19eaae23e66791c8956d0dcd58a5d562e074680c22c33fbd4a4974e6d733e451 "$source" | shasum -a 256 -c
printf '\n' >> "$source"
cat "$prior/deadline_probes.rs" "$review/required_sequence.rs" >> "$source"
timeout 48 cargo test --locked --offline --lib --manifest-path "$manifest" \
  --target-dir "$scratch/target" review_ -- --nocapture > "$scratch/focused.log" 2>&1
timeout 50 cargo test --locked --offline --manifest-path "$manifest" \
  --target-dir "$scratch/target" -- --nocapture > "$scratch/combined.log" 2>&1
for run in focused combined; do
  LC_ALL=C awk '/^\{"case":/' "$scratch/$run.log" | LC_ALL=C sort > "$scratch/$run.jsonl"
  rg -v '"request_required_sequence"' "$scratch/$run.jsonl" > "$scratch/$run.prior.jsonl"
  cmp "$scratch/$run.prior.jsonl" "$prior/first.jsonl"
  cmp "$scratch/$run.jsonl" "$review/first.jsonl"
done
```

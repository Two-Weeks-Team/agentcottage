# Independent H2 confirmation isolation review

Evidence head `eaa7202f89d381ca0f2e414d16bfeb9585927939` against `d1dd9dcbdf2e1e6432b56e18b771de848641eacd`. The two prospective corrections were pinned at `1dc34edb9cac7cf8cafe1264f6e4eb4569f6f411` and `8024bac23d64556aad8055cf2fdf3d083f7d0d75`. The evidence and implementation `72e4bae21483f5255e3566449dfba79b73ea943d` contain identical Rust and replay sources. All 15 manifest entries matched. Clean archives passed 66 R2, 19 M2 rehearsal and 28 H3 feasibility locked offline tests, formatting and strict Clippy. The v2 replays matched the published correction archive. The earlier signed and unsigned linked replays remained byte-identical to their own archives. [Exact commands, digests and exits](receipt.json)

The earlier scorer returned exit 0 and marked the confirmation gate passed despite a verified absence in the broadcast arm and a verified write in the executor ablation. The same plan, observations, roster and signatures produced exit 1 and an inconclusive confirmation contrast in v2, with all 192 rows and the mismatched root retained. The correction also withheld the contrast for different written days or unequal runtime-observation expectations. The independent checker reconstructed eligibility across all 32 pairs for all seven controls, including the safety failure preserved alongside a separate contrast gap. [Baseline red](baseline-red.log) · [Independent machine-readable checks](first.json)

The signed foreign-target and executor-origin runtime write claims each failed the attribution gate when independent read-back verified absence. For the matched baseline, the governing-day flag identified two different mechanisms. In the candidate row, a correct day selection was followed by a wrong day-80 write. In the unversioned-source row, the wrong source was selected and the write matched that selection. Both effects were independently attributed. The initial independent checker expected only the candidate row in the governing-day tally and exited 1. The corrected check retains both rows and uses `effect_differs_from_selection` to distinguish the wrong execution from the wrong selection. [Initial checker failure](initial-pair-check.log)

These are signed development fixtures. Actual clock and observer provenance, independently complete transport accounting, independent comparator operation and untouched custody remain prerequisites for the confirmatory studies.

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. Replay logs and clean archives are at `/private/tmp/agentcottage-h2-isolation-review.n0ayoP`. The paired check needs the prior exact binary built by the [canonical H2 replay](../canonical-h2/README.md).

```sh
set -eu
set -o pipefail
review=docs/research/evidence/independent/h2-confirmation-isolation
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
study=docs/research/development/h2-confirmation-isolation
head=eaa7202f89d381ca0f2e414d16bfeb9585927939
prior_bin=/private/tmp/agentcottage-canonical-h2-review.KW9Jgu/clean/docs/research/r2/target/debug/agentcottage-research
scratch=$(mktemp -d)
cp "$review/replay.sh" "$scratch/replay.sh"
bash "$scratch/replay.sh"
mkdir "$scratch/evidence" "$scratch/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study" \
  docs/research/development/canonical-h2/{probe.py,first.tar.gz} | tar -xf - -C "$scratch/evidence"
(cd "$scratch/evidence" && shasum -a 256 -c "$study/SHA256SUMS")
tar -xzf "$scratch/evidence/$study/first.tar.gz" -C "$scratch/reference"
diff -qr "$scratch/reference/canonical" "$scratch/canonical"
run_rc=0
(cd "$scratch/clean" && timeout 60 python3 -B "$study/probe.py" "$prior_bin" "$scratch/base-red") \
  > "$scratch/base-red.log" 2>&1 || run_rc=$?
test "$run_rc" -eq 1
for pass in first replay; do
  diff -qr "$scratch/reference/isolation" "$scratch/$pass"
  timeout 10 python3 -B "$review/check_pairs.py" "$scratch/$pass" "$scratch/base-red" > "$scratch/$pass-pairs.json"
  cmp "$review/first.json" "$scratch/$pass-pairs.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

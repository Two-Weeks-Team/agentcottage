# Terminal case binding in the preloaded H1 capture

Review correction · 2026-12-08

The coordinator's review at `3c0a706c86a5f8a45658027017f572254b8750e2`
identified a join between the policy row and the broker wrapper that
omitted the terminal case ID. This is observable on a prepaid
zero-dispatch session, where the route list is empty. Replay that
public case with the terminal case ID from another assigned root.
Recompute the raw broker cell and every proof-use reference and pin
the submitted files again. The original binary emits the same 18/26
cost report for the substituted terminal.

The corrected implementation `c11262a849447316a349c7a9bf45a5b44b857a21`
requires the terminal case ID to equal the assigned root. The
preloaded fixture uses that root as its case alias. A capture format
with separate root and case IDs needs an independently pinned
assignment mapping. The new check applies before proof use or
budget scoring, including when zero routes were contacted.

The valid zero-dispatch control still reports 18/26. The corrected
command refuses the substituted case with exit 2 and empty stdout.
The prior H1 and H2 replay archives reproduce byte for byte. This
correction concerns the admission of public fixture records. The
independent authenticated capture and sealed comparison remain
separate acceptance gates. [Case binding captures](case-binding-first.tar.gz) ·
[Verification transcript](case-binding-verification.log)

## Reproduce

Run from a repository with both commits and use the same Rust and
Cargo 1.95.0 and Python 3.12.4 as the first replay.

```sh
study=docs/research/development/h1-capture-admission
shasum -a 256 -c "$study/SHA256SUMS"
probe="$PWD/$study/check_case_binding.py"
out=$(mktemp -d)
mkdir "$out/original" "$out/fixed"
git archive 3c0a706c86a5f8a45658027017f572254b8750e2 | tar -xf - -C "$out/original"
git archive c11262a849447316a349c7a9bf45a5b44b857a21 | tar -xf - -C "$out/fixed"
manifest=docs/research/r2/Cargo.toml
bin=docs/research/r2/target/debug/agentcottage-research
(
  cd "$out/original"
  timeout 60 cargo build --offline --locked --manifest-path "$manifest"
  timeout 60 python3 -B "$probe" "$bin" "$out/before" --expect-original-acceptance
)
(
  cd "$out/fixed"
  timeout 60 cargo build --offline --locked --manifest-path "$manifest"
  timeout 60 python3 -B "$probe" "$bin" "$out/after"
)
```

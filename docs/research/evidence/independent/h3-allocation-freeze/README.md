# Independent H3 allocation and freeze review

This project-internal development review used the disclosed H3 crate at `aee851c8e3a3714a056a48d5325200a960f596fc`. The crate tree is `f8302431b3fece456e556f51b4af8511df66f835`. The [plan and literal oracle](PLAN.md) were pinned at `6716030c13598da2259ada0fd08365058a870a6c` and the [synthetic preallocation pins](frozen-pins.json) at `cd859ac940483f1868125180ad88eff8453d8134`. The existing 31 locked offline Rust tests passed. Two clean locked release builds had identical SHA-256 `c438bb831d89e9554c568cd6062006c186504084e881088d3fd90717182b28d9`. [First build and tests](compiled.log) · [Second build](rebuilt.log)

Across 36 `allocate` invocations, all six supplied operator orders in every block gave the same frozen operator-to-arm mapping while retaining the supplied order in stdout. The oracle rejects the first draw byte for block 5 and accepts byte 204 at counter 1. The separate command checks cover seven dispositions. No observation was submitted. [Machine-readable result](first.json) · [First input and exact CLI trace archive](first.tar.gz)

| Synthetic control | Actual CLI | Separate checks against the supplied frozen pins |
| --- | --- | --- |
| Complete agreed plan | Exit 0 with 6 blocks and 18 episodes | Roster and seed both match. The six-block minimum is met. |
| Separately pinned five-block structure | Exit 0 with 5 blocks and 15 episodes | Roster differs. The CLI still reports the six-block minimum, which is unmet. |
| Renamed block with recomputed arms | Exit 0 | Roster differs and seed matches. |
| Recomputed reverse-seed plan | Exit 0 | Roster matches and seed differs. |
| Incorrect arm, incorrect seed pin, or incorrect plan pin | Each exits 2 with empty stdout | All three refusals are retained. |

`verify-plan` checks the structure and file bytes supplied to it. It reports `feasibility_assignment_structure` and leaves authorization and the operative cohort freeze to the existing independent records. A valid standalone plan can represent a different population or a different randomization. The modeled separate roster and seed check detects those differences under fixed trusted pins. This projection illustrates how to verify the existing [H3 chronology and holdings](../../../H3-FEASIBILITY-INPUT.md#custody-and-commands). An actual coordinator must still establish the approved commitments and their order, consent and distinct roles, matching and measurement scope, and the final assignment commitment before episodes open. This review leaves the real six-triple pilot, pilot-calibrated coverage, joint power and confirmatory freeze open.

## Exact commands

Run from the independent validation worktree with Rust/Cargo 1.95.0 and Python 3.12.4. Both replay wrappers and the comparisons exited 0. Both summaries, fixture sets and normalized per-command traces matched byte for byte. `argv` records `$fixtures/` and `PINNED-BINARY` for temporary paths. Each trace records both streams and its actual CLI exit. The output SHA-256 is `1e22bd85f0942f294355294085c583a618d82b96a975170fc5583370594b8583`.

```sh
set -eu
review=docs/research/evidence/independent/h3-allocation-freeze
scratch=$(mktemp -d)
head=aee851c8e3a3714a056a48d5325200a960f596fc
git -C ../hypothesis-validation archive "$head" -- docs/research/h3-feasibility > "$scratch/exact.tar"
for build in first-build second-build; do
  mkdir "$scratch/$build"
  tar -xf "$scratch/exact.tar" -C "$scratch/$build"
  manifest="$scratch/$build/docs/research/h3-feasibility/Cargo.toml"
  timeout 85 cargo build --locked --offline --release --manifest-path "$manifest" --target-dir "$scratch/$build/target"
done
manifest="$scratch/first-build/docs/research/h3-feasibility/Cargo.toml"
timeout 85 cargo test --locked --offline --manifest-path "$manifest" --target-dir "$scratch/first-build/target"
bin="$scratch/first-build/target/release/agentcottage-h3-feasibility"
cmp "$bin" "$scratch/second-build/target/release/agentcottage-h3-feasibility"
for run in first repeat; do
  python3 -B "$review/replay.py" prepare "$scratch/fixtures-$run"
  cmp "$scratch/fixtures-$run/frozen-pins.json" "$review/frozen-pins.json"
  timeout 35 python3 -B "$review/replay.py" replay "$bin" "$scratch/fixtures-$run" "$scratch/$run" > "$scratch/$run.json"
  cmp "$scratch/$run.json" "$review/first.json"
done
diff -qr "$scratch/first" "$scratch/repeat"
shasum -a 256 -c "$review/SHA256SUMS"
```

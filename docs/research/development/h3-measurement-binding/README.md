# H3 measurement provenance development check

The fixed synthetic preflight reconciles submitted active-time and cost rows with a separately pinned fixture capture. An exact observed zero requires a closed empty ledger. An open empty ledger has a zero observed subtotal and retains its missing-cost ceiling. An absent ledger retains the assignment ceiling. The fixture's independently supplied pins model who controls input custody. The Python check uses no authentic source captures, human episodes or payment records. It is separate from the Rust H3 feasibility intake, which still checks structure and computes the study summaries. [Frozen plan](PLAN.md) · [Fixture and pins](fixture.json) · [Pins](pins.json) · [Literal oracle](oracle.json)

| Synthetic control | Disposition |
| --- | --- |
| Complete time capture | Staffed active range 40,000–40,000 ms includes the recovery row and excludes passive wait. |
| Incomplete clock and incomplete ledger | History-matched active range 60,000–75,000 ms. Staffed cost range 40–60 minor units. |
| Closed empty ledger | History-matched cost range 0–0. Changing the scope to open with a captured 15-unit ceiling gives a range of 0–15. |
| Both records absent | The unmeasured current-context episode keeps both assigned slots and the full 0–90,000 ms and 0–100 minor-unit ranges. |
| Records disagree or authority is missing | Removing recovery, substituting elapsed time, erasing missing-cost uncertainty, projecting zero without capture, omitting a captured zero, or repinning a wrong recorder, episode, estimated row or unusable ceiling withholds the affected endpoint. All six slots and the other endpoints remain visible. |
| Bundle binding failure | Wrong pins, a different assignment, a recorder who is an assigned operator, and unknown episode or endpoint keys reject the bundle before reconciliation. |

The 18 replay rows contain three reconciled fixture bundles, nine with specified endpoints withheld and six reasoned bundle rejections. Those are agreement checks against the oracle. The fixture deliberately has one block and carries no conclusion about staffing, quality, safety, or cost savings. An operator label or independently pinned capture still requires authorization, correct source ownership and coverage in a real study. The approved six-triple pilot with complete collection and blinded evaluation, pilot-calibrated coverage, joint power and the preregistered confirmation remain open. [Machine-readable replay](evidence/first.json)

## Reproduce

- Fixture and literal oracle freeze `434f4fa3dafac9d6418eee2c28896e3fb3e40b17`.
- Frozen tests and first failing run `ba02106972256d63cb5259e815a271fce0c1d4a7`. All 18 tests failed as expected, exit 1. [Red log](evidence/red.log)
- First passing implementation `e971e1d8f0fcf16433cc111114f1f09e124bf1fb`. All 18 tests passed, exit 0. [Green log](evidence/green.log)
- Refactored exact candidate `9f53321c84a15bd7f524d10a425acf0c5c27ce6f`. All 18 tests passed, the first JSON replay matched byte for byte, the existing Rust suite passed all 11 locked offline tests, and all 97 manuscript checksums verified. Re-extracting the red head reproduced the original 18 failures. [Refactor log](evidence/refactor.log) · [Exact archive commands and exits](evidence/archive.log) · [SHA-256 manifest](SHA256SUMS)

From the repository root, extract each exact head with `git archive <head> | tar -xf - -C <scratch-tree>` and run the commands inside the archive. The replay SHA-256 is `8816338ecba46a1b26440a37b111fba105d59e872cf23af486d57a29d3139c63`.

```sh
p=docs/research/development/h3-measurement-binding
PYTHONDONTWRITEBYTECODE=1 python3 "$p/test_audit.py"
PYTHONDONTWRITEBYTECODE=1 python3 "$p/replay.py" > replay.json
cmp "$p/evidence/first.json" replay.json
CARGO_TARGET_DIR=/path/to/disposable/target cargo test --locked --offline \
  --manifest-path docs/research/h3-feasibility/Cargo.toml
```

# H3 feasibility enrollment and scope rehearsal

The exact disclosed plan remains six matched triples, 18 assigned episodes and 36 planned slots. The existing locked release reports that structure. This separate development audit checks that two modeled, signed authority records cover the same plan, participants, roles, common history and finite operating envelope. Its subject tokens are synthetic. Two different aliases can map to a single token under the same pinned linkage. A different linkage namespace withholds review, and an independently recorded withdrawal stays visible when the separate scope attestation fails linkage. [Frozen design and release pins](PLAN.md) · [Subject linkage and withdrawal controls](SUBJECT-BINDING-FOLLOWUP.md)

| Example | Modeled outcome |
| --- | --- |
| Complete synthetic records | Qualified fixture, with 36 assigned slots. |
| Missing consent, wrong qualification, expired interval, known withdrawal or omitted withdrawal status | Withheld, with 36 assigned slots. |
| Duplicate operator subject, evaluator sharing the coordinator subject, or measurement steward sharing an operator subject | Withheld, with 36 assigned slots. |
| History mismatch, narrowed work window, exhausted envelope, late commitment or separate confirmation phase | Withheld, with 36 assigned slots. |
| Absent independent cost evidence reference or malformed signature | Withheld, with 36 assigned slots. |
| Foreign scope linkage and an independently recorded withdrawal | Both findings stay visible, with 36 assigned slots. |

The fixture caps sum to 10,800,000 active milliseconds and 36,000 currency minor units across all assigned episodes. These figures are simulated caps for the exact assignment. Study limits require actual authorization and available time, cost and qualification evidence held by the approved people. The four suites cover 29 controls across four test methods. The initial structure-only Red failed 15 subcases. The follow-up Red failed four controls before the shared subject linkage and withdrawal disposition were checked. The project-internal review found that missing qualification could suppress an otherwise authenticated withdrawal. A separate Red failed three subcases. The corrected replay preserves withdrawal with missing qualification or a missing validity bound and withholds the withdrawal finding for a mismatched operator or a bad signature. Each still withholds the modeled start. The second review found a separate enrollment defect where a signed negative withdrawal time admitted the modeled fixture. The clock-domain Red failed that control. The corrected replay withholds a negative or Boolean value, retains the epoch-zero withdrawal and excludes a withdrawal at the exact end of the modeled half-open interval. All earlier dispositions and their receipt sets remain byte-identical. The first receipt set and the links-and-withdrawal revision retain their own exact signatures and hashes. [First machine report](first.json) · [First receipt set](receipts.json) · [Revised first-set receipts](bound-receipts.json) · [Additional report](binding.json) · [Additional receipts](binding-receipts.json) · [First Red](red.log) · [Linkage Red](binding-red.log) · [Review finding](../../evidence/independent/h3-pilot-admission-review/INITIAL-REVIEW-RESPONSE.json) · [Withdrawal contract](WITHDRAWAL-FOLLOWUP.md) · [Withdrawal Red](withdrawal-red.log) · [Withdrawal report](withdrawal.json) · [Withdrawal receipts](withdrawal-receipts.json) · [Clock-domain finding](../../evidence/independent/h3-pilot-admission-review/WITHDRAWAL-REVIEW-RESPONSE.json) · [Clock-domain contract](TIMESTAMP-FOLLOWUP.md) · [Clock-domain Red](timestamp-red.log) · [Clock-domain report](timestamp.json) · [Clock-domain receipts](timestamp-receipts.json)

Two clean locked release builds produced the same bytes and the previously reviewed binary SHA-256. All 31 Rust tests passed. The same release refused both measured-analysis entry points on the already disclosed development observation, each with exit 2 and empty stdout. This preflight verifies no real role, sample, enrollment, authority, clock or case outcome and adds zero empirical episodes or pilot starts. Actual pilot consent, verified identities and permissions, comparable work and history, independent observation and evaluation, cost scope, and the preregistered pilot-calibrated coverage and power work remain due. The 06:55 UTC operating recheck found zero new usable references in the consulted local records. [Original exact verification](verification.log) · [Withdrawal replay](final-verification.log) · [Clock-domain replay and CLI refusals](timestamp-verification.log) · [Operating transfer](OPERATING-TRANSFER.md) · [Operating reference recheck](../../evidence/independent/h3-pilot-admission-review/OPERATING-RECHECK-RESPONSE.json)

![Seven synthetic H3 eligibility controls and their retained assigned-slot denominators](pilot-admission.png)

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. The renderer uses Matplotlib 3.10.8 and DejaVu Sans. [Exact inputs and build provenance](pins.json)

```sh
set -eu
lane=docs/research/development/h3-pilot-admission
crate=docs/research/h3-feasibility
source=aee851c8e3a3714a056a48d5325200a960f596fc
head=6a31b3fc01594c9e04923b33240d5a185a34eab4
scratch=$(mktemp -d)
mkdir "$scratch/source" "$scratch/exact"
git archive "$source" -- "$crate" > "$scratch/source.tar"
tar -xf "$scratch/source.tar" -C "$scratch/source"
git cat-file blob cae77dbbce9d6ae8cb92c32c3ec32f59cec968a7:docs/research/development/h3-blinded-review/first.tar.gz > "$scratch/fixture.tar.gz"
printf 'a04af95da3b7a0918a8a3363e1e9894fd4e86afe4c95a4983fe389f2d7bd2ae3  %s\n' "$scratch/fixture.tar.gz" | shasum -a 256 -c
tar -xOzf "$scratch/fixture.tar.gz" plan.json > "$scratch/plan.json"
timeout 85 cargo build --locked --offline --release --manifest-path "$scratch/source/$crate/Cargo.toml" --target-dir "$scratch/target"
git archive "$head" -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch/exact"
cd "$scratch/exact/$lane"
binary="$scratch/target/release/agentcottage-h3-feasibility"
H3_DISCLOSED_RELEASE="$binary" H3_DISCLOSED_PLAN="$scratch/plan.json" timeout 15 python3 -B -m unittest -v test_admit
timeout 20 python3 -B replay.py "$binary" "$scratch/plan.json" --receipts "$scratch/receipts.json" > "$scratch/first.json"
timeout 20 python3 -B replay.py "$binary" "$scratch/plan.json" --binding --receipts "$scratch/binding-receipts.json" > "$scratch/binding.json"
timeout 20 python3 -B replay.py "$binary" "$scratch/plan.json" --withdrawal --receipts "$scratch/withdrawal-receipts.json" > "$scratch/withdrawal.json"
timeout 20 python3 -B replay.py "$binary" "$scratch/plan.json" --timestamp --receipts "$scratch/timestamp-receipts.json" > "$scratch/timestamp.json"
cmp "$scratch/first.json" first.json
cmp "$scratch/binding.json" binding.json
cmp "$scratch/receipts.json" bound-receipts.json
cmp "$scratch/binding-receipts.json" binding-receipts.json
cmp "$scratch/withdrawal.json" withdrawal.json
cmp "$scratch/withdrawal-receipts.json" withdrawal-receipts.json
cmp "$scratch/timestamp.json" timestamp.json
cmp "$scratch/timestamp-receipts.json" timestamp-receipts.json
timeout 45 python3 -B render.py "$scratch/first.json" "$scratch/binding.json" "$scratch/figure.png"
cmp "$scratch/figure.png" pilot-admission.png
```

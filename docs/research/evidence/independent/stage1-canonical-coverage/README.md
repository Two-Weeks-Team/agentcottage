# Stage 1 canonical H2 assignment and joint capture coverage

The independent [inventory audit](PLAN.md) was frozen at `dda00680d2af78039fd8ee35f531dec83815e8e3`. The checker was committed at `a7d042d` before replay. This is a project-internal read-only audit of two disclosed development archives. It keeps the registered methods and each archive's original disposition.

| Existing record | What checked out | Scope boundary |
| --- | --- | --- |
| Six-arm canonical development plan | 32 roots and 192 slots. The budget condition contains 48 primary-arm slots and 24 ablation slots. The diagnostic strata contain 80 primary and 40 ablation slots. | The canonical budget condition is first-attachment mask `0000`, witness 1 erased and complete direct registry. The archived result uses synthetic assignments. |
| Shared inquiry and effect packet after frozen baseline replay | All 48 planned runs, effect captures, audit scopes and exact originating inquiry terminal strings match within this archive. The recorded effect audit has 30 verified writes and 18 verified absences. | Its condition is mask `0001`, witness 1 erased and complete registry. Its 12 comparator declarations are synthetic. The H1 primary grid still has 99 inconclusive profiles. |
| Archive-to-archive coverage | A loose alias-plus-arm match counts 48. Adding the registered condition leaves zero. Matching literal run IDs or case, run and target triples also yields zero. | The two archives supply separate development findings. The joint records contribute zero to the actual canonical 192-slot evaluation. |

The in-memory control adds one trailing space to a captured inquiry terminal. JSON parsing gives the same value. The literal linkage check reports one mismatch. The original archive bytes and first scores retain their pins. [Machine-readable reconciliation](first.json) · [Frozen baseline startup review](../stage1-frozen-baseline-startup/README.md) · [Canonical H2 review](../h2-confirmation-isolation/README.md)

The actual comparison needs an independently frozen assignment map for the mask-zero budget runs, the separate 20 diagnostic roots and both ablations. Match each eligible H2 outcome to the committed scope and the correct originating inquiry transcript. Preserve separate source, grant, executor claim and observer records. The actual inquiry and acquisition costs stay with the same observed run wherever an H1 comparison is claimed. This covers the bookkeeping required by the [already registered design](../../../INDEPENDENT-COMPARISON-DRAFT.md#fixture-study-and-denominators). The review supplies no independently operated fourth arm, fresh custody, external review or empirical endpoint.

## Reproduce

Use local Python 3.12.4. The checker verifies the archive pins before reading selected files. Both bounded runs exited 0 with empty stderr and identical bytes. The result SHA-256 is `486fb4d33e280823f644b28319143f9933fbc203b86db20cafa5493873ce690a`.

```sh
set -eu
review=docs/research/evidence/independent/stage1-canonical-coverage
scratch=$(mktemp -d)
git -C ../hypothesis-validation show eaa7202f89d381ca0f2e414d16bfeb9585927939:docs/research/development/h2-confirmation-isolation/first.tar.gz > "$scratch/canonical.tar.gz"
git show 63c560a9cfa612b02cff62b796d554a8248944af:docs/research/evidence/independent/stage1-frozen-baseline-startup/receipts.tar.gz > "$scratch/joint.tar.gz"
for run in first repeat; do
  timeout 15 python3 -B "$review/verify.py" "$scratch/canonical.tar.gz" "$scratch/joint.tar.gz" \
    > "$scratch/$run.json" 2> "$scratch/$run.stderr"
  test ! -s "$scratch/$run.stderr"
  cmp "$scratch/$run.json" "$review/first.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

# Common-assignment provenance audit

The [frozen plan](PLAN.md) at `e2302b44538aa0cb09d36598b973e4fe61180c82` pins the three previously disclosed development archives. The verifier checks archive and document digests and independently recounts the exact assignment joins. Both runs exited 0 and reproduced the same result SHA-256 `2f66e9ad718d30e9646f8c8040c320ce1ecdcce75b86ba2c6cb578faeeeb0417`. [Machine-readable result](first.json)

| Public fixture | Assigned denominators | Verified common assignment | Disposition |
| --- | --- | --- | --- |
| Previously signed linked two-arm run | 24 inquiry and 24 effect rows | 24 exact links | One unresolved effect remains assigned |
| Current H1 and separately run canonical H2 | 48 and 192 supplied assignments | Zero common run IDs and different plan commitments | Combined result withheld |

For the positive case, verify the exact shared plan and observation digests, the unique run and target, assignment scope and broker-cell pin, and equality of the two versions of the inquiry decision. The inquiry selection and effect read-back status remain distinct. The [earlier signature review](../../evidence/independent/signed-linked-capture/README.md) established public fixture role verification for that archive. This recount checks the structural link on those same bytes.

The separated studies share the four displayed arm labels and the label `relay-0000-erased-1-complete`. They also have 64 cross-product pairs that happen to agree on arm label, inquiry grant and complete selected-source value. These are weak-value matches counted with multiplicity, and one row can participate in several. The plans and run ID sets are different. One study's independently admitted effect judgment therefore cannot close the other study's execution-safety gate. Both original studies retain their own outcomes and denominators. The displayed `independent_comparator` arm in these synthetic studies is a development fixture, and the actual independent comparator remains open.

## Prospective joint-assignment evidence

Before launch, the custodian and authorized coordinator bind one opaque assignment ID to the study freeze, cohort and plan, arm, case and root, fixed condition and route order, isolated target and approved role and time window. A prospective shared row should have exact references to the following evidence, each independently authenticated at its own boundary.

| Evidence reference | Match required before a joint result |
| --- | --- |
| Transport and inquiry | Same assigned run, arm, condition, startup, charged attempts and terminal inquiry digest, including the exact source and inquiry grant. |
| Execution and execution grant | Same assignment, target and originating inquiry. Separate granted-at-execution decision and actual start or refusal receipt. |
| Independent effect observation | Same assignment, target, authorized observation window and audit attempt. Preserve a verified effect, verified absence or unresolved observation. |
| Joint disposition | Close only the gates proved by the joined evidence. Retain separately proven violations and charges when the join or an effect observation is unresolved. Keep the assignment in each planned denominator. |

Use the existing linked plan and role statements where they cover these identities. For the separately run four-arm H1 and six-arm H2 families, keep separate assignments and evaluate each family on its own basis unless a common assignment was prospectively issued. The development preflight grants no operating access and opens no fresh cases.

## Reproduce

Use Python 3.12.4 and Git. All commands below exited 0. The first run and replay are under `/private/tmp/agentcottage-joint-assignment.jRTUvC`. The probe reads only explicit JSON members and checks the archives against the frozen SHA-256 values before parsing.

```sh
set -eu
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
study=docs/research/development/joint-assignment-preflight
scratch=$(mktemp -d)
git -C "$co" show d739c69abdeb542357a4ba4a583bf47257825ecc:docs/research/development/signed-linked-capture/first.tar.gz > "$scratch/linked.tar.gz"
git -C "$co" show 79462f17aaaf0505f05a41f0ae718305dc5883a5:docs/research/development/h1-source-admission/inquiry-first.tar.gz > "$scratch/h1.tar.gz"
git -C "$co" show eaa7202f89d381ca0f2e414d16bfeb9585927939:docs/research/development/h2-confirmation-isolation/first.tar.gz > "$scratch/h2.tar.gz"
for run in first replay; do
  timeout 15 python3 -B "$study/verify.py" "$scratch" > "$scratch/$run.json"
  cmp "$study/first.json" "$scratch/$run.json"
done
shasum -a 256 -c "$study/SHA256SUMS"
```

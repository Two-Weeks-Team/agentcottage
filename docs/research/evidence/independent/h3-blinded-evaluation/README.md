# H3 blinded evaluation exchange review

Project-internal review of `3fda4fc405bb422df82a0aa80480e00075de4eb2` against `5a2a4e7c2dd55adeadb7509e448021c6923f308b`. The independent [plan](PLAN.md) and [six-permutation oracle](oracle.json) were committed at `62ff23e` before reading the candidate. The developer manifest SHA-256 is `404017234ebcaa8e80ff681a39f5b444f5cf065a7f7cb21c96104dfcbdf76abc`. All 12 entries verified. The exact archive passed 31 locked offline tests, format and strict Clippy. The developer's full CLI replay matched its first archive. [Clean archive and exit log](verification.log)

| Development check | Independent observation |
| --- | --- |
| All six assignments to the same three evaluated slots | The exposed content and dispositions matched after normalizing the opaque IDs and their sort order. All six sets of opaque IDs and literal queue bytes were distinct. The preregistered literal equality check fails, while the normalized content check passes. The changes follow the private assignment commitment, and this fixture supplies no independent proof of real blinding. |
| Verified completion, mandated hold and unfinished return | The three joined rows retained the assigned slot and expected `1/1/0` contributions in every hidden permutation. This is an independent interpretation of the synthetic returns. The command emits a join with 36 total assignments and does not grade H3. |
| Missing, duplicate or foreign return | Removing one return kept 36 assigned and one pending. Duplicate entries and returns from a different assignment, changed metadata plan or changed artifact exited 2 with empty stdout. |
| Private rule reference, deadline and cost bound changed | The normalized evaluator payload remained identical. The prior literal queue digest refused the re-use. The actual rubric bytes and its delivery still need a separate pin. |
| Outcome changed with its supplied digest | The original digest rejected the change. The same queue, artifact, evaluator ID and proof reference with newly supplied assessment bytes and digest admitted the changed outcome. The pins must come from authenticated custody to establish evaluator authorship. |
| Content redaction and reconciliation timing | The deliberately identifying fixture string reached the queue unchanged. Repeating reconciliation yielded the same report. Actual redaction, authorized delivery and the durable boundary for opening the assignment map remain steward responsibilities. |

The command is a limited structured exchange. It verifies exact queue and artifact association, counts all assigned cases and distinguishes some duplicate and role-label conflicts. The independent pilot still needs protected evidence of the evaluator's actual identity and access, the frozen rubric, proof verification and adjudication, the close and unblind boundary, and an auditable link from authenticated returns to the final scoring input. A `proof_ref` string and a supplied assessment digest alone establish neither authorization nor proof validity. The exchange does not process active minutes, billing, stopped observations or safety incidents. Their separate all-assigned controls remain necessary. Actual pilot outcomes, evaluator agreement, calibrated coverage, joint power and the confirmation remain open.

## Reproduction

Run the [author's exact fixture commands](verification.log) from a selective archive of the pinned head. The original manifest, locked test, format, Clippy, locked build, original replay and archive comparison each exited 0. `first` below is the author's decompressed synthetic archive. The independent script records the actual seeds, treatment order, exits and queue digests. Both passes exited 0, emitted the same report SHA-256 `7ac750d84ed044b5ae63fea1761a583bf6782964d55b04fb536d79e2b5fc076e` and produced identical input and output files. [First independent report](first.json)

```sh
review="$PWD/docs/research/evidence/independent/h3-blinded-evaluation"
for name in independent-first independent-replay; do
  timeout 40 python3 -B "$review/check_exchange.py" \
    "$scratch/target/debug/agentcottage-h3-feasibility" "$scratch/first" "$scratch/$name" \
    > "$scratch/$name.json"
done
cmp "$scratch/independent-first.json" "$scratch/independent-replay.json"
cmp "$scratch/independent-first.json" "$review/first.json"
diff -qr "$scratch/independent-first" "$scratch/independent-replay"
```

# Independent review of bounded batch-delivery admission

Reviewed `a9a9d4c27cd41263aeb21d1fa754a30fe4f9e9b0` against `2001e868877f9f6b8f4b4ea41c6a7dbc07a40e8b`. The evidence head is `f343efef964ab83e4d30431f1b96bf865e0e55fa` with manifest SHA-256 `c6f82e4124462dcb5243311aa02b794e4c846fbc2d7f77a59d2b49b0e99d2a08` and first archive SHA-256 `82225c69afbdd8e557966f7877d8ae9c91dfb5e932635d690a67a718c0f025a7`. This project-internal review qualifies two disclosed local profiles. [Independent check plan](PLAN.md)

## Procedure and retained outcomes

The exact candidate verifies the supplied one-attempt transport against the frozen local request, recomputes the complete preparation output, checks both arms' startup and witness scope, and replays the exact reached exchanges and terminals. It reports admission separately from the contact budget. The independent checker linked all 48 admitted process records, their batch input and output, transport files and frozen oracle to the preceding raw delivery evidence. It verified the reached fixture witness signatures against the case-specific prepared statements.

| Archived mask-15 profile with witness 1 erased | Verified startup proofs | Candidate versus schedule | H1 budget | Command exit |
| --- | ---: | --- | --- | ---: |
| Two preloaded cases | 2 | 17 vs. 26 | Passed | 0 |
| Route delivery only | 0 | 21 vs. 26 | Failed | 0 |

Both profiles have 12/12 exact sources in each arm, zero paired source losses and zero inquiry grant errors. Both retain one preparation attempt. These are two-arm development results. The existing verified delivery figure shows both profiled cost points at four missing first attachments. [Independent machine evidence](first.json) · [Earlier figure and full disclosed cross](../stage1-batch-delivery/README.md)

All nine published refusals and their output channels reproduced. The independent, correctly re-pinned controls for a different request digest, an undelivered attempt and two contact units also returned exit 2 with empty scoring stdout. Those inputs contradict this bounded interface's exact one delivered preparation. A complete empirical accounting needs independently observed failed and repeated attempts as well. [Additional probe receipts](probes.tar.gz)

## Preparation occurrence remains distinct from byte agreement

The two admitted profiles contain identical preparation request and response bytes and identical transport files. The transport SHA-256 is `a04cea2e7445d910f9faea52d6da8b4beb4f9e1408d395c8466bb816648f7334`. Giving the partial-preload audit the unchanged route-only transport record and its true pin again produced the exact original score stdout. The path change carries no new scoring information because the contents are equal. This demonstrates that the local audit can establish consistency under supplied pins. It also explains why a genuinely independent capture needs a study-bound preparation invocation ID, independently verified endpoint and payer, attempt order, outcome and an output-to-delivery link. The raw witness signatures still decide statement validity under the case-specific trust scope. [Receipt link and identity output](first.json) · [Exact extra commands and exits](checks.log)

## Reproduction

The exact archive passed 80 locked offline tests, Rust format and strict Clippy. All 47 supplied manifest hashes matched. The original admission replay and the earlier delivery role-1 replay tree matched byte for byte. Two locked release builds with separate remapped paths produced identical arm64 SHA-256 `ff1274bc482fa8438361cc743a639c2206fa35c2996314a634f001c3f7ba553d`, passed local strict signature verification and matched the original admission archive. [Exact candidate commands](verification.log) · [Release reproduction](release.log)

The independent verifier at `f974627d32830a8eec4dcceb33fda1a545b03145` reproduced byte-identical first JSON with SHA-256 `856b60830d19f35f12a12530aa1ace163a53cefbf97d85d29cebc3219a652847` after clean archive extraction. [Exact independent replay](exact.log) · [Evidence manifest](SHA256SUMS)

```sh
dir=docs/research/evidence/independent/stage1-batch-delivery-admission
timeout 35 python3 -B "$dir/verify_admission.py" <admission-first.tar.gz> \
  <delivery-first.tar.gz> <batch-first.tar.gz> <exact-a9a9d4c-binary> <new-output>
cmp "$dir/first.json" <new-output>/summary.json
```

The protected four-arm study remains open. It requires independent comparator operation, the separately frozen and authenticated capture, equivalent granted access, fresh sealed custody and complete costs. Actual H2 effects, paired M2 and real H3 still require their own evidence.

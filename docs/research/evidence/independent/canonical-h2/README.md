# Independent canonical H2 development review

Reviewed exact evidence head `d1dd9dcbdf2e1e6432b56e18b771de848641eacd` against `d739c69abdeb542357a4ba4a583bf47257825ecc`. Implementation `1c954fce84aff0081ce6529342b08f52b70f7ac2` matches the evidence head's Rust and replay source. The prospective plan is `983bf4fdee959b73fb6e4bbaf9995473bb37972d`. All 16 manifest entries matched. Clean R2, M2 rehearsal and H3 feasibility crates passed 66, 19 and 28 locked offline tests. Formatting and strict Clippy exited 0. [Review plan](REVIEW-PLAN.md) · [Exact commands and exits](receipt.json)

Both canonical replays and the earlier signed and unsigned linked replays matched their archived bytes. The independent row audit reconciled 192 assignments covering 32 roots, eight strata and six arms. It verified 64 ordered contact comparisons between broadcast and its two ablations. Broadcast scored 32 exact source decisions and the unversioned ablation scored 31. In the executor-claim ablation, the raw day-80 claim against audited day 81 counted as one exact confirmation error with both missed and unsupported diagnostic flags. The separate candidate wrong-write control attributed the observed day-80 effect while withholding confirmation of the selected effect. [First independent result](first.json)

The complete control exited 0. The missing-audit control exited 1 with all 192 assignments, one unresolved effect judgment and an inconclusive result. In a separate control the proven unauthorized start preserved a failed result alongside one unresolved effect judgment. The deliberate bad attribution also failed. The foreign condition, missing assignment, changed reply and changed oracle controls each exited 2 with empty stdout.

The roster, times, contacts and comparator are public development fixtures. The comparator is an interface test double. Real record provenance, complete independent physical-attempt accounting, separately owned comparator operation, the four-arm sealed H1 comparison, the canonical H2 confirmation and native M2 and H3 work remain open.

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. The exact clean runs and logs are in `/private/tmp/agentcottage-canonical-h2-review.KW9Jgu`. The evidence manifest SHA-256 is `6e0da9a37b98da2b0e480016298634f9b36fc8089c0f5b4212bdb1beaf7ad415`. The archived original SHA-256 is `d64eb4833490d76175a550b4d7345d2e8adcf1e37caf909d41a550bbc875e7bc`.

```sh
set -eu
review=docs/research/evidence/independent/canonical-h2
out=$(mktemp -d)
cp "$review/replay.sh" "$out/replay.sh"
bash "$out/replay.sh"
for pass in first replay; do
  timeout 10 python3 -B "$review/check_rows.py" "$out/$pass" > "$out/$pass-rows.json"
  cmp "$review/first.json" "$out/$pass-rows.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

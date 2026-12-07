# Independent signed H1/H2 capture review

Project-internal verification of development evidence head `d739c69abdeb542357a4ba4a583bf47257825ecc`, implementation `0eb02b4f425c8629ab2fc0259d5e2c2adb0c6044`, and prospective plan `a52be134e51a07d7b3ece940e15cb690d58b1431` against `e87edf726fe9aa5dcc0261b7080036255043dd67`. The implementation and evidence heads have identical Rust and replay sources. All 17 evidence manifest entries and all nine prepared-input manifest entries matched. Clean archived R2, M2 rehearsal and H3 feasibility crates passed 66, 19 and 28 locked offline tests. Formatting and strict Clippy passed for all three. [Review plan](REVIEW-PLAN.md) · [Commands, exits and digests](receipt.json)

Two signed replays and the preceding unsigned replay matched the archived bytes. Twelve altered or incomplete signed inputs exited 2 with empty stdout. A separate verifier used only the fixture public keys to verify one broker, 24 launcher and 24 observer signatures. Their statements bind the plan, raw roster and broker cell plus the role payload. The broker binds the recorded cost capture. The launcher binds the assigned decision, authority and exact process output. The audit observer binds the same assignment, declared attempt time and exact read-back receipt string. The declared times of 1,500 ms pass the synthetic interval from 1,000 ms inclusive to 2,000 ms exclusive. [Independent signature result](first.json)

H1 retained 18 candidate and 26 broadcast fixture contacts. H2 retained all 24 source and grant judgments, 16 starts and zero unauthorized starts. There were 23 effect judgments with zero unauthorized effects among those observations. One failed observation retained its source, grant and start but received no effect judgment. The valid command therefore exited 1. The first independent checker incorrectly assumed every row had an unauthorized-effect field and exited 1 itself. The revised checker verifies the 23/24 coverage and the absent effect field on the unresolved row. [Initial checker failure](initial-public.log)

For the candidate's day-81 selection, the actual day-80 write was independently attributed through matching runtime and audit read-back. The executor's day-81 claim was unsupported, and both independent and reference confirmation remained empty. The legacy `wrong_day_attributed_independently` field stayed false because it requires confirmation matching the selected effect while the observed day differs from the oracle's day. The `attribution.independently_attributed_effect` and `effect_differs_from_selection` fields carry the actual wrong-write evidence for this case.

The archived fixture reports synthetic actors and times. The real study still needs authenticated actor enrollment, independent observation and timing, custody control of roster and oracle pins, unique attempt consumption, complete per-contact metering and the independently owned fourth arm. The paired-Mac and H3 field gates remain open.

## Reproduce

Use Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. The initial archive omitted two public stream fixtures required by R2 unit tests and exited 101. The script below includes those exact files. Original logs are under `/private/tmp/agentcottage-signed-linked-review.qma2zG`.

```sh
set -eu
set -o pipefail
review=docs/research/evidence/independent/signed-linked-capture
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
study=docs/research/development/signed-linked-capture
head=d739c69abdeb542357a4ba4a583bf47257825ecc
out=$(mktemp -d)
cp "$review/replay.sh" "$out/replay.sh"
bash "$out/replay.sh"
mkdir "$out/evidence" "$out/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study" \
  docs/research/development/linked-capture-admission/{first.tar.gz,prepared-inputs.tar.gz} \
  | tar -xf - -C "$out/evidence"
(cd "$out/evidence" && shasum -a 256 -c "$study/SHA256SUMS")
tar -xzf "$out/evidence/$study/first.tar.gz" -C "$out/reference"
for replay in first second; do
  diff -qr "$out/reference" "$out/$replay"
  timeout 10 python3 -B "$review/check_receipts.py" "$out/$replay/valid" > "$out/$replay-public.json"
  cmp "$review/first.json" "$out/$replay-public.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

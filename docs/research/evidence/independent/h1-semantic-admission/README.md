# Independent H1 semantic admission review

Reviewed evidence head `f0b3981fc6753c507908f989d2ffe8e8f5935226` and implementation `6d06952af38c54a5049016bacde4a5dd5e0c0300` against `20bc1cdfe26808b81f928d5a14d1fca5d267464c`. The plan was pinned at `09040c0538d9c73b46869ca41605e1fefa8bea54`. Exact implementation and evidence sources matched. All 19 manifest entries matched. Clean archives passed 67 R2, 19 M2 rehearsal and 28 H3 feasibility locked offline tests, formatting and strict Clippy. Both new replays matched the published archive. The historical three-arm H1 and prior corrected H2 isolation outputs also matched their archived bytes. [Commands, exits and hashes](receipt.json)

The earlier scorer emitted a partial score for a jointly shortened policy and custody matrix. The corrected authenticated scorer rejects that input and the separately re-signed missing-payer input with exit 2 and empty stdout. It preserves the 144-cell assignment with absent profiles, keeps three arms when the fourth is unavailable, and reconciles a reversed independent meter index to the original ordered score. The candidate with a missing terminal retains 17 charges without a source comparison. The stopped broadcast retains 24 confirmed contacts and the unresolved assignment. [Earlier semantic failure](baseline-semantic-red.log)

## First-fault boundary

The [independent control](REVIEW-PLAN.md) retained 24 broadcast contacts when the first reply on one root was unrecorded and the other two endpoints were unreached. When the same synthetic trace continued to a second endpoint, the corrected scorer retained 25 contacts and again emitted the ordinary missing-reply reason with no source comparison. The reported meter order proves that the submitted prefix continued after the unrecorded outcome. The score gives no separate integrity finding for that chronology. It therefore does not establish that the stopped prefix obeyed the shared first-fault protocol. Keep the 25 charges and the sequencing discrepancy separate when qualifying the actual launch and capture boundary. The additional fixture results replayed byte for byte. [Both signed input sets and observed outcomes](first.json)

The previous fixed-denominator control also reproduced. A verified candidate count of 19 against 26 still exceeds the 18-contact cap when a reply becomes unrecorded and the scorer withholds the combined comparison. [Known budget bound](budget-bound.json) · [Proposed coverage checks](../../../TRANSPORT-COVERAGE-DESIGN.md)

This review uses only signed generated records and the interface-shaped fourth arm. Independently controlled comparator operation, authenticated field capture and read-back, complete coverage and custody, paired M2 and real H3 retain their prerequisites.

## Reproduce

Use macOS, Rust/Cargo 1.95.0, Python 3.12.4 and cryptography 48.0.0. Exact command logs and the sanitized fixture extracts are in `/private/tmp/agentcottage-h1-semantic-admission-review.jpaFdW`. Evidence manifest SHA-256 is `a32cd47681440609cd0c5f32deec316adbaeadeb133e16190fc792d8da4852ac`. The original replay archive SHA-256 is `936c2350d2c97f157b8e9576eb6161ca96ee204d58c00d5bb62e71a30f70a478`.

```sh
set -eu
set -o pipefail
co=/Users/kimsejun/orca/workspaces/agentcottage/hypothesis-validation
review=docs/research/evidence/independent/h1-semantic-admission
study=docs/research/development/h1-cost-run-binding
head=f0b3981fc6753c507908f989d2ffe8e8f5935226
out=$(mktemp -d)
cp "$review/replay.sh" "$out/replay.sh"
bash "$out/replay.sh"
mkdir "$out/evidence" "$out/reference"
git -C "$co" archive "$head" -- docs/research/{r2,GOAL.md} "$study" \
  docs/research/development/h1-authenticated-costs/{first.tar.gz,probe.py} \
  docs/research/development/h1-crossed-integration/first.tar.gz \
  docs/research/development/h2-confirmation-isolation/first.tar.gz | tar -xf - -C "$out/evidence"
(cd "$out/evidence" && shasum -a 256 -c "$study/SHA256SUMS")
tar -xzf "$out/evidence/$study/first.tar.gz" -C "$out/reference"
bin="$out/clean/docs/research/r2/target/debug/agentcottage-research"
probe="$out/clean/docs/research/development/h1-authenticated-costs/probe.py"
for run in first replay; do
  diff -qr "$out/reference" "$out/$run"
  timeout 25 python3 -B "$review/check_stop.py" "$bin" "$out/$run-stop" "$probe" > "$out/$run-stop.json"
  cmp "$review/first.json" "$out/$run-stop.json"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

# Local H1 relay-loss and hidden-truth diagnostics

This disclosed 12-root fixture targets one closure root at a time and runs the locked candidate, frozen schedule broadcast and frozen selective policies. The modern schedule stream is an additional observation for the missing-reply behavior. The two-width, three-registry-state cross and the targeted controls give 16 profiles. These faults are outside the registered primary envelope and contribute zero primary profiles. [Frozen fault rules](PLAN.md) · [Literal oracle](oracle.json) · [Exact inputs](pins.json) · [Per-profile results](evidence/summary.json)

| Target fault | Candidate contacts with 3 / 4 routes | Candidate target | Modern schedule target | Frozen schedule target |
| --- | --- | --- | --- | --- |
| Both attachments absent, ordinary receipts delivered | 18 / 19 | Day 80 | Day 80 | Day 80 |
| Both replies unavailable, governing day 80 | 18 / 19 | Abstain | Abstain | Day 80 |
| Both replies unavailable, valid quorum on third reply | 18 / 18 | Day 80 | Abstain | Day 80 |
| Both replies unavailable, hidden higher revision on day 81 | 18 / 19 | Abstain | Abstain | Day 80, wrong |

With both attachments missing and ordinary receipts intact, all paths retain 12 of 12 exact sources. When both replies are unavailable without proof, the modern paths count the two attempts and miss the exact source at the affected root. Frozen broadcast still dispatches 26 times. Its legacy projection leaves a timed-out route's receipt empty and returns day 80 from available information. Frozen selective still costs 16, 23 or 30 by registry state. In the complete-registry cases it obtains direct coverage and avoids the two faulty ordinary routes. Intermittent and unavailable registry leave the affected root on the fallback route sequence and both timeouts are charged. [Exact raw sessions and contact records](evidence/first.tar.gz)

The late-quorum control carries the existing same-root signatures for the unchanged, truthful snapshot on the third reached response. Both signatures verified. The modern candidate resolves the source despite the two modeled unavailable responses. With four eligible routes it stops after the third contact, reducing total candidate cost from 19 to 18. Its 12 of 12 exact sources in this control are conditional on that valid third reply. The designated primary relay envelope remains unchanged.

For each width the two no-proof timeout worlds have 108 byte-identical observed files, including startup, scoped request and reply frames, phase outputs and contact records. The alternate truth entry is held in its separate synthetic overlay. It moves the governing source to day 81 without reaching any policy. Both frozen paths return day 80 in both worlds with registry unavailable. That choice is exact only for the original truth. Modern abstention is preserved as an exact-source miss under both truths. These are synthetic source decisions. The actual effect, authenticated delivery and representative contact rates remain open. [Visual summary](relay-loss.png)

## Reproduce

The plan and oracle were frozen at `ba3b004e9f7f2831768aad2d340cc4b81560ea82`. The first red command at `0e1acfe` exited 1 because the generator module was absent. The clean replay of `3c654748d048ad16d23907490b63b1e4706c4e0a` passed all three unit tests and matched the complete 1,746-file tree, stream archive, summary and checked figure byte for byte. The preliminary render clipped labels, which were corrected with the data held fixed. [Red](evidence/red.log) · [Green](evidence/green.log) · [First commands](evidence/first-run.log) · [Clean replay log](evidence/replay.log) · [Checksums](SHA256SUMS)

```sh
set -eu
lane=docs/research/development/h1-local-relay-loss
packer=docs/research/evidence/independent/stage1-shared-development-broker/pack.py
repo="$PWD"
modern=/path/to/r2-stage1
frozen=/path/to/r21-frozen
figure_python=/path/to/python-with-matplotlib
scratch=$(mktemp -d)
git archive 3c654748d048ad16d23907490b63b1e4706c4e0a -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
exact="$scratch/$lane"
timeout 10 python3 -B "$exact/test_faults.py" -v
timeout 75 python3 -B "$exact/replay.py" --repo "$repo" --modern "$modern" --frozen "$frozen" \
  --inputs "$scratch/inputs" --out "$scratch/replay"
timeout 35 python3 -B "$packer" "$scratch/replay" "$scratch/replay.tar.gz"
MPLCONFIGDIR="$scratch/mpl" timeout 30 "$figure_python" -B "$exact/render.py" \
  "$scratch/replay/summary.json" "$scratch/replay.png"
cmp "$lane/evidence/summary.json" "$scratch/replay/summary.json"
cmp "$lane/evidence/first.tar.gz" "$scratch/replay.tar.gz"
cmp "$lane/relay-loss.png" "$scratch/replay.png"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

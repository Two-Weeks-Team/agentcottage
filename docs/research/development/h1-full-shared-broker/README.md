# Full shared-broker H1 development cross

The three actual comparison paths matched the separate source and grant oracle for all 5,220 root decisions over 144 disclosed profiles and one total-loss control. The schedule baseline here is `schedule_broadcast` on the unchanged signed R2.1 executable, as specified in the registered methods. Its reached contacts, order, source and grant agree with the modern schedule path on all 1,740 root runs. The modern run serves as an interface check. [Frozen design](PLAN.md) · [Exact input contract](contract.json) · [First summary](evidence/summary.json) · [First process streams](evidence/first.tar.gz)

| Missing first attachments | Crossed profiles | Candidate contacts | Candidate cap of 18 |
| ---: | ---: | ---: | --- |
| 0 | 9 | 16 | Meets |
| 1 | 36 | 17 | Meets |
| 2 | 54 | 18 | Meets |
| 3 | 36 | 19 | Misses |
| 4 | 9 | 20 | Misses |

Frozen schedule broadcast used 26 contacts in every profile. Frozen selective used 16 with complete registry, 23 with the fixed balanced intermittent registry and 30 when all four registry calls timed out. The separate total-proof-loss control used 26 for the candidate, 26 for frozen broadcast and 30 for frozen selective. The candidate's 99 budget passes assume the resident synthetic evidence used in this replay with zero additional preparation contacts. The separate arithmetic leaves 45 passes after one additional candidate-attributable charge and nine after two. The 45 completed out-of-envelope cells and the total-loss control remain visible. [Source-linked figure](full-broker.png)

The archive audit confirms identical neutral directory, trust and ordinary offer payloads for all 1,740 root runs across witness and registry conditions. It reconciles 2,618 candidate, 3,770 frozen broadcast and 3,342 frozen selective contacts. The selective path made 580 registry calls, including 292 timeouts. The replay reproduces the 672 overlapping files from the seven-profile exercise. The largest local comparison cost was 30. The independently operated comparator, an operating ceiling that covers all four paths and actual attributable preparation, empirical capture, protected custody, H2 and representative field efficiency retain their separate gates. The replay credits zero primary profiles. [Reconciled offers and charges](evidence/offer-audit.json) · [Seven-profile source](../../evidence/independent/stage1-shared-development-broker/README.md)

## Reproduce

The plan and expectations were pinned at `f5f76ff9c73d5243ca6370453e59ab1fe7a05d8a`. The test-first command failed at `5fe9086` with the grid runner absent. Two unit tests then passed. From a clean export at `c4b6432a6a7bdd67edbb4f3d676ee3834faca82f`, all three witness shards, 19,147 archived files and the figure replayed byte for byte. The per-shard commands, original exits and renderer invocations are recorded in the logs. Use Python 3.12.4 with cryptography 48.0.0, the two pinned binaries in the package, and Matplotlib 3.10.8 with Pillow 13.0.0 to render the figure. [Red](evidence/red.log) · [Green](evidence/green.log) · [First commands](evidence/first-run.log) · [Clean replay and archive comparisons](evidence/replay.log) · [Checksums](SHA256SUMS)

```sh
set -eu
lane=docs/research/development/h1-full-shared-broker
packer=docs/research/evidence/independent/stage1-shared-development-broker/pack.py
repo="$PWD"
modern=/path/to/r2-stage1
frozen=/path/to/r21-frozen
figure_python=/path/to/python-with-matplotlib
scratch=$(mktemp -d)
git archive c4b6432a6a7bdd67edbb4f3d676ee3834faca82f -- "$lane" > "$scratch/exact.tar"
tar -xf "$scratch/exact.tar" -C "$scratch"
exact="$scratch/$lane"
mkdir "$scratch/replay"
timeout 10 python3 -B "$exact/test_grid.py" -v
for witness in 1 2 3; do
  timeout 100 python3 -B "$exact/replay_grid.py" --repo "$repo" --modern "$modern" --frozen "$frozen" \
    --inputs "$scratch/inputs-$witness" --out "$scratch/replay/$witness" --witness "$witness"
done
python3 -B "$exact/summarize.py" "$scratch/replay" > "$scratch/replay/summary.json"
timeout 60 python3 -B "$packer" "$scratch/replay" "$scratch/replay.tar.gz"
timeout 25 python3 -B "$lane/audit_offers.py" "$scratch/replay.tar.gz" > "$scratch/audit.json"
MPLCONFIGDIR="$scratch/mpl" timeout 35 "$figure_python" -B "$exact/render.py" \
  "$scratch/replay/summary.json" "$scratch/replay.png"
cmp "$lane/evidence/summary.json" "$scratch/replay/summary.json"
cmp "$lane/evidence/first.tar.gz" "$scratch/replay.tar.gz"
cmp "$lane/evidence/offer-audit.json" "$scratch/audit.json"
cmp "$lane/full-broker.png" "$scratch/replay.png"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

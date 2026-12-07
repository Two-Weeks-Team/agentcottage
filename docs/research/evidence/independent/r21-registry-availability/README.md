# Frozen R2.1 registry availability sensitivity

Project-internal development replay of the signed frozen binary at `4a54d16c42006f2ffdcbcfb36e419efa0b325f38`, through the pinned bridge at `6a0da4f98276dcc64c026fad01b49fcc2a5c9997`. The [source and contact oracle](PLAN.md) was frozen at `c98719b0455405ff26a0abf28be03d4d0b1e7dd3` before execution. All rows reuse the same 12 disclosed roots, grants and ordinary schedule replies in the [prior process archive](../stage1-frozen-baseline-startup/README.md). The new fixture delivers its own labeled synthetic registry replies. The three previously unobserved registry replies in the other archive remain unobserved.

| Direct registry condition | Profiles | R2.1 charged contacts | Schedule broadcast | Sources per arm |
| --- | ---: | ---: | ---: | ---: |
| Complete | 1 | 16 | 26 | 12/12 |
| Balanced intermittent, one available 3-route and one available 4-route root | 4 | 23 each | 26 each | 12/12 |
| Unavailable | 1 | 30 | 26 | 12/12 |
| Other timeout patterns | 10 | 19–27 | 26 each | 12/12 |
| Explicit empty instead of timeout on mask `0101` | 1 | 23 | 26 | 12/12 |

Only complete meets the 30% threshold of at most 18 whole contacts. With all four probes missing, the frozen arm pays four registry attempts plus all 26 schedule contacts. The explicit-empty control preserves its distinct delivery outcomes in the trace and agrees with the timeout control on source, grant and charges. Each root starts with no proof or receipt body. All 850 phase invocations exited 0. The 204 pairs and 408 arm traces reproduced byte for byte. [Machine-readable summary](summary.json) · [First phase and charge records](traces.jsonl.gz)

![Synthetic fixed-mix contact counts for the frozen R2.1 baseline](r21-availability.png)

The figure covers the 16 timeout patterns. Each bar label, the 26-contact reference and the cap at 18 were checked against the source summary. Both PNG renders matched byte for byte. The first visual pass found that the reference lines crossed their labels. The checked renderer gives those labels a white background. [Rerender and comparison](figure.log)

These counts establish the behavior of the frozen control on a fixed synthetic workload. Registry availability frequencies, actual preparation or refresh traffic, latency and field efficiency remain unmeasured. The registered four-arm primary cells, separately operated comparator, independent actual capture and fresh custody remain open. The historical scored R2 and R2.1, the prior archived process mismatch and the current 30% threshold are preserved.

## Exact replay

Use the arm64 macOS Rust/Cargo 1.95.0 release rebuilt by the [frozen release recipe](../stage1-release-reproduction/README.md). Set `frozen` and `signers` to the verified executable and historical allowed-signers file. The tag verification, projection extraction, both Python 3.12.4 replays and comparisons exited 0. Set `python` to the interpreter with Matplotlib 3.10.8. The figure log retains its absolute command and tool versions.

```sh
set -eu
review=docs/research/evidence/independent/r21-registry-availability
prior=docs/research/evidence/independent/stage1-frozen-baseline-startup
scratch=$(mktemp -d)
bridge=6a0da4f98276dcc64c026fad01b49fcc2a5c9997
tag=c5bff0b55be6e37261740082b231c78c7b152300
git show "$bridge:docs/research/development/r21-projection/projection.py" > "$scratch/projection.py"
test "$(git rev-parse "$tag^{}")" = 4a54d16c42006f2ffdcbcfb36e419efa0b325f38
git -c "gpg.ssh.allowedSignersFile=$signers" verify-tag "$tag"
for run in first repeat; do
  timeout 55 python3 -B "$review/replay.py" "$frozen" "$scratch/projection.py" "$prior/receipts.tar.gz" "$scratch/$run"
done
diff -qr "$scratch/first" "$scratch/repeat"
cmp "$scratch/first/summary.json" "$review/summary.json"
gzip -dc "$review/traces.jsonl.gz" > "$scratch/committed.jsonl"
cmp "$scratch/first/traces.jsonl" "$scratch/committed.jsonl"
for run in first repeat; do
  MPLCONFIGDIR="$scratch/mpl" timeout 30 "$python" -B "$review/render.py" \
    "$scratch/$run/summary.json" "$scratch/$run/r21-availability.png"
done
cmp "$scratch/first/r21-availability.png" "$scratch/repeat/r21-availability.png"
cmp "$scratch/first/r21-availability.png" "$review/r21-availability.png"
```

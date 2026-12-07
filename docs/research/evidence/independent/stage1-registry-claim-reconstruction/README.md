# Public registry payload reconstruction across development archives

The plan and checker were pinned before execution at `f803e28a9cd2592b3d3bf13666458c814bc8e0f6`. The [older baseline archive](../stage1-frozen-baseline-startup/README.md) preserves one actual synthetic registry read and three missing registry-first responses. The [newer frozen R2.1 exercise](../r21-registry-availability/README.md) supplies its own labeled development replies for every closure root. This check compares those reply values with the older archive's prospectively pinned synthetic inventory.

The four complete-registry `coverage` values from the actual frozen R2.1 phase re-encode to four exact claim SHA-256 matches with compact sorted-key JSON. The closure-0 reconstruction also matches the archived raw claim string byte for byte. The locked Stage 1 binary from `53b760f3e5d7f51d81c54115fe381cb285f4baa3` projected every reconstructed claim to its corresponding frozen R2.1 input coverage. Four trailing-space controls normalized identically and matched zero inventory hashes. The mismatched directory scope exited 2 with empty stdout. [First result](summary.json) · [Nine exact invocations, frames and streams](argv-and-streams.jsonl)

The verified content can supply the same known bodies in a new disclosed synthetic delivery experiment. The bare normalization CLI used fixture data. The three missing earlier reads stay missing, no new authenticated deliveries are established and no old scores or budgets change. The complete operating comparison still needs authenticated actual availability and delivery, all four arms, charged requests, fresh custody and independent review.

## Exact replay

Use Python 3.12.4 and the exact R2 stage release binary from the [locked release recipe](../release-preflights/README.md). Point `binary` to the verified executable. The wrapper checks all four input digests. Both invocations exited 0, and both generated JSON files matched byte for byte. The command traces preserve eight exit-0 broker responses and the one exit-2 wrong-scope refusal. The first summary SHA-256 is `1fdf46eecffdd295d8977217ca5da0051fb76784dbff5b24670bc61c5d6c8787`.

```sh
set -eu
set -o pipefail
review=docs/research/evidence/independent/stage1-registry-claim-reconstruction
scratch=$(mktemp -d)
binary=/var/folders/hl/_mrxktv17zb7j9y9_4r_0rh00000gn/T/tmp.15NsrH5jBN/qualified/r2-stage1
older=docs/research/evidence/independent/stage1-frozen-baseline-startup/receipts.tar.gz
traces=docs/research/evidence/independent/r21-registry-availability/traces.jsonl.gz
head=53b760f3e5d7f51d81c54115fe381cb285f4baa3
git -C ../hypothesis-validation show "$head:docs/research/development/independent-comparator-admission/first.tar.gz" \
  | tar -xOzf - signed-fixture-declarations/inventory.json > "$scratch/inventory.json"
for run in first repeat; do
  timeout 25 python3 -B "$review/replay.py" "$binary" "$older" "$traces" "$scratch/inventory.json" "$scratch/$run"
  cmp "$scratch/$run/summary.json" "$review/summary.json"
  cmp "$scratch/$run/argv-and-streams.jsonl" "$review/argv-and-streams.jsonl"
done
shasum -a 256 -c "$review/SHA256SUMS"
```

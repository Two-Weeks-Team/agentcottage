# Working addendum 02 source verification

The [draft](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-02.md) records the evidence cutoff at `06ea946369b8de3eb1ef799f9b5f2a3123ce8e19`. The source check reconciles the new numerical and scope statements with the disclosed machine-readable results, verifies links and exact Git blobs, and checks the figure provenance. It admits zero empirical endpoints. Manuscript v1.0, v1.1 and the previously reviewed first working addendum retain their exact versions.

Run from the independent validation worktree with Python 3.12.4 and the existing Git objects. The verifier uses the standard library. [Source pins](source-pins.json) · [Expected replay result](verification.json)

```sh
set -eu
review=docs/research/evidence/independent/verification-addendum-02
scratch=$(mktemp -d)
python3 -B "$review/verify.py" > "$scratch/replay.json"
cmp "$scratch/replay.json" "$review/verification.json"
shasum -a 256 -c "$review/SHA256SUMS"
```

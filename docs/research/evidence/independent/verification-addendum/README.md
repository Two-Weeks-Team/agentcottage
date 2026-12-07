# Manuscript v1.1 addendum verification

The [working addendum](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM.md) extends the versioned manuscript record with the later release and comparison evidence. Its source pins are from the exact independent review packages. It preserves the reviewed v0.7 working supplement, both prior manuscripts and their evidence cutoffs. Project-internal review applies to this draft. Fresh empirical work and the external review remain open.

The verification command checks the working addendum's 18 relative source links, factual controls against structured source records, and the seven Git object pins of the included R2.1 registry figure manifest. The expected output records the addendum SHA-256, the source digests and zero newly admitted empirical endpoints. [Exact verification receipt](verification.json)

```sh
set -eu
review=docs/research/evidence/independent/verification-addendum
scratch=$(mktemp -d)
python3 -B "$review/verify.py" > "$scratch/replay.json"
cmp "$scratch/replay.json" "$review/verification.json"
```

The verification and byte comparison exited 0.

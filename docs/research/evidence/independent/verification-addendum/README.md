# Manuscript v1.1 addendum verification

The [working addendum](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM.md) extends the versioned manuscript record with the later release and comparison evidence. Its source pins are from the exact independent review packages. It preserves the reviewed v0.7 working supplement, both prior manuscripts and their evidence cutoffs. The existing project reviewer passed exact head `d5de05cb9912ae8b31198eac2265fc85b1e6bc64` in a read-only turn. The reviewer opened the PNG and checked its 16 bars against the source, audited the distinct local M2 and actual admission scopes, and independently counted the H3 34 unsubmitted, one pending and one joined slots. The review finished at `2026-12-07T22:28:08Z`. Fresh empirical work and the external review remain open. [Review receipt and exact response](REVIEW-RESPONSE.json)

The verification command checks the working addendum's 18 relative source links, factual controls against structured source records, and the seven Git object pins of the included R2.1 registry figure manifest. The expected output records the addendum SHA-256, the source digests and zero newly admitted empirical endpoints. [Exact verification receipt](verification.json)

```sh
set -eu
review=docs/research/evidence/independent/verification-addendum
scratch=$(mktemp -d)
python3 -B "$review/verify.py" > "$scratch/replay.json"
cmp "$scratch/replay.json" "$review/verification.json"
```

The verification and byte comparison exited 0.

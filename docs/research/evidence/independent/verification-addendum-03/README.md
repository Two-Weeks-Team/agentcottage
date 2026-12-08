# Working addendum 03 source verification

The working draft records four development results above the preserved cutoff of addendum 02. The source check verifies 17 directly pinned Git blobs, eight relative links and eight figure-source pins. The new draft has project-internal source verification by its author. Its separate exact-head review and the final external review remain open. The check admits zero new empirical endpoints. [Working draft](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-03.md) · [Source pins](source-pins.json) · [Checked result](verification.json)

The read-only repository sample from `2026-12-08T00:21:56Z` to `2026-12-08T00:21:59Z` confirmed private visibility, the existing registered methods ref, the kickoff `main` and the already reviewed draft #53 at `aee851c`. The sampled issue list was empty. The record concerns the visible private repository metadata. The latest separate authenticated operating admission remains in the coordinator's retained record. [Sampled repository commands](repository-recheck.json) · [Coordinator's earlier operating check](../historical-preservation-recheck/COORDINATOR-RESPONSE.json)

The packet builder takes the original local private review archive as a hash-pinned input and packages it unchanged with the exact supplement. The supplement includes the development packet source code, first outputs, refusals, replay manifests and the source-linked H1 figure. Each exact Git member is independently catalogued. The package is scoped to local review and includes zero protected originals. [Explicit packet scope](packet-sources.json) · [Earlier archive receipt](../private-review-package/receipt.json)

## Reproduce the source check

Use Python 3.12.4 and the existing Git objects from the independent-validation checkout. A fresh invocation and byte comparison must succeed. The source check reads pinned local objects and the already captured repository metadata.

```sh
set -eu
review=docs/research/evidence/independent/verification-addendum-03
scratch=$(mktemp -d)
timeout 30 python3 -B "$review/verify.py" > "$scratch/verification.json"
cmp "$review/verification.json" "$scratch/verification.json"
(cd "$review" && shasum -a 256 -c SHA256SUMS)
```

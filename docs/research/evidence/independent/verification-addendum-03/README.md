# Working addendum 03 source verification

The working draft records four development results above the preserved cutoff of addendum 02. The author source check verifies 17 directly pinned Git blobs, eight relative links and eight figure-source pins. Both the author check and subsequent project-internal reviewer admit zero new empirical endpoints. The final external review remains open. [Working draft](../../../manuscript/INDEPENDENT-VERIFICATION-ADDENDUM-03.md) · [Source pins](source-pins.json) · [Checked result before separate review](verification.json)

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

## Verified local packet

The package at source head `693000385643aeed2263e1ab47c503569c7ed8e6` contains 83 exact supplement files and the byte-identical prior archive. Both independent build invocations produced the same 5,714,497-byte file. All 86 outer and 178 prior checksum entries passed after extraction. A one-byte change to a copied draft triggered the expected checksum failure. The retained file has mode `0600` in the current worktree's Git metadata. [Receipt with exact path and digest](packet-receipt.json) · [Build and failure transcript](packet.log)

The existing project reviewer accepted exact draft and packet source `6930003` and submission `445830a` at `2026-12-08T00:31:11Z`. The reviewer opened the H1 PNG, reconciled all four development results, rechecked the packet and catalogue SHA-256 digests and verified all 83 Git files and 264 checksums. The later review receipt is recorded alongside the original packet receipt. The reviewed archive retains its original bytes. [Separate project-internal review](REVIEW-RESPONSE.json)

```sh
set -eu
review=docs/research/evidence/independent/verification-addendum-03
private_dir="$(git rev-parse --absolute-git-dir)/agentcottage-private-review"
base="$private_dir/AgentCottage-private-evidence-e2b2ef2.tar.gz"
scratch=$(mktemp -d)
timeout 50 python3 -B "$review/bundle.py" "$PWD" 693000385643aeed2263e1ab47c503569c7ed8e6 \
  "$base" "$scratch/replay.tar.gz"
cmp "$scratch/replay.tar.gz" "$private_dir/AgentCottage-private-review-addendum-03-6930003.tar.gz"
```

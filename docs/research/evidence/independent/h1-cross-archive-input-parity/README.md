# Ordinary-input parity across two disclosed H1 archives

Project-internal comparison under [criteria](PLAN.md) pinned at `416c270e705aef4eeea0b30c115fb62fa50ee3cc`. The inputs are the verified inline-relay archive at `0bab6d0c6469164be4f4bfe096b54a0222084138` and frozen R2.1 registry trace package at `5b961836eed12b362b4a0a1686736c9cd9bb05b0`. Both are disclosed development evidence. [Inline archive review](../h1-inline-relay/README.md) · [Frozen R2.1 profile replay](../r21-registry-availability/README.md)

All 17 frozen-controller profiles retained the same 12 schedule-broadcast input projections and 26 ordinary reached replies. The 204 frozen-selective launches matched those ordinary inputs at every reached schedule endpoint, with 323 ordinary and 68 separately charged registry contacts. Across all 50 inline development profiles and 600 root comparisons, the parsed neutral directory, route order, delivered ordinary response and complete receipt body, source decision and inquiry grant agreed with the frozen schedule-broadcast projections. This covers 1,300 modern broadcast contacts. The candidate traces retained 908 reached contacts that matched their corresponding modern broadcast prefixes, with the separately addressed preparation retained in the original profile accounting. The 392 fixture witness attachments in modern broadcasts remain separately counted and are excluded only from the ordinary-reply comparison. [Machine-readable result](first.json)

The legacy startup projection removed only the inert modeled-effect and reply fields from a verified neutral startup. The ordinary reply projection retained the response status and every receipt field, including day, revision, owner and validity. Adding a different day to the third delivered receipt at `public-closure-0`, while retaining its terminal decision, isolated `/responses/2/receipt/day`. Changing the same root's displayed registry grant flagged `/directory/registry_granted`. Both are independent scratch controls. The baseline and control commands exited 0 with those expected dispositions.

This supplies ordinary-input equivalence for these disclosed archives. The archived launches, witness availability and registry condition commitments remain separate. No joint assignment or authenticated common transport and cost record binds them into a primary cell. The earlier missing registry observations and all 99 primary H1 comparisons stay open. Equivalent access on the actual channels, an independently operated comparator, authenticated capture and sealed custody remain separate requirements.

## Replay

Verify with Python 3.12.4. The two runs exited 0, with empty stderr and identical output SHA-256 `05059187446403f31cf33d99c52466bef55ab3e5ad453cc5d3ad22b7bc693725`. The archive digests are checked before reading their contents.

```sh
set -eu
review=docs/research/evidence/independent/h1-cross-archive-input-parity
frozen=docs/research/evidence/independent/r21-registry-availability/traces.jsonl.gz
author=$(cd ../hypothesis-validation && pwd -P)
scratch=$(mktemp -d)
git -C "$author" show 0bab6d0c6469164be4f4bfe096b54a0222084138:docs/research/development/h1-inline-relay/first.tar.gz > "$scratch/inline.tar.gz"
for run in first repeat; do
  timeout 40 python3 -B "$review/verify.py" "$scratch/inline.tar.gz" "$frozen" \
    > "$scratch/$run.json" 2> "$scratch/$run.stderr"
  test ! -s "$scratch/$run.stderr"
  cmp "$scratch/$run.json" "$review/first.json"
done
```

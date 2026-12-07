# Private Stage 1 methods registration

The project owner approved the exact methods-only registration in the Goal thread with “방법 문서 등록만 승인.” The separate prospective snapshot `d54d8a9736b106cf8db53d9ca88387e7996ff225` was registered at `refs/heads/ComBba/agentcottage-stage1-methods-v0.11` in private `Two-Weeks-Team/agentcottage`. The new-reference push exited 0 and finished at `2026-12-07T16:26:46Z`. Its empty-expected-reference lease required an absent destination. The command sent only the named commit and ref and disabled following tags.

Two authenticated GitHub API GET responses returned HTTP 200. Both server `Date` headers read `2026-12-07T16:27:37Z`. The ref points to the approved object. Its tree `1a2fc84b113a8f4c76a9adba49ebcd2cd3140616` and single parent `1460755873575c1ef73734065f27cad6402078ad` match the local snapshot. The before and after Git reads show `main` at the same object. GitHub reports the commit as unsigned. The authenticated server receipts establish the reference and its observation time. [Structured authenticated receipt](registration.json) · [Snapshot content verification](SNAPSHOT-REVIEW.md)

The existing `research-kickoff` reviewer independently observed the same ref, object, tree and parent at GitHub server time `2026-12-07T16:29:37Z`. Request `75ebcad7-c858-4a1e-adfb-67db790ba77d` completed with `turn: own` and `outcome: success`. Its separately authenticated GETs both returned HTTP 200. This is project-internal independent observation. [Retained independent report](independent-observation.json)

The original push output, both primary authenticated HTTPS responses and both independent responses are retained in the worktree's protected Git metadata directory `agentcottage-methods-receipt.FjQlp2`. Its primary `SHA256SUMS` has SHA-256 `c6e0a01099fdb6d124bd66d26e324960906e75ac2145abe7832efc4bc02df453`; `INDEPENDENT-SHA256SUMS` has SHA-256 `ad6bd4843ab508136460a580185f5e3146c726e199c0b03bcc87e2623fe957fa`. The frozen `prepared.json` remains unchanged. This completes the methods-only anchor. The complete study freeze, distinct comparator, custody and external review, operating grants and live M2/H3 remain separate gates.

## Exact remote operations

The Git before-read found no matching approved reference. The Git after-read, push and authenticated GETs exited 0. The exact commands were run from the independent validation worktree.

```sh
snapshot=d54d8a9736b106cf8db53d9ca88387e7996ff225
anchor_ref=refs/heads/ComBba/agentcottage-stage1-methods-v0.11
repo=Two-Weeks-Team/agentcottage
git ls-remote --refs origin "$anchor_ref" refs/heads/main
git push --porcelain --no-follow-tags --force-with-lease="$anchor_ref:" origin "$snapshot:$anchor_ref"
git ls-remote --refs origin "$anchor_ref" refs/heads/main
gh api --method GET -i -H 'Cache-Control: no-cache' "repos/$repo/git/ref/${anchor_ref#refs/}"
gh api --method GET -i -H 'Cache-Control: no-cache' "repos/$repo/git/commits/$snapshot"
```

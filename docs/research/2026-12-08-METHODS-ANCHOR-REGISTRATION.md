# Stage 1 methods anchor registration

Execution record · 2026-12-08

The approved methods-only snapshot
`d54d8a9736b106cf8db53d9ca88387e7996ff225` is registered at
`refs/heads/ComBba/agentcottage-stage1-methods-v0.11` in the private
AgentCottage repository. The independently managed receipt record is
`af2f3caaa4f4310d9856ecd149aef7d430e50c05`, path
`docs/research/methods-commitment/REGISTRATION-RECEIPT.md`. Its three
receipt files matched `REGISTRATION-SHA256SUMS`, with manifest SHA-256
`66c8d7a13a76fa39625d600a90a3b50d8acfacaf036d2f25ac289c29518ea281`.
All eleven frozen snapshot entries also verified under manifest
`c6e79ab510922102594b23ced4c58828d6d9209cd920f7dd7615891eef9a36f7`.

| Observation | UTC | Source |
| --- | --- | --- |
| Approved exact-ref push | 2026-12-07 16:26:46 | Independent validation worktree receipt, exit 0 |
| Registered reference and commit | 2026-12-07 16:27:37 | Primary authenticated API responses, HTTP 200 |
| Separate project-internal observation | 2026-12-07 16:29:37 | Research-kickoff reviewer, two HTTP 200 responses |
| Current worktree recheck | 2026-12-07 16:35:35 and 16:35:36 | Authenticated API reference and commit reads, HTTP 200 |

The current worktree rechecked the two API endpoints with
`gh api -i`, each exit 0. The exact `git ls-remote` read and the API
confirmed the scoped object, its tree `1a2fc84b113a8f4c76a9adba49ebcd2cd3140616`
and kickoff parent `1460755873575c1ef73734065f27cad6402078ad`.
GitHub reports an unsigned commit. The evidence anchors the exact
reviewed methods bytes and identifies when the server exposed them.

The recheck's private `anchor-ref.http` and `anchor-commit.http`
receipts are retained in `/tmp/agentcottage-signed-broker.DshXjI`
with SHA-256 `ad6963cc3556ea37288acc9fddcaf0c11555dc02653d77860d5eb85dff6f1f85`
and `a30df5a1809e87170688324c222750e7d14075164698173cb808aaaa6926cb25`.
The primary and independent originals remain with the independent
validation worktree. No held-out inputs or labels were accessed.
The [preparation record](2026-12-08-METHODS-ANCHOR-PREPARATION.md)
provides the earlier absence observation. The complete executable
freeze, independent comparator authorization, fresh custody and live
measurement gates remain open.

# Live gate metadata recheck

Checked at `2026-12-07T17:14:42Z` (8 December local time). The registered MacMiniHome `native-validation-pilot` checkout reported `1460755873575c1ef73734065f27cad6402078ad`, the kickoff head in the earlier checkpoint. The complete worktree list reported zero attached agents, and the complete paired-host agent list returned no matches for AgentCottage or the pilot ID. The private project issue list was empty. [Read-only result](first.json)

These metadata checks establish the currently visible registration and issue state. Actual M2 actor and journal authorization, scoped observation and successor receipts, and H3 consent, evaluator and operating envelope still require the coordinator's authorized records. The project issue list does not establish whether such records exist elsewhere. The [earlier checkpoint](../../../2026-12-07-LIVE-GATE-CHECKPOINT.md) gives the required inputs.

All four query and filter pipelines below exited 0. Only the filtered outputs were retained. The first ad hoc agent-list filter exited 3 because of an unmatched parenthesis. The corrected filter below reproduced the empty result on both runs. Local filtered originals are in `/private/tmp/agentcottage-2026-12-08-gate-recheck.kPGIvx`.

```sh
set -e
set -o pipefail
orca_cli=/Applications/Orca.app/Contents/Resources/bin/orca
"$orca_cli" worktree show --environment MacMiniHome \
  --worktree identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0 --json \
  | jq -e '{ok,worktree:(.result.worktree | {displayName,head,branch})} | select(.ok)'
"$orca_cli" worktree ps --environment MacMiniHome --limit 100 --json \
  | jq -e '{ok,truncated:.result.truncated,pilot:[.result.worktrees[] | select(.displayName=="native-validation-pilot") | {displayName,attachedAgents:(.agents|length)}]} | select(.ok and (.pilot|length)==1)'
"$orca_cli" agent list --environment MacMiniHome --json \
  | jq -e '{ok,truncated:.result.truncated,matchingAgents:[.result.agents[] | select([.repo,.workspace,.worktreeId,.title] | map(tostring) | join(" ") | test("agentcottage|b4adfc4f-bf78-4580-9011-354d55b2b8e0";"i")) | {kind,state,title}]} | select(.ok)'
gh issue list --repo Two-Weeks-Team/agentcottage --state all --limit 100 --json number,title,state,labels \
  | jq '{total:length}'
```

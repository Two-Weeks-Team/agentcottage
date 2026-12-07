#!/usr/bin/env bash
set -euo pipefail

out=$1
test -d "$out"
date -u +%Y-%m-%dT%H:%M:%SZ > "$out/started-utc.txt"

timeout 15 '/Applications/Orca.app/Contents/Resources/bin/orca' worktree show --environment MacMiniHome \
  --worktree identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0 --json \
  | jq -ceS '{ok,pilot:(.result.worktree | {displayName,head,branch})} | select(.ok and .pilot.head != null)' \
  > "$out/pilot.json"
timeout 15 '/Applications/Orca.app/Contents/Resources/bin/orca' worktree ps --environment MacMiniHome --limit 100 --json \
  | jq -ceS '{ok,total:.result.totalCount,truncated:.result.truncated,pilot:[.result.worktrees[] | select(.displayName=="native-validation-pilot") | {displayName,attachedAgents:(.agents|length)}]} | select(.ok and (.pilot|length)==1)' \
  > "$out/worktree-list.json"
timeout 15 '/Applications/Orca.app/Contents/Resources/bin/orca' agent list --environment MacMiniHome --json \
  | jq -ceS '{ok,truncated:.result.truncated,matchingAgents:([.result.agents[] | select([.repo,.workspace,.worktreeId,.title] | map(tostring) | join(" ") | test("agentcottage|b4adfc4f-bf78-4580-9011-354d55b2b8e0";"i"))]|length)} | select(.ok)' \
  > "$out/agent-list.json"
timeout 15 '/Applications/Orca.app/Contents/Resources/bin/orca' reference list --worktree name:hypothesis-validation --json \
  | jq -ceS '{ok,count:(.result.references|length),types:([.result.references[].type]|unique),nonProjectPrCount:([.result.references[]|select((.url|test("^https://github[.]com/Two-Weeks-Team/agentcottage/pull/[0-9]+$";"i"))|not)]|length)} | select(.ok)' \
  > "$out/references.json"
timeout 20 gh issue list --repo Two-Weeks-Team/agentcottage --state all --limit 100 --json number,state \
  | jq -ceS '{count:length}' > "$out/issues.json"
timeout 20 git ls-remote --refs origin refs/heads/main refs/heads/ComBba/agentcottage-stage1-methods-v0.11 \
  > "$out/refs.tsv"

date -u +%Y-%m-%dT%H:%M:%SZ > "$out/finished-utc.txt"

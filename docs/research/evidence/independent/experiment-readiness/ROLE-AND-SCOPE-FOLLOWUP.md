# M2 approval and reference wording follow-up

The project-internal exact-head check covered `7c82ee4c313e171de304106349319daba9c795f8` against `986a3661dbf7abd3c5bfa24c5a7a15b7e53d4714`. The protection manifest SHA-256 is `d4079015e0e8fd5abe55f6413e51efbbc3a46de8c68e3e4dad3b652d0c374ded`. Fifteen authorized artifacts matched their SHA-256 pins. Two historical development objects matched the kickoff Git blob IDs. The author delta adds the signed run anchor and preflight documents to the manifest and changes only that manifest and the readiness narrative. [Machine-readable scope and pins](four-role-followup.json)

The corrected M2 row explicitly marks enrollment pending. Its four distinct roles, designated host and worktree, positive current epoch, and `valid_from` and `expires_at` no more than 3,600 seconds apart agree with the pinned manifest description and validator. Authentic enrolled actors, role-controlled journals, signed approval and actual receiver execution remain due. The previous scoped coordinator response remains the latest approval evidence in this checkout.

The direct URL check returned 36 distinct URLs, all AgentCottage PRs. The authenticated repository metadata returned `isPrivate=true`. These bounded observations do not establish an operational grant. The reviewed correct count uses direct URL entries, never flattened nested metadata.

```sh
set -eu
review=docs/research/evidence/independent/experiment-readiness
author=$(cd ../hypothesis-validation && pwd -P)
scratch=$(mktemp -d)
python3 -B "$review/verify_readiness.py" "$author" --followup > "$scratch/followup.json"
cmp "$scratch/followup.json" "$review/four-role-followup.json"
timeout 15 '/Applications/Orca.app/Contents/Resources/bin/orca' reference list --worktree name:hypothesis-validation --json \
  | jq -e '{ok,distinctDirectUrls:([.result.references[].url]|unique|length),nonProjectPrUrls:([.result.references[].url|select(test("^https://github[.]com/Two-Weeks-Team/agentcottage/pull/[0-9]+$";"i")|not)]|unique|length)}|select(.ok)'
timeout 20 gh repo view Two-Weeks-Team/agentcottage --json isPrivate | jq -e '{isPrivate}'
```

The exact-head verification, direct URL query and private repository metadata query exited 0.

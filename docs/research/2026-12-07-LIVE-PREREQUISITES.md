# Live validation prerequisites and recheck

2026-12-07 · M2 and H3 gates remain open

These checks follow the [R2.1 first score](2026-12-07-R21-FIRST-RESULT.md) and preserve the candidate and readiness review heads. Native acceptance is still separate from the [Mac mini setup and target preflight](M2-PREFLIGHT.md) and the [local SQLite rehearsal](m2-rehearsal/README.md). The rehearsal supplies different caller identity strings and models offline by omitting the origin handle. The native route and observer enrollment need real evidence.

## M2 paired route and actor check

| Read-only discovery command | Exit | Evidence |
| --- | ---: | --- |
| `orca worktree ps --environment MacMiniHome --limit 100 --json` | 0 | Response complete. The registered isolated target worktree had zero attached agents. |
| `orca agent list --environment MacMiniHome --json` | 0 | The filtered response contained no AgentCottage native agent. Other projects' sessions were outside the check. |
| `orca worktree show --environment MacMiniHome --worktree identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0 --json` | 0 | `AgentCottage/native-validation-pilot` at kickoff head `1460755873575c1ef73734065f27cad6402078ad`. |
| `orca terminal send --environment MacMiniHome --terminal term_1aa49fd9-7004-4065-bd23-c2a265a6aca4 --text <shell probe below> --enter --wait-submit 2 --json` | 0 | The existing preflight terminal accepted the read-only target probe. |
| `orca terminal read --environment MacMiniHome --terminal term_1aa49fd9-7004-4065-bd23-c2a265a6aca4 --limit 80 --json` | 0 | The remote terminal emitted the completion sentinel, same head, zero dirty entries, and README SHA-256 `5d960fe610b32ecfccd03304b97b6b7c178c3d7abb7db968a1d321d77f82f824`. |

The probe ran in `/bin/zsh -c` over the existing runtime terminal with this exact shell body.

```sh
set -e
printf 'readiness-check-head '
git rev-parse HEAD
printf 'readiness-check-readme '
shasum -a 256 README.md
printf 'readiness-check-dirty '
GIT_OPTIONAL_LOCKS=0 git status --porcelain | wc -l
printf 'readiness-check-complete\n'
```

**Minimum needed for a live run.** Supply the authenticated Orca executor, independent observer and successor identities and the existing authorization record for each role. It must bind the executor to the single README edit, the observer to read-only access of that same physical target through its own route, and the successor to the exact handoff excerpt and scoped read. Bind those records to the current environment, registered worktree, proof of actor identity, grant epoch and expiry, and 60-minute pilot window. An enrolled typed authority/receiver route must support journaled preparation, single-use start and the isolated acknowledgment/offline probes in the preflight sequence. No live start receipt, subsequent file effect evidence or authorized handoff has been obtained. No role permission was added during discovery.

## H3 enrollment and measurement check

| Discovery command | Exit | Evidence |
| --- | ---: | --- |
| `gh issue list --repo Two-Weeks-Team/agentcottage --state all --limit 100 --json number,title,state,labels` | 0 | Zero issues in the project. |
| `git ls-files docs/research \| rg -i 'roster\|consent\|enrollment\|episode.*(csv\|json\|tsv)\|operator\|rates\|billing'` | 1 | No matching tracked enrollment, measurement, rates or billing file. |

The coordinator separately checked the registered project and the earlier research work record, and identified the same enrollment and access gap. The [H3 readiness record](H3-READINESS.md) specifies the full manifest schema and the controlled company/project/episode/agent memory boundaries.

**Minimum needed for the feasibility cohort.** Supply a private reference to at least 18 distinct, already authorized and consenting trial-qualified operators for six matched triples, the consented recurring case inventory and common history scope, a named independent evaluator and an independent time/cost record source. Confirm each episode's bounded schedule, internal rates and cost envelope within the existing approvals. Freeze linkage between authorized identities and pseudonymous study rows before assignment. No real assignments, scores, minutes or billing observations have been collected for this study. There is no basis to derive confirmatory enrollment or estimates without the external pilot.

These are concrete access and enrollment blockers. Both live study gates stay open. The original [native Goal](GOAL.md) remains active.

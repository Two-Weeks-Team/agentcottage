# AgentCottage live gate checkpoint

2026-12-07 · Read-only recheck at 11:27 UTC · Goal thread `01a24fbf-70f7-7f42-a670-d7828dada6d4`

The approved actor and study records were unavailable in the checked sources on consecutive Goal turns. The turn-specific checks and local implementation evidence are preserved at [H3 intake](evidence/h3-intake/verification.log), [M2 revocation](evidence/m2-revocation/verification.log) and [M2 signed journals](evidence/m2-journals/verification.log). The most recent code evidence remains independently reviewed at [H3 intake PR #10](https://github.com/Two-Weeks-Team/agentcottage/pull/10) and [M2 journal PR #12](https://github.com/Two-Weeks-Team/agentcottage/pull/12).

| Recheck command | Exit | Scope and evidence |
| --- | ---: | --- |
| `orca worktree ps --environment MacMiniHome --limit 100 --json` | 0 | The response was complete. The isolated `native-validation-pilot` had zero attached agents. |
| `orca agent list --environment MacMiniHome --json` | 0 | The response was complete. Filtering `repo`, `workspace` and `worktreeId` for `agentcottage` or the pilot instance ID returned zero matching agents. |
| `orca worktree show --environment MacMiniHome --worktree identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0 --json` | 0 | The expected registered checkout still pointed to `1460755873575c1ef73734065f27cad6402078ad`. |
| `gh issue list --repo Two-Weeks-Team/agentcottage --state all --limit 100 --json number,title,state,labels` | 0 | The project returned `[]`. The earlier search of the registered project and the authorized research record also found no H3 enrollment or measurement records. [Earlier scope and exact commands](2026-12-07-LIVE-PREREQUISITES.md) |
| `git ls-files docs/research \| rg -i 'roster\|consent\|enrollment\|episode.*(csv\|json\|tsv)\|operator\|rates\|billing'` | 1 | Zero matching tracked data paths in this research directory. |
| `git ls-remote --heads origin main` | 0 | The remote main ref still pointed to the kickoff merge `1460755873575c1ef73734065f27cad6402078ad`. |

## Inputs that allow resumption

| Gate | Minimum authorized input | Evidence still due |
| --- | --- | --- |
| M2 live | Private records for the authenticated executor, independent observer and successor, with the scope of the README edit, read-back and exact approved excerpt. Bind them and the controlled journal pair to the current paired host, worktree, grant epoch and bounded window. Confirm that the receiver can verify and run the pinned binary delivered through its authorized route. [Run setup](M2-ENROLLED-JOURNALS.md) | Actual enrolled intent, start and one effect, separate independent read-back, lost acknowledgement and restart, real offline refusal and stale grant denial, accepted successor read and returned receipt. |
| H3 feasibility | Private roster reference for at least 18 distinct already authorized, consenting and trial-qualified operators in six matched triples. Include eligible recurring cases, common history scope, independent coordinator and blinded evaluator, an independent measurement and ledger source, and approved time and cost bounds. [Readiness and intake](H3-READINESS.md) | All assigned real episodes and independent minutes, quality, cost, isolation and safety records. The measured distributions are needed for power and coverage calibration. |
| H3 confirmation | Adequate real feasibility data, the validated analysis and enrollment floor, and the prospectively anchored confirmatory design and operating envelope. [Preregistered rules](PREREGISTRATION-V2.md#h3--appointments-with-measured-real-work) | Actual confirmatory results for all six comparisons, missingness bounds and incident records. |

The [sealed H1/H2 findings](2026-12-07-R21-FIRST-RESULT.md) and their scope remain in the [verdict matrix](GOAL.md#acceptance-and-verdict-matrix). Local fixture tests and a read-only route observation establish preparation. The required live endpoints remain unobserved.

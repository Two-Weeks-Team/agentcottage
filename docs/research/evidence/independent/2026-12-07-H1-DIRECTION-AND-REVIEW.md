# H1 operational objective and exact-head review receipt

2026-12-07 · Dedicated worktree `/Users/kimsejun/orca/workspaces/agentcottage/independent-validation`.

## Native Goal and direction

Native `get_goal` returned `active` for `01a25063-44f1-7083-ade7-18d8ea2f5c0a` with the existing overarching objective and no token budget. This session exposes `get_goal`, `create_goal` for a new objective after completion, and `update_goal` for status. The [documented app-server API](https://learn.chatgpt.com/docs/app-server#api-overview) has `thread/goal/set`, and installed Codex CLI 0.174.0 exposes its objective field in `codex app-server generate-json-schema --experimental`. A read-only `thread/goal/get` probe through `codex app-server proxy` exited 1 because the selected Orca account's `app-server-control/app-server-control.sock` did not exist (`os error 2`). The Orca CLI command inventory exposed no goal edit route. The persisted goal remains active and its reference to the [canonical roadmap](../../IMPROVEMENT-GOAL.md) now carries the revised operational milestone. No app-server mutation or restart was performed.

The [loss-tolerant protocol](../../H1-LOSS-TOLERANT-PROTOCOL.md) records the next envelope, auditor requirements and fully charged ≤18/26 criterion. The [Stage 1 comparison](../../INDEPENDENT-COMPARISON-DRAFT.md) keeps schedule-only, frozen R2.1 and a separately owned comparator, along with fresh custody and independent methods gates. The locally pinned revision fixes the operational design; the formal preregistration is pending review and an authorized private anchor. M2 and H3 keep their required live gates.

## Development exact-head checks

| Item | Result |
| --- | --- |
| Candidate and procedure | `3f5c190133bd5483b0af5d4a809c100233fdfd3e`, baseline `918fae61a20e51b1ce736adf8e255d2286b81e89`, exact parent procedure and oracle `617908c825c7d96f4b30729e515f845da5070025` |
| Checked from clean archives | Offline locked Cargo test 18/18, including seven resilient inquiry tests. Format, strict Clippy and release build exit 0. Rust and Cargo 1.95.0. Separate target directories. Each invocation capped at 60 seconds. [Transcript](resilient-3f5c190/verification.log) |
| Prior public development behavior | Candidate `run` traces reproduced the baseline head's public fixture bytes, SHA-256 `7b2bb50410b7db16d05c3404124330919a91e9fef6c7701c015b19fe94a5c582`. |
| Development CLI fixture | Two public roots, candidate seven and broadcast eight charges, source decisions agree in both. Separate first and replay invocations produced SHA-256 `091e51d49c2c71e3c33816b9f699cbfe1c64a797b610e81b8c06e86cfa98d2f5`. [First output](resilient-3f5c190/first.json) |
| Full 48-profile development unit test | At zero declared upstream accounting cost, 12/12 exact in each profile and 33/48 profiles pass budget. The 15 profiles with three or four first attachments missing retained exactness but exceeded 18. The two-root public CLI fixture is a separate check. |

The candidate models authenticated witness identity with a flag and binds to the fixture context. Common immutable snapshot agreement, actual role enrollment and signatures require further verification. `proof_dispatches` is a fixture-supplied aggregate. Its addition was tested, and an actual attributed issuance and relay ledger is still required for an empirical budget claim. The one-dishonest test uses one identical vote replayed twice. The explicit two-dishonest witness test has a wrong source and accurate effect attribution. The frozen development result gives no valid external or field verdict.

## Review routing

The project's sole Claude terminal is connected and idle, with an existing input draft. A screen read confirmed the draft was present and the terminal was preserved. An independent project-internal review was submitted to the already existing `research-kickoff` Codex session, which is separate from the candidate implementation. Orca request `ed0f5428-be3c-4718-8e42-ae0150b0c0da` was admitted and observed in `turn_running`. The request covers source, costs, witness assumptions, historical compatibility and downstream gates. This route is separate from comparator operation, holdout custody and the external review gate.

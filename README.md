# AgentCottage

**An agent edits a file. Its reply never arrives. Should the next agent repeat the edit?**

AgentCottage is a Rust prototype for people who use several AI assistants on one project. It records who can act, which version you approved and what changed. The next agent can check the result before deciding whether to continue.

[![Rust edition 2024](https://img.shields.io/badge/Rust-2024-924329?style=flat-square)](Cargo.toml)
[![SQLite bundled](https://img.shields.io/badge/SQLite-bundled-235774?style=flat-square)](src/schema.sql)
[![Local demo without API keys](https://img.shields.io/badge/local_demo-no_API_key-17664B?style=flat-square)](#try-the-demo)
[![Two-Mac pilot, one run](https://img.shields.io/badge/two--Mac_pilot-one_run-405677?style=flat-square)](docs/m2/2026-12-08-pilot-results.md)

[![In a two-Mac pilot, the receiver recovered a withheld receipt. An observer verified one 77-byte README edit before the handoff.](docs/images/two-mac-pilot.svg)](docs/m2/2026-12-08-pilot-results.md#execution-record)

[Try the demo](#try-the-demo) · [Test a lost reply](#test-a-lost-reply) · [Explore the code](#how-it-works) · [Roadmap](#roadmap) · [한국어 안내](docs/ROADMAP.md)

## One edit across two Macs

In [one supervised run](docs/m2/2026-12-08-pilot-results.md), an agent on a Mac mini appended 77 bytes to a README in an isolated Git checkout. We deliberately withheld its reply. The MacBook Pro had a record that the work had started, but no proof that the file had changed.

1. **Recover the receipt.** A fresh process on the Mac mini read the original receipt from its journal. It left the file alone.
2. **Check the file.** An observer read the README directly and verified its contents. The file grew from 3,092 to 3,169 bytes.
3. **Hand over the work.** The next agent accepted the handoff and could see the verified result and its remaining permissions.

All four roles were operated by AI agents. The [audit script exited with code 1](docs/m2/2026-12-08-pilot-results.md#limitations-and-anomalies) when it expected an optional field. A read-only check confirmed one edit. Account isolation was limited. We have yet to test this behavior with GUI saves or measure how much time people save.

## Try the demo

Run a separate, single-machine example with synthetic profiles. You need Git, Rust with Cargo and a C compiler for bundled SQLite. We tested on macOS with Rust 1.95.0. The first build may download dependencies. The demo needs no model account, phone or second Mac.

```sh
git clone https://github.com/Two-Weeks-Team/agentcottage.git
cd agentcottage
```

From the repository root, create a fresh temporary directory for each run. The CLI refuses to overwrite a database.

```sh
demo_dir="$(mktemp -d)" &&
cargo run --locked --quiet -- demo --state "$demo_dir/demo.sqlite3"
```

Look for these lines in the [demo output](src/main.rs).

```text
unknown persisted after reopen and blocked the same physical workspace
```

A second agent tried to claim the same workspace through a different connection. The first task still had an unknown outcome, so AgentCottage refused the second claim.

```text
separate artifact approvals applied in profile-a and profile-b
artifact approval rejected on the other profile
artifact replay returned the original receipts, effects=2
```

Each profile received one copy of a sample note. Replaying both requests returned the saved receipts. The count stayed at **two**, one per profile. The demo stores these notes in SQLite and never installs software or edits your project files.

<details>
<summary>Inspect the two approvals with the SQLite CLI</summary>

In the same shell, open the demo database in read-only mode.

```sh
sqlite3 -readonly "$demo_dir/demo.sqlite3" \
  'SELECT profile, item, approval_id FROM artifact_effects ORDER BY profile;'
```

```text
profile-a|fixture-note|approval-1
profile-b|fixture-note|approval-2
```

The [table definition](src/schema.sql) shows how each record identifies the note, version, device, profile and approval.

</details>

## Test a lost reply

The first local test interrupts the receiver after the file changes. It reopens the journal, recovers the same receipt twice and checks that the file still contains a single edit. The second test checks which permissions the successor receives.

```sh
cargo test --locked --test m2_origin receiver_recovers_one_original_receipt_after_the_write_and_lost_ack -- --exact
cargo test --locked --test m2_origin successor_acceptance_transfers_scoped_authority_and_recovers_original_receipts -- --exact
```

Expect **one passing test per command**. Both use temporary local files. The [two-Mac pilot](docs/m2/2026-12-08-pilot-results.md) used a separate setup. Run `cargo test --locked` for the default suite.

## How it works

A receipt tells the coordinator what the executor reported. The observer checks the file itself. If the result is unknown or differs from the approved change, the workspace stays reserved while the team investigates.

| Question | Implementation | Tests |
| --- | --- | --- |
| Can the reviewer still read a cached source? | [Access grants](src/wiki.rs) · [Source selection](src/attention.rs) | [Evidence](tests/baseline.rs) · [Selection](tests/attention.rs) |
| Does an approval still apply after a correction? | [Decisions](src/decision.rs) · [Per-profile approvals](src/artifact.rs) | [Changed sources and targets](tests/decisions.rs) |
| Can two connections claim the same workspace? | [Claims](src/claim.rs) · [Execution](src/execution.rs) | [Competing starts and restarts](tests/execution.rs) |
| What if the reply is lost or the file differs? | [Receiver journal](src/m2_origin/receiver.rs) · [Readback](src/m2_origin/readback.rs) · [Settlement](src/settlement.rs) | [Recovery and handoff](tests/m2_origin.rs) |
| What may the next agent take over? | [Handoff](src/m2_origin/handoff.rs) · [Recorded permissions](src/m2_handoff.sql) | [Successor acceptance](tests/m2_origin.rs) |

[Original design](PROJECT_PLAN.md) · [Earlier synthetic experiments](docs/research/RESULTS.md) · [Pilot evidence and limits](docs/m2/2026-12-08-pilot-results.md)

## Roadmap

**Planned with [MacLounge](https://github.com/Two-Weeks-Team/maclounge).** Imagine a deadline moves from the 22nd to the 27th. Asking “When is it due?” should show the source. Asking for an edit should produce a draft. You would review the exact change on your Mac or iPhone. AgentCottage would check your approval, record the work and give the next agent the verified result. This joint workflow is still in development.

| Stage | Planned work |
| --- | --- |
| Foundation | [AC01 · Reproducible setup](https://github.com/Two-Weeks-Team/agentcottage/milestone/1) → [AC02 · Roles and permissions](https://github.com/Two-Weeks-Team/agentcottage/milestone/2) → [AC03 · Project memory](https://github.com/Two-Weeks-Team/agentcottage/milestone/3) |
| Team workflow | [AC04 · Verify one document change](https://github.com/Two-Weeks-Team/agentcottage/milestone/4) → [AC05 · Hand off work](https://github.com/Two-Weeks-Team/agentcottage/milestone/5) → [AC06 · Connect two agents](https://github.com/Two-Weeks-Team/agentcottage/milestone/6) |
| Release candidate | [AC07 · CLI builds, backup and restore](https://github.com/Two-Weeks-Team/agentcottage/milestone/7) |
| Optional experiments | [AC08 · DeskDive app saves](https://github.com/Two-Weeks-Team/agentcottage/milestone/8) · [AC09 · Recovery across two Macs](https://github.com/Two-Weeks-Team/agentcottage/milestone/9) |

[Paired roadmap in Korean](docs/ROADMAP.md) · [Detailed development plan](docs/superpowers/plans/2026-12-22-agentcottage-team-release.md) · [All milestones](https://github.com/Two-Weeks-Team/agentcottage/milestones)

## Report a problem

[Search the issues](https://github.com/Two-Weeks-Team/agentcottage/issues) or [report a reproduction](https://github.com/Two-Weeks-Team/agentcottage/issues/new). Include your OS, `rustc -V`, commit, command, expected result and the smallest output that shows what happened. Use synthetic data. Omit credentials, personal paths, databases and private documents.

The repository is public. The [license review](https://github.com/Two-Weeks-Team/agentcottage/issues/68) is still open. We are holding off on redistribution and requests for code contributions until that review is complete.

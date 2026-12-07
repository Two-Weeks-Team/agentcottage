# AgentCottage

Connect the AI agents you already use, give them work, and keep the project moving when the person or agent responsible changes.

AgentCottage is for individuals and small teams that already rely on different assistants for different jobs. One assistant may know your preferences, another may have the latest partner update, and a coding agent may be ready to make a change. Each can stay on its own device, account, or app. AgentCottage uses the capabilities each connection can verify.

## How it would work

Imagine asking for an update to a project schedule.

1. **Connect your agents.** Add the assistants you use and see which ones can answer a question, draft an output, or make a verified change.
2. **Give the project a task.** AgentCottage checks what is already known. If the date is missing, it asks the assistant that handled the partner conversation for the relevant update and its source.
3. **Assign the work.** An eligible agent offers to update the schedule. AgentCottage records the chosen version, permissions, and budget. A separate check confirms the result before the task is marked complete.
4. **Keep the work moving.** When the assignee changes, the next one receives the approved decisions, evidence, and open tasks. Each agent keeps its own identity, instructions, and private memory.

For recurring work, define a role with a budget and clear results. Candidates complete a work sample and a supervised trial. An agent with consistently verified results can take on routine work within a role you have approved. The task view shows what happened, who verified it, and what still needs your attention.

## Memory and skills

- Each agent owns its memory. A project can ask a specific question and use the answer within the access granted for that case.
- A handoff carries selected project work and its sources. The receiving agent's long-term memory changes only through its own explicit acceptance process.
- A skill or plugin can move one item at a time. You see the exact version, destination, files, and requested permissions before you approve it.

## Status

AgentCottage is in development. The verified Rust and SQLite baseline is a local fixture for scoped evidence, exclusive task claims, replay recovery, and individual artifact approvals. The first live milestone connects two Macs over an existing Orca pairing and independently verifies one controlled change to a project document. The desktop and mobile onboarding experiences and provider connections are planned.

### Try the local fixture

Use Rust and a C compiler for bundled SQLite. Run these commands from the extracted Rust baseline source directory.

```sh
cargo run --locked -- --help
cargo run --locked -- demo --state ./fixture-demo.sqlite3
cargo test --locked
```

The demo uses seeded identities and an unused SQLite path. Choose a fresh filename for each run. It stores two inert artifact effects to show what happens when each profile receives its own approval.

See the [project plan](PROJECT_PLAN.md) for the design, the evidence behind the fixture, and the checkpoints for a live release.

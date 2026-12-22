# AgentCottage Project Plan

> This document describes the original design and the M0–M5 milestones, including the [M2 pilot](docs/m2/2026-12-08-pilot-results.md). For current work with MacLounge, use the [AC01–AC09 roadmap](README.md#roadmap) or the [joint development plan in Korean](docs/ROADMAP.md).

| | |
|---|---|
| Project | AgentCottage |
| Repository slug | `agentcottage` |
| Plan revision | 1.0 |
| Design basis | V14 Rust baseline, V15 hiring lifecycle, V16 integrated architecture |
| First target | An owner, two Macs, one controlled project document, and a verified handoff |

## 1. Vision and scope

A person should be able to open AgentCottage, connect an assistant they already use, and give it useful work without learning how devices, agent runtimes, or model accounts are connected. A project should keep moving when its people, agents, tools, or devices change. The owner should decide who sees a piece of evidence, who may act on it, and when repeated results justify delegating routine work.

The first live case is a project document update. The MacBook Pro coordinates a request from the owner's existing Orca conversation. A peer provides a versioned schedule fact under a case-specific grant. A verified executor on the paired Mac prepares a single change to an allowlisted file in a worktree. An independent observer checks the exact target effect and the originating conversation receives the verified result. A successor then takes over from a project handoff with a decision, source reference, last verified state, and one open obligation.

The first release path covers local coordination and the approved two-Mac route. It uses an inert test budget and a worktree prepared for the case. Live customer messages, deployment, monetary commitments, and public changes are outside that pilot. Add each provider and operation only after it earns its own acceptance evidence.

## 2. Product flow

| Step | What the user sees | What the coordinator records |
|---|---|---|
| 1. Connect | The participating device or app and whether the agent can answer, draft, or execute this kind of work. | Principal, device, provider account or profile, native session, connection path, supported operations, and current verification. |
| 2. Ask for work | The outcome, deadline, and any decision required from the owner. | A case with its origin, viewers, allowed targets, requested effect, time limit, and verification criteria. |
| 3. Ask a peer when needed | A short question to the peer most likely to have the missing fact. | The fact sought, why it could change the outcome, the authorized scope, and the source receipt or reason for abstaining. |
| 4. Decide and assign | The chosen source, the proposed assignee, and any cost or scope decision still open. | Applicable evidence, open conflicts, eligible offers, a selected offer, and the reason for acting or holding. |
| 5. Execute and verify | Progress, a verified result with supporting evidence, or an explicit hold. | Exact intent, budget reservation, target claims, receiver journal, independent effect receipt, and permission-checked result. |
| 6. Continue | A project handoff, a recurring role review, or both. | Approved handoff content and recipient, verified task outcomes, and any signed role or authority change. |

```mermaid
flowchart TD
    U["Owner request in an existing conversation"] --> C["Open a scoped case"]
    C --> A{"Could a missing fact change the decision?"}
    A -->|Yes| W["Ask an authorized peer for evidence"]
    A -->|No| D["Resolve the decision and compare eligible offers"]
    W --> D
    D --> H["Hold or request a human decision"]
    D --> R["Open or review a recurring role"]
    R --> X["Select an eligible assignee"]
    D --> X
    X --> G["Reserve budget, claim the target, and authorize exact intent"]
    G --> V["Execute and verify the target independently"]
    V -->|Verified| S["Return result and retain case evidence"]
    V -->|Unknown| K["Retain claims and reconcile"]
    S --> P["Record performance or hand off the work"]
```

## 3. Architecture and interfaces

### Coordinator and clients

Start with a Rust coordinator and one local SQLite authority. The coordinator owns case state, decisions, positions and appointments, grants, reservations, claims, and the durable dispatch outbox. The Rust CLI is the testable product interface. Orca is the first integration and returns the result to the conversation that started the case. A private browser or mobile client uses the same coordinator operations and viewer checks.

A host adapter on the participating Mac owns its receiver journal and is responsible for its local effect boundary. An independent observer reads the target and binds any observed effect to the intent and target preconditions. The coordinator never writes a verified result based solely on an executor's reply. Keep the initial SQLite authority on one host. Treat SSH as an optional maintenance path or a future restricted adapter. AgentCottage's user interface does not depend on direct SSH access.

### Agent identity and reachability

| Record | Meaning |
|---|---|
| Principal | The agent or person whose ownership, access grants, and accountability are recorded. |
| Device and profile | The host and provider account or profile available to that principal. Several agents can coexist on a device and a principal can have several connections. |
| Native session and connection path | The actual runtime session and a way to reach it, such as Orca, a local CLI, an API, or user-assisted interaction. Multiple paths to the same session share one canonical execution identity. |
| Capability receipt | A current attestation binding the principal, device, account, session, path, version, exact operation, and permitted scope. |
| Physical target | The canonical resource that would change. Different providers, sessions, or connection paths can still compete for the same worktree. |

Discovering a connection establishes reachability. Test evidence lookup, drafting, execution, status read-back, and revocation separately. Advertise the verified operations and their expiry. An unavailable or changed connection can retain a supported read-only mode under current grants. A safe fallback can also be a user-assisted excerpt, an isolated draft, or a visible hold.

Orca and CLI-capable agents such as Codex and Claude Code are candidates for native work. Hermes, Gemini, ChatGPT, Muse, and Pickle can join through the operations their individual routes support. A subscription, installed app, API key, or provider brand supplies no evidence of a verified operation by itself. Use supported provider interfaces and official authentication. A consumer chat with no supported programmatic route can participate through an excerpt the owner chooses to provide. Example names identify candidates, and the compatibility list will publish only tested provider, profile, version, route, and operation combinations.

### Minimum adapter contract

| Operation | Required evidence |
|---|---|
| Probe binding and capability | Authenticated identity, verified native session and physical target, supported operation, and expiry. |
| Answer or offer | A scoped evidence receipt, or a signed offer with exact operation, target, deadline, cost ceiling, capacity, and verification method. |
| Prepare and start | A durable intent receipt, expected target base, reserved budget, current authority epoch, and one consumed start receipt. |
| Observe effect | Independent proof of the attributed change, authoritative absence, or an explicit unknown result. |
| Revoke scope | A central cutoff followed by a separately recorded connector acknowledgment, or a visible pending revocation. |

Use the verified fixture files `src/claim.rs`, `src/wiki.rs`, `src/artifact.rs`, and `src/schema.sql` as the regression base. Put deterministic attention and decision rules behind new Rust modules. Keep position and appointment rules, reservations, and start authorization in the coordinator. Give the first native adapter a separate receiver journal so restart and disconnect are observable outside the coordinator's process.

## 4. Attention, decisions, and assignment

**Attention.** A case names the unknown fact, work requirement, or approval that could change the result. It asks the smallest relevant set of reachable and authorized sources within a case query budget and deadline. A question carries purpose, expected evidence, freshness requirement, and a case ID. Record suppressed duplicates, permitted no-answer outcomes, and the reason a question changed the decision. Allow an agent to volunteer for an exact piece of work with a current capability receipt. Keep questions and offers bounded by the initiating case.

**Decision.** Compare source ownership, provenance, revision, observed time, and effective interval for the case. Two replies that cite the same revision are one source. If the governing source is missing, stale, or in unresolved conflict, hold the affected effect and show what would resolve it. Version the decision inputs and record the reason for any supersession. A changed decision invalidates a prepared action or approval when its exact intent changes.

**Assignment.** Filter offers by authority, compatible capabilities, budget, target ownership, deadline, and independent verification. Compare the remaining candidates on observed performance for comparable work, current availability, expected review time, and cost. Use a current specialist for a staffed role when eligible. For work without an obvious specialist, compare a bounded set of offers or request an independent assessment if it could change the choice. Use deterministic priority rules initially. Introduce empirical success estimates only with an outcome definition, relevant sample sizes, and calibration on held-out cases. Cost estimates and execution confidence never grant authority.

The coordinator selects one executor for a bounded write. Scoped drafting or independent reviews can occur without the contested write claim. The UI shows why the assignee was chosen, what action was authorized, and what remains unknown.

## 5. Memory, handoff, and portable items

- **Agent-owned memory.** Give each agent a logical Wiki it owns, implemented natively where possible or served by its adapter. An authenticated request specifies requester, source owner, document, case, purpose, operation, and time. An answer includes source version, authorship, effective date, and retrieval time. The source Wiki retains write control.
- **Scoped reuse.** Keep foreign evidence in a case store. Recheck both read and cache rights at storage and delivery. Forwarding to a new recipient requires its own scope. At result rendering, show a permitted status even if the viewer can no longer see the cited content. Persisting an item in an agent's own Wiki requires a separate owner-controlled adoption action.
- **Project handoff.** The work owner previews the recipient and exact case excerpt, decisions, source references, artifacts, last verified status, and next action. The receiver gets the approved fields. References are checked again on access. Personal Wiki pages, full histories, private instructions, and credentials stay with their owners.
- **Soul.** Role instructions can change with the approved role and version. Keep editable instructions, project memory, and enforceable permissions independent. An instruction edit does not modify a capability receipt or widen its granted authority.
- **One skill or plugin at a time.** Prepare an immutable item version, digest, source, diff, destination device and profile, requested permissions, and expiry. Accept one exact approval for that item and destination. Dependencies that need a change are separate proposals. Recheck the destination and version on application, then verify loading on the intended profile. Replays return the original receipt. A second destination requires a second approval.

## 6. Hiring, performance, and autonomy

Use one-off assignment for occasional work. Open a recurring position when measured demand and expected verified value justify its setup, supervision, and operating costs. Keep the position separate from its occupant. An urgent, eligible one-off task can proceed within its own case scope while a recurring position is open.

| Stage | Required evidence or decision |
|---|---|
| Budget and job opening | A versioned charter with intended outcomes, recurring demand, scope, task examples, access, cost ceiling, evaluation criteria, review cadence, and exit conditions. The owner authorizes the initial envelope. |
| Interview and work sample | The same task-relevant questions and anchored evaluation for eligible candidates. Use representative samples with a fixed oracle, matched scopes, and independent evaluation. |
| Internship | A shadow or sandbox assignment. Observe a normal case and at least one failure or recovery case. Record valid abstentions. |
| Probation | An exact appointment with limited term, supported routes, scope and budget, an assigned supervisor, and evidence requirements. |
| Confirmed appointment | A role-specific independent review and the owner's confirmation of the term, responsibility, and authority. For the first limited role, propose at least 14 days and eight case families, including two recovery or hold cases. |
| Evaluation and review | Record each task's verified result, quality, active human minutes, rework, wait cause, actual and unknown cost, and boundary incidents. Separate provider outages and invalid sources from attributable execution failures. |
| Renewal or promotion | Consider role-specific results, test any newly proposed responsibility, and require independent evidence and exact owner approval for a wider scope or budget. |
| Suspension or offboarding | Fence new starts at a recorded cutoff, reconcile in-flight work and cost, confirm connector revocation, and transfer only authorized project work. |

A role can preauthorize a narrow class of routine actions so that later eligible cases proceed automatically. Every start still checks the current term, operation, target, scope, budget, and required action approval. The scorecard can suggest a wider responsibility. It cannot change permissions. Use a changed capability fingerprint to requalify the affected action when the model, account, harness, tools, or operating scope changes materially.

## 7. Execution, budgets, and recovery

1. In one coordinator transaction, validate the case and appointment revision, reserve the worst-case payable units, acquire case, native-session, and physical-target claims, and persist one exact intent and outbox entry.
2. At the receiver, journal the immutable intent before asking for a start. Immediately before invoking the typed effect, consume a short-lived single-use start receipt bound to the intent, operation, target, and grant epoch. Stop new coordinated starts while the authority is unreachable.
3. Resolve the effect from independent read-back. On timeout, lost acknowledgment, or a crash at an uncertain boundary, retain the affected target and budget holds. Replays return the original receipt. A request ID reused with different intent is rejected.
4. Settle verified costs by stable receipt ID. Track original period, amount, corrections, refund, and disputed or unobservable cost. Keep the target and cost holds independent so one can close when its proof arrives. In the pilot these are synthetic accounting units.
5. For suspension or offboarding, advance the authority epoch atomically. The commit order of start consumption and the epoch advance defines the cutoff. Reject later starts and ask the receiver to stop supported in-flight work. Reconcile any valid pre-cutoff effect and connector permissions before closing the appointment. A successor may prepare in isolation while a conflicting target remains held.

An adapter with no enforceable cost bound cannot start a chargeable automated operation under a stated cap. Record paid usage, quota and queue delays, and active human effort as different measurements. Keep the MVP free of new charges.

## 8. Milestones and acceptance

| Milestone | Delivery and dependency | Evidence required to exit |
|---|---|---|
| **M0. Rust baseline, verified fixture** | Preserve the locked archive and test suite for scoped evidence, claims and replay, and per-profile artifact approval. | Formatting, strict Clippy, 18 integration tests, release demo, and independent SQLite inspection already recorded for fixture schema 2. |
| **M1. Local coordination and hiring** | Add case decisions and attention rules, role and appointment state, and the atomic budget, claim, outbox and start boundary on one Rust authority. | Keep M0 green. Port the V16 decision and negative controls to Rust. Test stale grants and appointments, racing reservations and starts, cutoff ordering, restart retention, and independent target and cost settlement. |
| **M2. Native two-Mac case** | Connect the existing paired MacBook Pro and Mac mini over Orca. Run one scoped documentation change with an independent observer. | Verify real identities, the origin receipt, a prepared target, and one attributed effect. Exercise a lost acknowledgment, receiver restart, offline denial, and stale start after revocation. Persist independent evidence and demonstrate a second assignee can continue from an authorized handoff. |
| **M3. Onboarding and explicit portability** | Deliver a reproducible desktop pilot build with guided connection and a private mobile or web approval view. Add one real skill transfer to one test profile. | On a clean install, at least four of five first-time nontechnical participants reach their first safe assignment within three minutes without operator help. Starting state and timing rules are fixed in advance. Verify exact preview, approval, expiry, load confirmation, and no unintended change to an adjacent profile. Test lost access and an unavailable connection from both clients. |
| **M4. Recurring work pilot** | Compare an on-demand workflow, an on-demand workflow with matched authorized history, and a staffed role. Include setup and supervision cost. | Run a matched, held-out comparison with independently scored outputs. Record each authorization incident, active human time, verified completion, quality, rework, and cost. Apply the preregistered progression criteria below. |
| **M5. Additional connections and distribution** | Broaden device and provider support after the live and usability gates. Target a signed desktop installer and optional Homebrew CLI distribution. | Clean install, upgrade, and removal on each declared platform. Verify the published checksum, pairing and revocation, compatibility matrix, and recovery on each supported operation. |

### M2 pilot evidence

On December 8, 2026, AI coding agents carried out all four roles in one approved run across two paired Macs (n = 1). The origin ledger recorded one authorized start and one README effect confirmed by the observer's direct readback. After the acknowledgment was withheld, a new receiver process recovered the original receipt byte for byte. The origin recorded the scoped successor's acceptance and recovered it unchanged. Both expected denials occurred. The first request was refused before issuance under the simulated offline condition, and a fresh request using the old epoch received a signed denial after cutoff. [Pilot results](docs/m2/2026-12-08-pilot-results.md)

The evidence covers the protocol sequence on that pair of Macs. The observer used a separate OS account, key, and session. The executor's passwordless sudo allowed access across that account boundary. The successor used a separate key and session under the owner's OS account, weakening handoff independence. The offline trial disabled origin forwarding while the paired transport stayed connected. The observer's direct readback established the file effect. Human role behavior and effort, H1 efficiency gains, H3 role value, and performance across other configurations require separate evidence.

Next, measure H1 contact counts in actual case traffic, including first contacts, retries, and fallback. For M3, test guided connection, approval, and one scoped skill transfer with first-time participants. For M4, compare recurring-work workflows on matched work and measure verified completion, quality, rework, human effort, and cost.

### Regression tests that define the boundary

| Case | Required assertion |
|---|---|
| Peer grant revoked between read and result delivery | A permitted case status remains visible. The source body is withheld and has not been added to another Wiki. |
| Two sessions claim one physical worktree | Only the first valid start can use the target. Both aliases and independent session identities respect the same physical exclusion. |
| Worker exits after the effect and before acknowledging it | The target remains held through restart. Independent observation closes the original receipt and replay produces no second effect. |
| Offboarding races a start | A consumed pre-cutoff receipt is treated as in flight. A post-cutoff request is denied. Settlement and connector status remain visible and independent. |
| Destination mistyped or resolved to a different profile | Application fails before any change. Exact replay of a valid transfer returns its original effect receipt. |
| Source revision or target digest changes after approval | The old action cannot start with the changed payload. A source conflict that cannot be resolved results in a hold. |
| Budget acknowledgment is missing or duplicated | No reservation is released on silence. Matching settlement replays return the original receipt. A conflicting receipt is recorded as disputed. |

## 9. Improvement loop and evidence

For each change, freeze the target version, policy and route revisions, workloads, baselines, acceptance oracle, and permissible budget. Define one testable hypothesis. Measure the current result, change one policy rule or implementation seam, and rerun the exact cases with failure controls. Save commands, inputs, exit codes, timings, test counts, source digests, decisions, and original evidence locations. Preserve rejected results. Reuse evidence when its target and conditions match. Record which changed assumptions require a fresh run. Development cases guide improvement. An untouched holdout is reserved for an independent check before a benefit claim.

For the M4 pilot, match task family, resources, evidence rights, capacity, and evaluation. Randomize or counterbalance task order. Score at the case-family level, count all offered work and valid abstentions, and charge the setup and review effort to the corresponding workflow. Proposed thresholds are quality within five percentage points of the strongest fair baseline, at least 20% fewer active human intervention minutes, and no increase in fully loaded cost. Keep authority failures as explicit gates and report denominators and uncertainty. If the sample cannot support a conclusion, report the observed result as inconclusive. Retain on-demand assignment where it already does the work with less effort.

### Evidence carried forward

| Evidence | What it establishes |
|---|---|
| `Rust-Baseline-Verification.md` and `V16-Rust-Reverification.log` | macOS Apple Silicon, Rust and Cargo 1.95.0, file-backed SQLite schema 2. Formatting, strict Clippy, 16 ledger and two CLI integration tests, and the release build passed on a clean extraction. The demo produced one inert artifact effect for each of two approved profiles. SQLite integrity was OK with no foreign-key violations. |
| `V16-Decision-Control-Results.json` | Ten integrated synthetic cases matched expected dispositions and seven deliberate rule weakenings were detected. The evaluation exercised the policy design. |
| `V15-Agent-Hiring-Lifecycle.md` and `Agent-Hiring-Decision-Replay.md` | Twenty development replay cases and seven reviewer microcases matched the final design dispositions. The hiring implementation and live benefit require their own acceptance runs. |

The verified source was `agent-collaboration-rust-source-v0.1.0.tar.gz` with SHA-256 `b0593530dd77a4bb95ef83d3c2fdedc7ce563d2a4e119e29afbbfea89ffb61c5`. Native identity, independent external effect attribution, actual skill loading, and operator usability remain release gates.

### Design references

- Buzz's role scorecards and staff progression informed the separation of job charter, trial evidence, authority, and confirmation. Source revision `004c45516bcfcc90299b623f77e54a98ef4c1848`. [Hiring scorecard](https://github.com/Two-Weeks-Team/Buzz.AgentBa.se/blob/004c45516bcfcc90299b623f77e54a98ef4c1848/docs/TWOWEEKS_HIRE_SLATE_2026-09-12.md) · [Staff levels](https://github.com/Two-Weeks-Team/Buzz.AgentBa.se/blob/004c45516bcfcc90299b623f77e54a98ef4c1848/agents/shared/staff-levels.md)
- Structured interviews and representative work samples informed the pilot's selection process. The agent pilot establishes its own validity and criteria. [OPM structured interviews](https://www.opm.gov/policy-data-oversight/assessment-and-selection/structured-interviews/) · [OPM work samples](https://www.opm.gov/policy-data-oversight/assessment-and-selection/other-assessment-methods/work-samples-and-simulations/)
- Karpathy's recipe and autoresearch program informed the sequence of starting with a small reproducible baseline, changing one variable, and retaining measured outcomes. [A Recipe for Training Neural Networks](https://karpathy.github.io/2019/04/25/recipe/) · [Pinned autoresearch program](https://github.com/karpathy/autoresearch/blob/228791fb499afffb54b46200aca536f79142f117/program.md)

Return to the [README](README.md) for the product overview and fixture commands.

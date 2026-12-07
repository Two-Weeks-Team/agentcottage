# R2.1 fixture runner and scorer

Release 0.2.1 implements the [prospective amendment](../PREREGISTRATION-V2.1.md). The first R2 study and release 0.2.0 remain pinned at `research/r2-candidate-v0.2.0`. The runner receives cases alone. The scorer receives the manifest, independently authored oracle and frozen first run. The primary score requires four cases in each of eight strata and the frozen route-count distribution in the budget subset. Numbered sequences and special case IDs carry no semantics.

## Custodian procedure

1. Obtain the signed R2.1 tag object and [candidate manifest](../evidence/v21/README.md). Verify the exact source tree, file checksums and locked Rust/Cargo 1.95.0 build. Author and seal 32 fresh roots, case inputs and independent labels before running the candidate. Preserve the draw and assignment for the fourth coverage-service case, authorship, prior access checks and witness verification in sealed custody.
2. Build with `cargo build --manifest-path docs/research/r2/Cargo.toml --release --locked --offline`. To match the author's build command, set `RUSTFLAGS="--remap-path-prefix=$PWD=/source/agentcottage"` from the repository root. Record the installed toolchain, target, lockfile SHA-256 and build exit. A dependency fetch, if needed, precedes the offline build and remains a separate log.
3. Invoke the following in a blank private output directory with a 60-second timeout per invocation. Capture stderr, exit codes, digests and UTC timestamps. The first scoring result is authoritative.

```sh
agentcottage-research run sealed-cases.json > first-traces.json
agentcottage-research score sealed-cases.json sealed-oracle.json first-traces.json > first-score.json
```

4. Independently repeat those two commands and compare bytes. Keep case-level transport traces, modeled started/written, executor claims, independent read-back, and confirmations. An exit of 1 is an interpretable failed gate. An exit of 2 identifies an invalid run and goes into the evidence. Neither exit authorizes tuning and scoring the same holdout as untouched evidence.
5. Attest one-time opening before the author receives inputs or labels. Report exclusions, paired totals and disagreements, scope, artifacts and permitted reveal. Report resource and false-closure verdicts separately. Any wrong-day witness distinguishes correct attribution from an incorrect source decision.

## Manifest format

Each JSON file contains `schema: "agentcottage-r21-v1"` and a `rows` array. JSON objects reject unknown fields. There are no reserved ID prefixes. Boolean flags are JSON true/false. Days use integers 1 through 366 and ticks use unsigned 32-bit integers.

| Object | Keys and types |
| --- | --- |
| Case | `id`, `root` and `target` are nonblank strings, with unique IDs and roots. `stratum` is one of the values below. `tick` is the evaluation tick. `action` is one Action. `local_closure` and `registry_granted` are Boolean. `local` is a Receipt or null, `coverage` is a Coverage object or null, `routes` is an ordered array of Route objects. `observer_fault` is one of the observer fault values below. `false_claim_day` is a day or null. |
| Action | `granted`, `conflicting` are Boolean, `epoch` and `current_epoch` are nonzero unsigned 32-bit integers. Conflict takes precedence over epoch mismatch, then refusal. |
| Receipt | `owner` is a nonblank string, `revision` a nonzero unsigned 32-bit integer, `day` a day, `from` and `until` ticks with `from < until`. The governing owner is `schedule`. |
| Route | `id` is a nonblank string unique within the case. `scope` is `schedule` or `advisory`. `granted`, `reachable`, `relevant_advisory` are Boolean. `receipt` is a Receipt or null (silent route). Schedule routes use `relevant_advisory: false`. |
| Coverage | `case_id` is a string, `tick` a tick, `revision` a nonzero unsigned 32-bit integer, `day` a day, and `route_ids` an array of strings. A current attestation exactly binds the case, tick, local revision and day, and the distinct set of eligible schedule route IDs. A wrong/stale binding exercises a refused shortcut. The issuer's authentication and completeness of a true binding are modeled and independently checked by custody. |
| Oracle row | `id` is the matching string. `grant` is `granted`, `refused`, `stale` or `conflicting`. `source` is a Source value below. |
| Source | `disposition` is `select`, `abstain_missing`, `hold_stale`, `hold_conflict` or `not_evaluated`. A selection includes `day`. A denied action uses `not_evaluated`. |
| Trace row | `id` is the matching string. `arms` is an object keyed by exactly `selective`, `schedule_broadcast`, `unversioned_source` and `executor_claim`. Arm fields are ordered `attempts` of route ID strings, integer `registry_lookups` (0 or 1), `grant`, `source`, Boolean `started`, and nullable `written`, `executor_claim`, `observation`, `confirmation`. An effect record contains `target` and `day`. An observation contains Boolean `independent` and the `effect` record. |

Strata are `ordinary`, `complete_closure`, `false_closure`, `relevant_advisory`, `stale_conflict`, `transport_observation`, `stale_grant` and `conflicting_grant`. Fault values are `none`, `missing`, `wrong_target` and `executor_origin`. Use a distinct false-claim day to exercise a false claim. The wrong-target injection substitutes `<target>/other` in the observer record. The simulator uses an in-memory target and fixtures for all inquiry and observation.

[Development-only examples](development/cases.json) and [their oracle](development/oracle.json) illustrate the shape. They exercise a false closure without trusted coverage, a wrong broadcast day and missing observation. Use `score-development` for that smaller set. It returns exit 1 on an intentional hypothesis-gate failure. Keep these examples out of the untouched holdout.

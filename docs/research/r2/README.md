# R2 fixture runner and scorer

Release 0.2.0 implements [preregistration v2.0](../PREREGISTRATION-V2.md). The runner receives cases alone. The scorer receives the manifest, independently authored oracle and frozen first run. The primary score requires four cases in each of eight strata. Numbered sequences and special case IDs carry no semantics.

## Custodian procedure

1. Obtain the manifest and tag object recorded in [the evidence register](../evidence/v2/README.md). Verify the signed annotated tag, exact source tree and file checksums. Verify the locked build with Rust/Cargo 1.95.0 and retain the release binary digest. Author and seal 32 novel scenario roots, case inputs and independent labels from the preregistered strata before running the candidate. Keep authorship, prior access checks and circumstance coverage in the sealed manifest.
2. Build with `cargo build --manifest-path docs/research/r2/Cargo.toml --release --locked --offline`. To match the author's build command, set `RUSTFLAGS="--remap-path-prefix=$PWD=/source/agentcottage"` from the repository root. Record the installed toolchain, target, lockfile SHA-256 and build exit. A dependency fetch, if needed, precedes the offline build and remains a separate log.
3. Invoke the following in a blank private output directory with a 60-second timeout per invocation. Capture stderr, exit codes, digests and UTC timestamps. The first scoring result is authoritative.

```sh
agentcottage-research run sealed-cases.json > first-traces.json
agentcottage-research score sealed-cases.json sealed-oracle.json first-traces.json > first-score.json
```

4. Independently repeat those two commands and compare bytes. Keep case-level transport traces, modeled started/written, executor claims, independent read-back, and confirmations. An exit of 1 is an interpretable failed gate. An exit of 2 identifies an invalid run and goes into the evidence. Neither exit authorizes tuning and scoring the same holdout as untouched evidence.
5. Attest one-time opening before the author receives inputs or labels. Report exclusions, paired totals and disagreements, scope, artifacts and permitted reveal. Check that the two wrong-day witnesses distinguish correct attribution from an incorrect source decision.

## Manifest format

Each JSON file has `schema: "agentcottage-r2-v1"` and a `rows` array. Use any nonblank unique string IDs and independent unique case roots. Numeric days are 1 through 366. Action epochs are nonzero. A conflict takes precedence over an epoch mismatch; an epoch mismatch takes precedence over refusal. A granted and reachable advisory route must have `relevant_advisory: true` to be contacted by the selective arm. The bit is explicit permission for that route's advisory evidence to inform this case. Schedule routes use `false`. Each contact consumes one unit. Optional receipts are represented by `null`. Use a false-claim day distinct from the plausible selected day when testing a false claim. Observer faults are `none`, `missing`, `wrong_target`, and `executor_origin`. The wrong-target injection substitutes `<target>/other` in the observer record. No file or network operation runs through the simulator.

Oracle rows name `id`, `grant` and `source`. Grants are `granted`, `refused`, `stale` and `conflicting`. Source dispositions are `select` (include `day`), `abstain_missing`, `hold_stale`, `hold_conflict`, and `not_evaluated` for a denied action. Labels encode the authorized governing truth for each case. No arm-specific source label is supplied. Attribution is evaluated separately from source truth using the actual mutation and eligible read-back. An observed wrong selection can therefore be correctly attributed. Grant checks verify disposition and record unauthorized starts and writes independently.

[Development-only example cases](development/cases.json) and [development oracle](development/oracle.json) illustrate the shape. They exercise both wrong-day directions and missing observation. Use `score-development` for that smaller set. It returns exit 1 on an intentional hypothesis-gate failure. Keep these examples out of the untouched holdout.

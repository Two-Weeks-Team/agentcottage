# Canonical six-arm H2 scorer

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) was pinned at
`983bf4fdee959b73fb6e4bbaf9995473bb37972d`. Implementation
`1c954fce84aff0081ce6529342b08f52b70f7ac2` adds a separate score path
for the canonical Stage 1 H2 cases. The earlier unsigned and signed
linked capture commands and their outputs retain their versions.

The new verifier requires 32 roots in eight strata, six assigned runs
per root, unique targets, and exactly one oracle and contact record
per run. It validates the twelve fixed budget directories and the
canonical budget condition. The broadcast and both ablations must
supply the same ordered schedule endpoints, contact outcomes and
shared reply digests. The executor-claim ablation must preserve
broadcast source, authority and start outcomes. The broker signs the
contact records, and role-specific signatures bind each launcher and
observer receipt to the private roster, pinned oracle and assignment.

The report preserves each case and arm with its verified or unresolved
audit, and reports source, attribution, intended confirmation, grant,
and execution safety separately. The executor ablation shows its
raw explicit confirmation claim. An unsupported and missed
confirmation on the same case is one exact disagreement. An
unresolved audit retains the source and known start and grant results.

| Public synthetic control | Observed scorer result |
| --- | --- |
| Complete 192-assignment layout | All gates passed under the assigned fixture observations. Broadcast selected the exact source on 32/32 and the unversioned ablation on 31/32. |
| Raw executor claim of 80 against an intended and audited 81 | One exact confirmation error with both unsupported and missed diagnostic flags. Broadcast had zero errors. |
| Candidate selected 81 and the fixture wrote 80 | Correctly attributed the observed day-80 effect. The intended day-81 effect stayed unconfirmed. |
| One failed independent audit | Retained all 192 assignments and returned an inconclusive effect and safety verdict. |
| Unauthorized start with a different unresolved audit | Retained the proven failure with the missing effect gate still inconclusive. |
| Incorrect independent report about the wrong-day write | The corresponding full-policy attribution gate failed. |
| Substituted reply digest, foreign condition, missing assignment or changed oracle | Each exited 2 with empty stdout. |

Exit 0 records a passed development gate. Exit 1 retains scoped
failure or incomplete audit evidence. Exit 2 rejects mismatched
inputs before scoring. The whole generated fixture and output replay
byte for byte. The earlier signed and unsigned linked probes also
match their retained bytes. [Outputs and signed inputs](first.tar.gz) ·
[Verification](verification.log)

The roles, keys, observation times, arms and process receipts in the
new six-arm probe are synthetic. The comparator is an interface test
double with no independent policy claim. Transport and billing still
require linkage to an authenticated, independently complete physical
attempt ledger. Real capture, study execution and untouched custody
remain due, along with the empirical M2 and H3 gates.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0 from
the exact evidence head.

```sh
study=docs/research/development/canonical-h2
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
timeout 60 python3 -B "$study/probe.py" "$bin" "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```

# Signed H1/H2 capture admission

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) was pinned at
`a52be134e51a07d7b3ece940e15cb690d58b1431`. The implementation is
`0eb02b4f425c8629ab2fc0259d5e2c2adb0c6044`. The development command
accepts a private, separately pinned plan, observations, signer roster
and signatures. It checks the canonical oracle commitment before
scoring and admits each role's statement under a distinct enrolled key.

The broker signature covers the raw cell content and the recorded cost
capture. Each per-run launcher statement binds the arm, root, case, run,
target, source decision, authority and captured execution and runtime
process outputs. The separately signed observer statement binds the
same assignment to the independent audit disposition, attempt time
and exact receipt string. Verify the attempt under the committed
half-open interval, retain declared failures as unresolved, and require
one complete signed receipt set per assignment before invoking the
existing reconciliation and grading path. The private roster nonce
binds an attempt instance. The custodian controls the expected roster
pin and keeps the oracle out of the role signers' input.

| Public two-arm control | Verified disposition |
| --- | --- |
| 24 assigned runs, 49 role signatures | The H1 and H2 grades matched the previous linked scorer. |
| Candidate and broadcast | H1 contacts stayed at 18 and 26. |
| Known injected wrong-day effect | The correct day-81 selection and actual audited day-80 effect remained distinct. |
| Unresolved audit | The scorer retained the assignment without audited effect credit and exited 1. |
| Twelve authentication and coverage controls | All exited 2 with empty stdout. |

Controls cover jointly changed meter provenance, changes to the exact
launcher and observer receipts, rehashed oracle changes, cross-run and
cross-role substitution, a replacement attempt nonce, valid signatures
outside the audit interval, missing or duplicate receipts and an aliased
observer key. The exact archived targets' preparation and old linked
reports reproduce separately. [Signed inputs and outputs](first.tar.gz) ·
[Verification log](verification.log)

The signatures use public test keys and retained fixture process
records. The time values are synthetic. The program verifies a signed
claim about a scoped attempt and its bytes. Real measurement needs
independent proof of identity, grant, when each process and read-back
occurred, and what was captured. The launcher signature preserves its
reported runtime process output. Separate enrollment and attributable
capture still determine whether that process was independent. The
full four-arm executable, per-contact authenticated cost joins, clean
custody and native M2 and H3 remain open.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0 from
the exact evidence head.

```sh
study=docs/research/development/signed-linked-capture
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

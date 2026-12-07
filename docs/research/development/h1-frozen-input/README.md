# Frozen R2.1 subprocess input evidence

Development evidence · 2026-12-08

The [prospective freeze](PLAN.md) begins at `0ba03d3`, with the
phase substitution controls at `b8a9b76` and the stopped control
at `3859cc0`. The implementation is
`e323c92fce823060d366195d3eb92d2bf7eb476e`. It extends the reviewed
[inquiry-only scorer](../h1-source-admission/INQUIRY-SCOPE.md).

The public driver executes the historical binary unchanged and loads
the exact historical Python adapter. It captures each raw case
manifest, stdout, stderr and exit where the adapter invokes the
binary. In the signed observer bundle, the verifier joins the exact
startup directory, admitted request and reply bytes to each expected
invocation. It reconstructs the canonical input bytes from neutral
startup, literal normalized registry coverage and the allowed
reached route receipts. It verifies the phase sequence, selected arm,
case, grant and dispatch plan before using the recorded terminal
source. Each raw child stdout contains four legacy arm rows. Its runtime
fields describe the frozen model. The source verifier uses only the
assigned arm's inquiry fields. Child invocations, modeled arm rows
and addressed contacts remain separate counts. Independent adapter
accounting at `405905e` documents those distinctions.

| Public registry condition | Frozen selective contacts and phases | Frozen schedule-only contacts and phases |
| --- | --- | --- |
| Stale literal tick | One registry and three schedule contacts. Directory, registry and routes invoked. | Three schedule contacts. Directory and routes invoked. |
| Current matching claim | One registry contact. Directory and registry invoked. | Three schedule contacts. Directory and routes invoked. |
| Unrecorded registry response | One charged registry contact. Directory invoked, and the adapter stops with an unresolved source. | Three schedule contacts. Directory and routes invoked. |

The three conditions capture six frozen sessions and twelve actual
subprocess invocations. Each scoring bundle uses those two observed
frozen transcripts alongside 46 generated assignments. The stale
condition retains 97 confirmed fixture contacts overall. The matching
and stopped conditions each retain 94. These totals include companion
transcripts. No operational efficiency estimate follows from them.

A signed change to a route receipt or registry tick in a child input
with unchanged authenticated replies withheld the report. A foreign
binary digest, unexpected phase and invocation after an unrecorded
response also withheld comparison and retained their independently
recorded costs. The [first archive](first.tar.gz) retains the phase
receipts, signatures, inputs, stdout, stderr and exits in the valid
and refusal controls. [Summary](summary.json) · [Verification](verification.log)

The tests verified the historical project key and tagged source, all
17 signed manifest entries, the pinned release bytes and the pinned
adapter bytes. The new source gate is inquiry-only. Actual authority
over the launched binary, independent operators and observers,
capture completeness, the independent comparison arm, fresh case
custody, paired M2 and human H3 remain open.

## Reproduce

Use macOS, Rust/Cargo 1.95.0, Python with cryptography 48.0.0 and the
tracked historical objects. A retained signed local release can be
used after checking its exact digest.

```sh
study=docs/research/development/h1-frozen-input
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference" "$out/frozen"
git archive 4a54d16 -- docs/research/r2 docs/research/PREREGISTRATION-V2.1.md \
  docs/research/evidence/v21 docs/research/evidence/v2/allowed-signers | tar -xf - -C "$out/frozen"
tag=c5bff0b55be6e37261740082b231c78c7b152300
test "$(git rev-parse "$tag^{}")" = 4a54d16c42006f2ffdcbcfb36e419efa0b325f38
git -c "gpg.ssh.allowedSignersFile=$out/frozen/docs/research/evidence/v2/allowed-signers" verify-tag "$tag"
(
  cd "$out/frozen"
  shasum -a 256 -c docs/research/evidence/v21/R21-SHA256SUMS
  RUSTFLAGS="--remap-path-prefix=$(pwd -P)=/source/agentcottage" \
    timeout 60 cargo build --locked --offline --release --manifest-path docs/research/r2/Cargo.toml
)
git show 6a0da4f:docs/research/development/r21-projection/projection.py > "$out/projection.py"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 55 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" \
  "$out/frozen/docs/research/r2/target/release/agentcottage-research" "$out/projection.py" \
  docs/research/development/h1-transport-coverage/dispatch-first.tar.gz "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```

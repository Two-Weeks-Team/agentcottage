# Signed common broker replies

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) precedes implementation
`fcb9bf1af4c0bf62f1dcebae976d1016c76dd5d4`. The signed development
entry point validates the request and endpoint roster pins supplied
by the launcher. A signature binds the exact raw request, roster and
inner reply bytes. The request includes the scope, sequence, channel,
endpoint and nonce. The enrolled endpoint signs delivered and empty
responses. A distinct enrolled observer signs timeout and unrecorded
outcomes. The pre-existing normalizer then projects valid responses
into the same public policy fields.

Five valid controls matched the prior decoder's projection exactly.
The registry control verified preservation of literal case ID, tick,
revision, day and route order. A foreign registry signature withheld
coverage and allowed fallback. Nine invalid controls returned exit 2
with no output. The Rust unit test also rejects a roster that assigns
the same key to different endpoint actors.

The paired replay exercised 58 signed replies from actual requests
made by the current development runner or frozen R2.1 policy. The
frozen release and projection SHA-256 matched their prior pins. The
signed replay matched the current modeled-origin replay byte for byte.
The historical archive preceded two additional registry-empty controls
in `82632ee`. The initial all-byte comparison surfaced those extra
rows. Excluding just those two new controls reproduced every byte of
the old archive. Both current replays retain both controls.

[Probe and paired outputs](first.tar.gz) · [Verification](verification.log)

The trial used public fixture keys and no sealed inputs. External
proof of who controls enrolled keys, equivalent access across all four
arms, dispatch and charge capture, unique nonce consumption, and audit
of the completed experiment still need their own evidence. Signature
verification establishes a binding to the enrolled key. It does not
establish truth of the statement or actual field reliability.

## Reproduce

Use macOS, Rust and Cargo 1.95.0 and Python with cryptography 48.0.0.
Run from the exact evidence head. Verify the historical executable and
projection using [the crossed replay](../h1-crossed-integration/README.md),
then set `frozen_binary` and `projection` to those absolute paths.

```sh
study=docs/research/development/signed-broker-reply
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
timeout 60 python3 -B "$study/probe.py" "$bin" "$out/probe"
timeout 60 python3 -B "$study/rehearse.py" "$bin" "$frozen_binary" "$projection" "$out/paired"
diff -qr "$out/reference/probe" "$out/probe"
diff -qr "$out/reference/paired" "$out/paired"
```

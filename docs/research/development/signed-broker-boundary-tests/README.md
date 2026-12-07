# Signed broker frame boundary review disposition

Development evidence · 2026-12-08

The exact-head review of draft PR #25 at
`11399d17072849504ce3c9c499000198b1b8e955` verified the original 17
manifest entries, all 58 signed dispatches, and both replays. It found
zero Critical and Important issues and requested two Minor refinements.
This [prospective correction](PLAN.md) was pinned at
`5ead28c35d99c544ea335301bc9a628c01cdbf06` before implementation
`a5e68292d42493f01f058e91942976976deed4fe`.

The signed and bare response decoders share a 1,048,576-byte decoded
frame limit. The fixed signed wrapper is capped separately at six
encoded bytes per frame byte plus 512 bytes for fields and delimiter.
The shared decoded bound is applied again inside the wrapper.

| Control | Result |
| --- | --- |
| The exact 1,048,576-byte decoded frame includes escaped whitespace in a 2,097,173-byte envelope | Signed and bare paths projected the same result. |
| A 1,048,577-byte decoded frame | Both paths exited 2, with empty stdout. |
| A 6,292,445-byte encoded wrapper | The signed path exited 2, with empty stdout. |
| The same signer and endpoint under a newly pinned roster | The previous signature failed. |
| An enrolled alternate channel with the same endpoint, key and inner frame | The previous signature failed and the registry withheld coverage. A signature bound to the registry request succeeded. |

The original direct and paired evidence replays matched byte for byte.
The boundary controls also reproduced in a fresh archive. The generator
constructs each full input deterministically. The retained archive
contains the request, roster and process result with the envelope
digest for each case. [Exact control results](first.tar.gz) ·
[Verification](verification.log)

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0. The
[original signed development evidence](../signed-broker-reply/README.md)
provides the frozen release and bridge provenance.

```sh
study=docs/research/development/signed-broker-boundary-tests
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 60 python3 -B "$study/probe.py" "$out/target/debug/agentcottage-research" "$out/boundary"
diff -qr "$out/reference" "$out/boundary"
```

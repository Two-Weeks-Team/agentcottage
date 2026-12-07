# H1 cost admission correction

Development evidence · 2026-12-08

The original signed fixture run remains at
`c958bf3a64e6be1fd8b705a604877a634d52ead2`.
The correction plan was committed at
`1aaaaa47a2510d973ac9a7b5680b0d8f91c589d4` and expanded after review at
`09040c0538d9c73b46869ca41605e1fefa8bea54`.
The corrected implementation is
`6d06952af38c54a5049016bacde4a5dd5e0c0300`.

The v2 meter signature binds each request to its assigned run as well
as its request digest, nonce and physical charge. The same-root
cross-profile relocation accepted by v1 now refuses before scoring.
The independently signed meter index is joined by event identity.
The launcher provides the order used to reconcile the policy ledger.

Authenticated scoring validates every submitted profile against the
frozen root and arm matrix and the ledger rules. A jointly shortened
matrix or an allocation omitting the payer exits 2 with empty stdout.
An entirely absent profile and a complete submission from the three
available arms retain their planned inconclusive dispositions.

| Corrected public control | Result |
| --- | --- |
| Full grid | 144 profiles and 13,824 charges. All 99 designated primary profiles pass in the generated fixture. |
| Partial grid | All 144 profiles retained. The first candidate cell charges 18 versus 26, including its preparation timeout and retry. The second retains 17 and remains inconclusive after an unrecorded reply. |
| Candidate terminal absent | The same 17 charges remain visible, the affected root is explicitly unresolved, and the comparison is withheld. |
| Broadcast terminal absent after an unrecorded reply | The frozen route prefix is verified, 24 broadcast charges are retained, and the comparison is withheld. |
| Independent comparator unavailable | The three supplied arms are retained and the profile remains inconclusive. |
| Reversed meter index | Profile reports match the original ordering byte for byte. |
| 15 invalid submissions | All exit 2 with empty stdout, including relocated charges, altered meter run, shortened policy matrix and omitted payer. |

The [v1 counterexample](red.log) and [v2 pre-fix semantic failure](semantic-red.log)
record the regressions before correction. The [first corrected replay](first.tar.gz)
preserves the positive and refusal records under the corrected implementation.
The complete grid's input pins and result are retained. The replay regenerates
its larger input bundle. The [clean-archive log](verification.log) records the
corrected replay and byte comparisons with the original v1 evidence, the
earlier H1 three-arm score and the corrected H2 isolation replay.

The signatures, fourth arm and charges in this evidence are generated
development controls. A sealed comparison still requires an independently
operated comparator, authenticated transport and complete capture, trial-wide
nonce custody, and untouched independent case custody. Native M2 and live
H3 remain open.

## Reproduce

From the exact evidence head, use Rust and Cargo 1.95.0 and Python with
cryptography 48.0.0. The archive includes synthetic keys only.

```sh
study=docs/research/development/h1-cost-run-binding
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
timeout 60 python3 -B "$study/replay.py" "$bin" "$out/replayed"
diff -qr "$out/reference" "$out/replayed"
```

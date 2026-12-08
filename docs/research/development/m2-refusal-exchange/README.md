# M2 exact refusal attribution on a local fixture

The first disposable run produced two different executor-signed requests against the same revoked preparation. The two owner-signed refusal envelopes were byte-identical. Each native refusal verified the revoked epoch. A separate observer-role signature bound the exact preparation, request and refusal bytes and a distinct expected attempt to the same anchor and signer pins. Both bound exchanges verified. [First capture](evidence/first-capture.json) · [Oracle](oracle.json) · [Source pins](pins.json)

The seven refused controls cover missing observer evidence, a transplanted request, a changed attempt, the same refusal JSON with different bytes, an owner signature in place of the observer, a correct observer in the wrong signature namespace, and an owner-signed request accompanied by a valid observer signature. OpenSSH separately verified six native signatures and both observer signatures in the retained first capture. The two requests and the independently bound statements remain distinct even when a single byte-identical native refusal can answer both. [Stable results](evidence/first.json) · [Separate signature audit](evidence/first-audit.json)

Before revocation, the real wire library applied one append to a temporary target, obtained observer read-back, settled and recorded successor acceptance. The two subsequent refusals retained the same target bytes and both original recovery receipts. The enrolled roles and authority in this check are disposable fixture identities and journals. The observation signature records the local API exchange and uses a separately scoped development namespace. Its live equivalent requires independently authorized, authenticated capture of the corresponding transport and exact attempt. Terminal offline disposition, paired execution, actual observer read-back and the successor's authenticated return remain open. [Previous refusal scope finding](../../evidence/independent/m2-expiring-request/README.md)

## Reproduce

The cases and oracle were frozen at `624947610762a2a9d679c130a992cbf0b01b21d4`. The first test with an empty verifier failed on the expected positive, Cargo exit 101, at `094213531392170098c573bf24d4d9fab927a536`. The first green probe and the exact clean replay code are pinned at `f3e57d8d585bf3b50e119763520348eef822340e`. All 23 locked tests passed in the clean replay. The stable test and signature-audit reports reproduced byte for byte. Generated fixture keys, request identifiers and times vary across new captures. The archived first packets contain public signers and signatures. [Red](evidence/red.log) · [Green](evidence/green.log) · [Clean archive commands and exits](evidence/archive.log) · [SHA-256 manifest](SHA256SUMS)

Use Rust/Cargo 1.95.0, Python 3.12.4 and the local OpenSSH `ssh-keygen`. The harness copies only the exact M2 crate into scratch, verifies its pins, appends the two test fragments, then runs the locked offline test suite and separate signature audit.

```sh
set -eu
lane=docs/research/development/m2-refusal-exchange
repo="$PWD"
scratch=$(mktemp -d)
git archive f3e57d8d585bf3b50e119763520348eef822340e -- "$lane" > "$scratch/lane.tar"
tar -xf "$scratch/lane.tar" -C "$scratch"
exact="$scratch/$lane"
bash -x "$exact/replay.sh" "$repo" "$scratch/replay"
cmp "$exact/evidence/first.json" "$scratch/replay/summary.json"
cmp "$exact/evidence/first-audit.json" "$scratch/replay/audit.json"
(cd "$lane" && shasum -a 256 -c SHA256SUMS)
```

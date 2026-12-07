# Independent signed broker reply review

Project-internal development verification on 2026-12-08. The prospective plan is `d10bf5a02ea96bbe5e364634b48ee58365d003b1`, implementation is `fcb9bf1af4c0bf62f1dcebae976d1016c76dd5d4`, and the exact evidence head is `11399d17072849504ce3c9c499000198b1b8e955`. The implementation and evidence heads have identical Rust sources. The review used project fixture keys and archived development records. [Commands, exits and machine-readable results](receipt.json)

## Findings

- All 17 source manifest entries matched. Clean archived R2, M2 rehearsal and H3 feasibility crates passed 65, 19 and 28 locked offline tests respectively. Formatting, strict Clippy and the candidate build exited 0. The frozen R2.1 tag verified against the pinned allowed-signers file. All 17 historical manifest entries matched, and the rebuilt binary and separate projection matched their pinned SHA-256 values.
- Two replays each matched the archived probe and paired output byte for byte. The 15 focused controls comprise five valid projections, one registry origin refusal with null coverage and fallback, and nine exit-2 refusals with empty stdout. The paired rehearsal exercised 58 recorded, charged fixture dispatches. Its signed and current modeled-origin results were identical. Omitting exactly the two later registry-empty controls also reproduced the earlier projection bytes.
- The admitted endpoint signs delivered and explicitly empty responses. A separately enrolled observer signs timeout and unrecorded responses. The request pin binds the scope, sequence, channel, endpoint and nonce. Ordinary route signature failure stops, and a registry origin refusal withholds coverage. The valid registry projection preserves the literal case, tick, revision, day and route order.
- Seven additional controls reproduced twice. Exact replay and a harmless single-line change to the outer envelope preserved the projection. Changing the raw request or roster and passing its new pin still invalidated the old signature. Changing only whitespace in the inner reply also invalidated the signature once the outer envelope conformed to line framing. Each emitted exit 2 and empty stdout. The initial control emitted multiline outer JSON and reached a framing refusal. Its assertion exited 1. Both that result and its original expectation are retained. [Initial expectation](binding-initial-oracle.json) · [Initial result](binding-initial.json) · [Revised expectation](binding-oracle.json) · [Revised result](binding-first.json)

The replayed acceptance establishes that this CLI is a stateless verifier. Operational admission still needs independently recorded nonce issuance, a once-only consumption record and durable linkage to the charged physical attempt, including missing and failed observations. Enrolled key control, custody of actual signed responses and witness read-backs, source truth, equivalent access for all four arms, and independent capture and review are separate prerequisites. The frozen historical studies, live H2 observation, paired M2 and human H3 gates retain their existing status.

## Reproduce

Use macOS arm64, Rust/Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0. The [archived replay script](replay.sh) extracts only the named development paths and sanitized historical controls into a new scratch directory. The original scratch directory is `/private/tmp/agentcottage-signed-broker-review.CpE8FK`. The source manifest SHA-256 is `b82a911a2f8b2a9f980c0113b6e7cc3d21bc9f7709156840716849110c64df6c`. The source evidence archive SHA-256 is `adc82288881915d8bd4d4dc0fc00f4d14359f0caf487026d5dbfd857eda9bd4f`.

```sh
set -eu
study=docs/research/evidence/independent/signed-broker-reply
scratch=$(mktemp -d)
cp "$study/replay.sh" "$scratch/replay.sh"
bash "$scratch/replay.sh"
bin="$scratch/current/docs/research/r2/target/debug/agentcottage-research"
python3 -B "$study/binding_controls.py" prepare "$scratch/reference/probe/signed-route" "$scratch/binding-inputs"
cmp "$study/binding-oracle.json" "$scratch/binding-inputs/oracle.json"
for pass in first second; do
  timeout 10 python3 -B "$study/binding_controls.py" replay "$bin" "$scratch/binding-inputs" \
    b4bf68d280178dad8c0bb2de86a0920bdb2aa03d6dbb794d2baf14ef745a6625 "$scratch/binding-$pass"
  cmp "$study/binding-first.json" "$scratch/binding-$pass/observed.json"
done
shasum -a 256 -c "$study/SHA256SUMS"
```

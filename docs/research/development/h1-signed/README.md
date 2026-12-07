# Signed H1 coverage and snapshot binding

Development evidence for the loss-tolerant H1 route mix. The
[pre-run contract and oracles](PLAN.md) were first pinned at `2163eea`.
The observed candidate is `fdc97a4d538de3aa8276651fbbcb234aa271d9c7`.
The original R2, R2.1 and resilient v1 outcomes retain their historical
pins. This run used public, predictably seeded test keys and fixtures.

## Wire and runtime behavior

The new `run-resilient-signed-development` entry point separately pins
the fixture manifest and the trust manifest by SHA-256 and retains both
digests in the emitted trace. The trust manifest identifies three enrolled
role references and distinct keys, and contains case-specific snapshot
commitments and their authority references. The verifier rejects duplicate
roles, actors or keys, weak keys and noncanonical key encodings. Keys and
signatures use lowercase hex. It uses strict Ed25519 signature verification
and accepts prime-order witness keys. [ed25519-dalek 2.2.0 verification](https://docs.rs/ed25519-dalek/2.2.0/ed25519_dalek/struct.VerifyingKey.html#method.verify_strict)

An attachment contains its witness role and signature. Its signed bytes
are the compact UTF-8 JSON encoding of a single coverage statement without
a trailing newline. Fields appear in this exact order:

```text
domain, profile, trust_sha256, case_id, root, target, snapshot_sha256,
tick, valid_from_tick, expires_at_tick, grant_epoch, revision, day,
schedule_routes
```

The domain is `agentcottage.h1.complete-coverage.v1`. The verifier
constructs the expected statement using the pinned profile, current case,
local receipt and full eligible schedule directory in dispatch order.
The trust pin binds the witness roster as well as the snapshot commitment.
The snapshot lease is half-open. Only witnesses from authorized ordinary
responses the policy has actually queried can contribute. An admissible
newer or top-revision conflicting receipt prevents closure. The
[cross-language fixture encoder](make-fixtures.py) signs the same byte
format using Python cryptography 48.0.0.

## Observed evidence

The fixed 12-root mix stayed 12/12 exact throughout all 48 signed relay
and witness-erasure crosses. With a signed pair on the backup route after
a first proof miss, zero, one and two misses used 16, 17 and 18 route
contacts against 26. Three and four misses took 19 or 20. These are
ordinary route totals. The rate calculation still requires charging
attributable proof work through [the request auditor](../h1-ledger/README.md).

| Targeted probe | Observed behavior |
| --- | --- |
| Two valid signatures on the expected commitment | Candidate accepted the second-route pair where the first route had no attachment. |
| Copied or relabeled role, wrong snapshot, expired commitment, wrong directory order or grant epoch | Insufficient eligible proofs. The candidate completed authorized schedule inquiry. |
| Denied action or proof on an ungranted route | No denied inquiry and no verification of that route's attachment. |
| A signed statement contradicted by a current receipt | The receipt forced onward inquiry and the correct source was found. |
| Two knowingly false signatures on the exact commitment | The candidate selected day 80 although the full source data favored day 81. It still independently attributed the actual day 80 effect. |

The two-case [signed CLI trace](cli-first.json) replayed byte-for-byte and
produced the same ordered requests and proof-use flags as the
[prior development meter case](../h1-ledger/README.md). The audited totals
were seven candidate contacts and eight broadcast contacts, including the
separately metered pre-run refresh. The two-case audit has no twelve-root
budget verdict. A mismatched trust pin exited 2 with empty stdout.

The signatures demonstrate agreement on the pinned snapshot digest and
scope. An independently established source of truth, proof of actor/key
enrollment and control, and evidence that each honest witness checked the
complete immutable authorized snapshot remain required. The ledger also
needs independently attributable capture and completeness. The sealed
comparison, native M2 experiment, and real H3 work remain open.

## Reproduce

Run from a clean archive of this evidence revision with Rust and Cargo
1.95.0. Matched input fixture regeneration additionally needs Python
cryptography 48.0.0.

```sh
shasum -a 256 -c docs/research/development/h1-signed/SHA256SUMS
cargo test --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  signed_coverage -- --nocapture --test-threads=1
result_dir=$(mktemp -d)
sh docs/research/development/h1-signed/replay.sh "$result_dir"
cmp "$result_dir/first.json" docs/research/development/h1-signed/cli-first.json
```

Four test assertions failed on the initial scaffold and the four tests
passed on the final candidate. The clean archive ran 26 R2, 18 local M2 and
20 H3 tests with locked offline dependencies, format and strict Clippy.
The signed profile, independently encoded fixtures, CLI outputs and prior
public R2.1 traces all replayed. Historical ledger and figure manifests
remain valid at their respective pinned evidence heads.
[Red log](red.log) · [Green log](green.log) · [Signed profile](signed-profile.tsv)
· [Exact-head verification](verification.log)

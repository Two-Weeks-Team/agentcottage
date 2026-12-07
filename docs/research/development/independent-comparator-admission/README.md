# Independent comparator startup evidence

Public synthetic qualification · 2026-12-08

The [prospective plan](PLAN.md) adds a submission contract to the
[proof-free startup gate](../h1-cold-start-admission/README.md). It leaves
policy design, execution, inspection and tuning with the separately
authorized comparator owner. The public rehearsal used declarations
with disposable role keys and synthetic artifact commitments over
previously archived fixture data. It had no independently operated
comparator process.

| Submitted evidence | Check in this qualification |
| --- | --- |
| Frozen candidate-owner, comparator-operator and launch-observer roster | Match the committed roster digest. All three actor labels and public keys must be distinct and disjoint from the other inquiry, broker and effect signers. |
| Comparator policy and adapter commitments | Match the two digests in the joint plan on each startup row. Operational review still needs to verify the actual artifacts. |
| Exact assigned startup | Match the independent run, condition profile and public case to the signed physical assignment. Parse the exact neutral directory at its approved pin, using the proof-free directory parser. |
| Isolation declaration and originating terminal | The operator and separate launch observer sign the same literal startup declaration and source-terminal digest under separate role statements. The signed exact source-capture snapshot binds the admitted common broker and transport evidence. |
| Joint result | A missing or rejected comparator leaves affected H1 comparisons withheld. Independently admitted charges and effects remain available. |

The new command is
`score-h1-h2-crossed-comparator-startup-development`. It uses the
common crossed composition inputs and appends the comparator
observations file and its SHA-256 pin. Its signed joint plan binds
that capture, the common oracle and condition, the comparison
roster and the independent policy and adapter commitments.

Each receipt includes its run, profile, case, literal directory,
policy and adapter digests, terminal digest and the
`proof_free_directory_and_broker_only` isolation declaration.
The operator and observer sign canonical role-bound statements
over that receipt, the common plan digest, comparison roster
digest and admitted source snapshot digest, under
`agentcottage.h1.comparator-startup-signature.v1`.
A terminal emitted through the preload interface conflicts with
the startup declaration. Actual history, extra channels, memory
and process isolation facts require observation under the approved
operating setup.

## Observed fixture results

The complete declaration sample attests 12 comparator rows
separately from the 14 supported observed candidate and frozen
startups. The other unsupported startups leave all 99 primary
profiles inconclusive. The missing row stays withheld. Five other
controls supply a wrong directory, a different originating terminal,
a changed frozen policy, swapped role signatures or an explicit preload
interface conflict. Each affected case stays withheld. The change to
the common policy commitment withholds all 12. A source-observer role alias with a
valid fixture signature is rejected. A substituted capture pin
and the prior effect-signature domain exit 2 with no score output.
All scored controls retain 98 attempts and 48 effect assignments.

The external prerequisites remain an authorized independent policy
owner and witness, a pinned executable and adapter actually run
under equal verified rights, and fresh independent holdout
custody and operation. The effect fixture, native M2 and real H3
retain their existing evidence scope.

## Reproduce

Use Rust and Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0.
The input archive and verifier are covered by the pinned manifest.

```sh
set -eu
stage=docs/research/development/independent-comparator-admission
out=$(mktemp -d)
shasum -a 256 -c "$stage/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$stage/replay.py" "$out/target/debug/agentcottage-research" "$out/replay"
mkdir "$out/reference"
tar -xzf "$stage/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$stage/summary.json" "$out/replay/summary.json"
```

[Exact signed fixture inputs and outputs](first.tar.gz) · [Summary](summary.json)
· [Verification log](verification.log)

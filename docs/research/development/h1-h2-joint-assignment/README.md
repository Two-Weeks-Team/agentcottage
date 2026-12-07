# Shared inquiry and effect capture

Public synthetic qualification · 2026-12-08

The H1 and H2 records share one 48-run assignment covering 12 roots
and four fixture arms. The plan binds each run's arm, root, directory
and governing source to its own disposable effect target. The replay
writes the map, effect oracle and role roster before launching fixture
jobs. The effect launcher signs the exact H1 terminal string, authority
input and process receipts. The separate effect observer signs a
read-back receipt for the same scope. Its key and actor label differ
from all enrolled H1 fixture roles and the other effect roles. The
signatures authenticate the supplied synthetic captures. The fixture
coordinator controls the public test keys and local child processes.

The H1 input uses the disclosed stale-registry profile from the
[ASCII archive](../h1-frozen-input/README.md#reproduce). The
four-arm inquiry observations include two original frozen R2.1 child
sessions and 46 synthetic companions. This replay starts 48 fresh
isolated executor subprocesses, with a separate process for each runtime
and audit read-back. One audit calls the reader in an unmarked fixture
directory to exercise the observation failure path. This profile and the
previous [canonical H2 study](../canonical-h2/README.md) have different
assignments. The canonical H2 evidence has its own comparison.

| Evidence | Observed result |
| --- | --- |
| H1 inquiry | 97 authenticated charges. The candidate used 18 contacts against 26 schedule broadcast contacts, a 30.8% reduction in this single supplied profile. Each arm was 12/12 source-exact. The full 144-profile H1 disposition stayed inconclusive. |
| H2 grants and effects | 48/48 source and execution-grant decisions matched their labels. There were 31 starts, 29 verified writes, 18 verified absences, and one unresolved read-back. The stale execution grant refused before start. |
| Wrong-day attribution | The candidate selected the correct day 80. The writer stored day 79 and the independently invoked audit retrieved its bytes from the assigned target. Actual attribution identified day 79. Intended confirmation remained absent. |
| Confirmation and audit | The executor claim without a write counted as unsupported. A separate silent executor produced a verified write and missed confirmation. The unresolved audit retained its start and declined an effect grade. |
| Adversarial controls | A re-signed equal-decision terminal with an extra byte passed the standalone H2 capture gate but failed the shared gate. The shared gate also rejected a wrong arm, reused target, missing signed capture, changed governing label, role alias and cross-run observer signature. A counterfactual signed unauthorized-start receipt was scored as a violation even with the unresolved audit. |

The shared scoring command exited 1 with the admitted partial result.
Each of the seven integrity controls exited 2 with empty score stdout.
The counterfactual control modifies an execution receipt in memory and
re-signs it with public test keys. Its observed target receipts still
come from the original authorized fixture calls.

## Reproduce

Use a fresh scratch directory on macOS. The recorded tools were Rust
and Cargo 1.95.0 and Python 3.12.4 with cryptography 48.0.0. The
[verification log](verification.log) records the clean candidate
archive, exits, historical replays and byte comparisons. The
[checksums](SHA256SUMS) apply from the repository root at this evidence
head. The replay reads the already disclosed synthetic archive, sees
no separately sealed cases, and writes only to its scratch directory.

```sh
set -eu
study=docs/research/development/h1-h2-joint-assignment
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
timeout 60 cargo build --offline --locked --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
timeout 55 python3 -B "$study/replay.py" "$out/target/debug/agentcottage-research" \
  docs/research/development/h1-frozen-input/first.tar.gz "$out/replay"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
diff -qr "$out/reference" "$out/replay"
cmp "$study/summary.json" "$out/replay/summary.json"
```

The archive retains the raw disposable job and read-back receipts,
all shared command inputs and exit channels, the standalone control,
and the pre-execution commitments. The fresh sealed H1/H2 study still
requires an independently assigned comparator and authenticated
operating capture. Native two-Mac execution and the real H3 study
remain open.

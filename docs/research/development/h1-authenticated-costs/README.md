# Authenticated crossed H1 cost admission

Development evidence · 2026-12-08

The [prospective plan](PLAN.md) is pinned at
`d2c599cf86f25ece1c91a7b004704c5fff2201ff`. The implementation is
`c060e9b0cf856030d76e999e2a44f443dcb98859`. This entry point joins
signed cost evidence to the existing crossed scorer. The independent
prototype at `5f572f2` provides the earlier raw request and nonce join.

Three distinct enrolled keys sign custody assignments, launch records,
and metering and allocation commitments. Each signature binds the
exact pinned plan, roster and run bundle. A captured launch must match
its assigned profile, arm, root and common directory. The verifier
hashes the exact request bytes, checks its nonce and sequence, and
checks the independent record's identity, payer, kind, phase, endpoint
and single charged unit. Before scoring, the meter and allocation
must match the submitted per-profile objects. A physical retry has its
own charge and a verified earlier timeout or unrecorded predecessor.

| Public fixture | Observed scorer result |
| --- | --- |
| Full 144-profile grid | 13,824 authenticated fixture attempts. All 99 primary profiles passed under the generated policy, with the 45 stress profiles retained. |
| Two supplied cells and missing profiles | Preserved all 144 profiles. The first cell charged 18 candidate contacts against 26, including a failed preparation and its retry. The second retained 17 candidate contacts, including an unrecorded reply, and was inconclusive. Overall 98 primary profiles were inconclusive. |
| Eleven physical evidence substitutions | Each exited 2 without a score. They covered missing or phantom metering, changed charges and allocation, wrong payer or assignment, reused nonce, altered sequence, a foreign retry and an unauthorized signing key. |

The complete grid, keys and fourth comparator are generated fixture
controls. The largest run records all exact input digests and the
full report. Its bulk generated inputs can be reproduced by the probe.
The partial and negative inputs are archived alongside their results.
The previously recorded three-arm H1 score and the corrected H2
isolation replay match their retained bytes. [First evidence](first.tar.gz) ·
[Verification](verification.log)

Real study admission still requires independently enrolled roles,
authenticated reply provenance, complete independent physical capture,
trial-wide nonce custody, and the independent comparator and untouched
holdout. A signed meter capture establishes its verified origin and
correspondence to the submitted record. Field completeness still needs
an independently verified capture boundary that can detect joint
omissions. Native M2 and H3 still require their empirical runs.

## Reproduce

Use Rust and Cargo 1.95.0 and Python with cryptography 48.0.0 from an
exact evidence archive.

```sh
study=docs/research/development/h1-authenticated-costs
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

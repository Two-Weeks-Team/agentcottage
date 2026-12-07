# Loss-tolerant selective inquiry

AgentCottage development milestone. The [protocol and oracle](PLAN.md) were
pinned at `617908c825c7d96f4b30729e515f845da5070025`. The candidate at
`3f5c190133bd5483b0af5d4a809c100233fdfd3e` accepts distinct authenticated
votes attached to ordinary schedule responses. A later response can make
up for a missing first proof. The candidate reuses the versioned resolver,
grant gate and independent effect confirmation. This work adds the
`run-resilient-development` command and a separate manifest schema.
The historical study and scored commits are preserved.

| Cases missing a first proof reply | Charged candidate contacts / broadcast | Saved | Source fidelity per mask | 30% budget |
| --- | --- | --- | --- | --- |
| 0 | 16 / 26 | 38.5% | 12 / 12 | Pass |
| 1 | 17 / 26 | 34.6% | 12 / 12 | Pass |
| 2 | 18 / 26 | 30.8% | 12 / 12 | Pass |
| 3 | 19 / 26 | 26.9% | 12 / 12 | Fail |
| 4 | 20 / 26 | 23.1% | 12 / 12 | Fail |
| No acceptable certificate on either relay | 26 / 26 | 0% | 12 / 12 | Fail |

The first five rows use a timely acceptable proof on the second normal
route when the first proof is missing. One of three distinct witnesses is
also absent in each sweep, independently of the transport mask. All 576
candidate decisions (16 masks × 3 omitted witness identities × 12 roots)
matched the predeclared oracle and schedule broadcast. They are deterministic
crosses of the same roots. The no-proof row separately uses a newer receipt
on each last route to exercise fallback. The percentages describe the
constructed route mix. [Source rows](profile.tsv) ·
[Evidence figure](../../../../output/figures/AgentCottage-H1-Resilience.png)

The table includes ordinary and fallback contacts. It assumes zero separately
attributable acquisition, refresh or forwarding requests. Every additional
addressed request consumes one unit. At most two can be spent with no first
proof misses, one with one miss, and zero with two misses. The tests cover
those boundaries. Issuance cost, proof traffic volume, processing time and
availability in the field still need measurement. Byte- or latency-weighted
savings cannot be inferred from this dispatch count.

A repeated vote from one witness did not hide a newer source or a conflict.
Expired, replayed, out-of-scope and unverified votes did not qualify.
A current contradictory receipt or relevant advisory route forced onward
inquiry. The deliberate two-dishonest-witness counterexample selected day 80
over governing day 81 and independently confirmed the actual day 80 effect.
A missing read-back suppressed confirmation. The three denied grant states
made zero contacts and produced zero starts and effects. Native authentication
and independent witness correctness are explicit future verification gates.

## Reproduce

Run from a repository root with Rust and Cargo 1.95.0, `jq`, `rg`, POSIX tools
and Python with Matplotlib 3.10.8. The verification script runs all three
Rust suites, extracts the masked rows, checks the new command's output,
confirms the historical command rejects the development manifest, and
replays the trace and figure. Checks use independent 60-second command
bounds. The candidate archive was verified with its own source and the
evidence-only verification script.

```sh
shasum -a 256 -c docs/research/development/h1-resilient/SHA256SUMS
result_dir=$(mktemp -d)
sh docs/research/development/h1-resilient/verify.sh "$result_dir"
cmp "$result_dir/profile.tsv" docs/research/development/h1-resilient/profile.tsv
cmp "$result_dir/cli-first.json" docs/research/development/h1-resilient/cli-first.json
cmp "$result_dir/AgentCottage-H1-Resilience.png" output/figures/AgentCottage-H1-Resilience.png
```

The red run exited 101 with five expected assertion failures. The final
candidate passed 18 R2, 18 M2 local rehearsal and 15 H3 feasibility Rust
tests, plus format, strict offline Clippy, CLI assertions and byte-identical
figure and trace replay. Temporary paths and trailing whitespace in the retained transcripts are
normalized. [Red log](red.log) · [Green log](green.log) ·
[Exact-head transcript](verification.log) · [CLI fixture](cli-fixture.json) ·
[Trace](cli-first.json)

Independent review and fresh sealed H1/H2 comparison remain separate gates.
The two-Mac M2 run and consented real-work H3 comparison still require
their enrolled actors, scoped authority and measurement records. The original
H3 time, quality, cost and safety criteria remain in force.

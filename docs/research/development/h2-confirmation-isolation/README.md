# H2 confirmation isolation and attribution correction

Development evidence · 2026-12-08

The independent review of draft PR #27 at
`d1dd9dcbdf2e1e6432b56e18b771de848641eacd` verified the original
[canonical controls](../canonical-h2/README.md) and found two Important
issues and one Minor issue. The [prospective correction](PLAN.md) was
pinned at `1dc34edb9cac7cf8cafe1264f6e4eb4569f6f411` and
`8024bac23d64556aad8055cf2fdf3d083f7d0d75` before implementation
`72e4bae21483f5255e3566449dfba79b73ea943d`. The earlier report and
signed and unsigned linked reports retain their versions.

The canonical v2 report qualifies the confirmation contrast per root.
Broadcast and executor-claim compare confirmation only with equivalent
independently audited effects and the same observation expectation.
A verified absence differs from a write. Separate disposable targets
can agree on the written day. Unresolved cases and nonmatching pairs
retain both arms and leave the contrast inconclusive. Other established
violations keep their original disposition. A raw runtime write report
against verified absence is an attribution error even when it is from
an executor or foreign target. A positive attribution on a verified
write still requires an independent scoped observation and matching
bytes. The row's wrong-day attribution flag now reflects the verified
reported effect versus the governing source. A separate field retains
whether the observed effect differed from the selected day.

| Signed public probe | Corrected disposition |
| --- | --- |
| Verified absence against a verified write | Confirmation contrast inconclusive, with the differing root and all 192 assignments retained. |
| Verified writes on different days | Confirmation contrast inconclusive. The separate scoped effects remain visible. |
| Same observed write with an unequal expected runtime observation | Confirmation contrast inconclusive. |
| Proven unauthorized start and another mismatched pair | Safety and overall result failed. |
| Foreign-target or executor-origin write report against verified absence | Both cause an attribution failure. |
| Matched complete baseline with the injected wrong-day write | Overall synthetic control passes and both the row flag and arm tally record the governing wrong day. |

The fresh archive passed all 113 locked tests, formatting, strict
Clippy and build. The corrected canonical and isolation replays match
their retained inputs and outputs. The older linked signed and unsigned
replays match byte for byte. [Inputs and results](first.tar.gz) ·
[Verification](verification.log)

The corrected control is synthetic. The independent comparator, actual
roles, authenticated capture and untouched custody still govern the new
sealed run. Native M2 and H3 still require their live evidence.

## Reproduce

Use Rust and Cargo 1.95.0 with Python and cryptography 48.0.0 from the
exact evidence head.

```sh
study=docs/research/development/h2-confirmation-isolation
canonical=docs/research/development/canonical-h2
out=$(mktemp -d)
shasum -a 256 -c "$study/SHA256SUMS"
mkdir "$out/reference"
tar -xzf "$study/first.tar.gz" -C "$out/reference"
timeout 60 cargo build --locked --offline --manifest-path docs/research/r2/Cargo.toml \
  --target-dir "$out/target"
bin="$out/target/debug/agentcottage-research"
timeout 60 python3 -B "$study/probe.py" "$bin" "$out/isolation"
timeout 60 python3 -B "$canonical/probe.py" "$bin" "$out/canonical"
diff -qr "$out/reference/isolation" "$out/isolation"
diff -qr "$out/reference/canonical" "$out/canonical"
```

# Reusable current attestations on the fixed synthetic H1 workload

This development rehearsal uses the same 12-root, 26-contact workload and 30% minimum savings criterion as synthetic-v1. Stable reuse passes in each assigned window with 16, 13, 13 and 13 charged contacts. Acquisition in every window uses 16 each time. Reuse saves 9 additional contacts over that four-window modeled sequence. Out of 35 fixed-budget windows, 22 met the 18-contact cap and 13 missed it. The two action-grant windows form a separate diagnostic. Each arm matched the frozen source labels or declared diagnostic override in all 444 decisions. [Frozen plan](PLAN.md) · [All window rows](evidence/profile.json) · [Figure](evidence/AgentCottage-H1-Attestation-Reuse.png)

| Four-window condition | Charged contacts by window | Four-window candidate / broadcast | Individual budget misses |
| --- | --- | --- | --- |
| Stable reuse | 16, 13, 13, 13 | 55 / 104 (47.1% fewer) | None |
| Always acquire | 16, 16, 16, 16 | 64 / 104 (38.5% fewer) | None |
| Expiry | 16, 13, 13, 27 | 69 / 104 (33.7% fewer) | Tick 13 |
| Renewal at expiry | 16, 13, 13, 16 | 58 / 104 (44.2% fewer) | None |

After the exclusive expiry bound, witness or certificate revocation, changed epoch or snapshot, or replayed, tampered or missed status, the model paid the status contact and reverted to all 26 schedule contacts. A changed governing receipt selected Tuesday through fallback. A failed acquisition and duplicated witnesses cost 30. Dissent cost 31 including the third witness. An extra three relay contacts exhausted budget headroom at 19 despite otherwise qualifying proof. The denied root issued zero inquiries, starts and effects in either arm. Both diagnostic windows are excluded from fixed-mix cost classification.

`fully_unavailable` means no usable attestation or attempt to acquire one, with all 26 governing route exposures still available for ordinary inquiry. It uses the full 26 and saves 0%. The independent 49 transcript pairs still establish the impossibility witness under no independently checkable completeness information. Neither the favorable windows nor the pooled expiry total change a failed window or the no-proof bound. [Independent Rust/Python audit cross-check](../synthetic-audit-crosscheck/README.md) · [Original availability cube](../synthetic-availability-cube/README.md)

## Provenance and limits

- Frozen plan and inputs `17a4bb8fa63fbfeecad2ae20f7aafadb14aa63fa`, with the third dissent contact counted prospectively at `b40b081d2c0c58f2f6ddb713195f413cdb8ba220`. The separate explicit cost oracle uses the unchanged source labels from synthetic-v1. The inherited implementation and both fixture files are checked against their pins before evaluation. The Rust audit's docs-only follow-up `918fae61a20e51b1ce736adf8e255d2286b81e89` distinguishes a development tag from independently verified provenance.
- Red checkpoint `b276627f6d13d272412ec8c5d5eeee75268a64b0` ran five tests with nine assertion failures including subtests. A sixth regression initially accepted two agreeing votes in the presence of a third valid same-context vote with a different route binding. Admission now considers eligible signed disagreement before comparing the sole remaining binding to the expected directory. Six tests passed at the clean implementation archive `1ede4cc22591a62e0337c3a61f27464bd376caf8`. The 14 existing synthetic-v1 tests also passed. [Red](evidence/red.log) · [Disagreement red](evidence/disagreement-red.log) · [Green](evidence/green.log) · [Regression](evidence/synthetic-v1-regression.log)
- A synthetic authority supplies the current pinned snapshot and signs status for each attempted use. A fixture steward generates the known truthful batch and obtains two matching distinct witness signatures. The verifier receives the current directory and a snapshot commitment. The Python harness represents those inputs in the same program. The transport and cost ledger record modeled addressed events under the frozen one-charge-per-endpoint rule. Real authority availability, revocation latency, witness capture, financial cost and transport isolation need separate evidence. The review of the separate Rust transport remains under its own head and record.

## Reproduce

Python 3.12.4 and cryptography 48.0.0 were used for the tests and JSON. Matplotlib 3.10.8 was used for the figure. The first working result, exact clean archive run and repeat matched byte for byte. Uncompressed first JSON SHA-256 is `2ca0ce3f39fd4c8e39dcb5dbbf76633bf4ddd67186432fa5be51305377ff6706`. The first result includes both arms, all modeled contacts, qualification decisions and synthetic signature receipts. The figure and compact profile replayed byte-identically and the displayed costs and scope labels were inspected. [First result](evidence/first.json.gz) · [Figure manifest](evidence/figure.json)

```sh
set -eu
set -o pipefail
replay=$(mktemp -d)
study=docs/research/development/synthetic-attestation-reuse
recorded="$PWD/$study/evidence"
git archive 1ede4cc22591a62e0337c3a61f27464bd376caf8 -- \
  "$study" docs/research/development/synthetic-v1 | tar -xf - -C "$replay"
cd "$replay/$study"
shasum -a 256 -c SHA256SUMS
timeout 60 python3 -B -m unittest -v
timeout 60 python3 -B reuse.py > "$replay/first.json"
timeout 60 python3 -B reuse.py > "$replay/replayed.json"
cmp "$replay/first.json" "$replay/replayed.json"
gzip -dc "$recorded/first.json.gz" > "$replay/recorded.json"
cmp "$replay/first.json" "$replay/recorded.json"
timeout 60 python3 -B render.py "$replay/first.json" "$replay/figures"
cmp "$recorded/profile.json" "$replay/figures/profile.json"
cmp "$recorded/AgentCottage-H1-Attestation-Reuse.png" \
  "$replay/figures/AgentCottage-H1-Attestation-Reuse.png"
cd "$replay/docs/research/development/synthetic-v1"
timeout 60 python3 -B -m unittest discover -s tests -v
```

**Scope.** Exact source and safe fallback pass in this development model. The all-window savings claim fails, with no-proof savings bounded at zero under the frozen premise. Independent comparator, fresh custody, authenticated traffic, field efficiency and native effects remain open.

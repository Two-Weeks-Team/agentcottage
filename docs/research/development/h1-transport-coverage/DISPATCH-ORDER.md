# H1 transport dispatch order and ledger integrity

Prospective review disposition · 2026-12-08

Exact-head review of `dd5f82e028a369d8374ffcb0aab15e492ba923f5`
found that independently signed streams could order a request and
its retry differently while the nonce and raw bytes still matched.
Keep that implementation and first evidence reproducible in its
original version.

In the new transport format, an attempted observation binds its
independently observed dispatch ordinal and phase. The observer
records the ordinal at the addressed send boundary, across both
channels for the same run and phase. The observation timestamp is
the boundary timestamp for that disposition. The stream index
orders the observer entries within one channel. Verify increasing
per-run, per-phase ordinals in each signed channel stream and
time consistency across the streams. Match each ordinal and phase
to the authenticated request and cost row. An order discrepancy
retains the authenticated addressed attempt and blocks comparative
output. A cancellation or pending disposition has no dispatch
ordinal. The current public fixture uses generated observations.

If a signed bundle has a transport discrepancy and an independent
semantic policy or ledger defect, keep both findings. Validate the
submitted ledger even when it cannot produce a comparative report.
Retain the transport observations and a separately typed invalid
ledger disposition. The historical command and a structurally invalid
bundle with otherwise matching observations keep their prior refusal
classification.

Exercise signed observer reordering, an independently stated ordinal
that contradicts the launched sequence, and a jointly omitted charge
bundle with invalid allocation. Preserve the matched, joint omission,
pending and closed-empty results and replay all historical controls.

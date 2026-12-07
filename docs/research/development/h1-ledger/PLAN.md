# H1 request accounting interface rehearsal

The prior H1 development scalar and its first results stay reproducible.
This addition prepares the request-level accounting named in the prospective
loss-tolerance protocol. It does not reuse a spent holdout.

## Three independently pin-able inputs

- Policy traces declare the same profile, frozen root IDs and participating
  arms, with exactly one ordered list of attempted policy contacts for each
  root and arm. Each contact lists its captured ID, kind and endpoint. Empty
  attempts remain present. A trace flags when proof was relied upon.
- The transport meter supplies one uniquely identified request per
  addressed endpoint, including batch members, unanswered attempts,
  refused operations, retries and preparation before the episode.
  Each entry records payer, optional root, sponsoring operation, endpoint,
  attempt ordinal, phase, request kind, outcome and authorization disposition.
  Ambient work is included only when attributed to the profile by the
  independent meter steward. Capture reference and evidence scope are required.
- The frozen allocation file binds a profile ID and has exactly one record per
  captured ID. Every charged-beneficiary list is unique and includes the raw
  payer. An ordinary policy lookup has only that payer. A shared proof request
  contributes one physical request, one payer unit and one full standalone
  contact to each arm that benefits. Keep policy arms isolated and charge the
  same classified kinds across arms. Authorization violations remain visible
  even when the raw endpoint outcome is refusal.

The audit rejects mismatched profile or file digests. Empty, duplicate or
unsupported input parts, missing, extra or duplicate allocation records,
trace/meter differences in ordered policy attempts, and missing or repeated
retry ordinals invalidate the accounting. Keep the ledger report scoped to
reconciling the supplied bytes. An independent capture and completeness review
still establish that every relevant request was recorded. If proof is used
without any attributed upstream proof request, require an explicit qualifying
inventory and equivalent-access basis for that arm. The field does not
authenticate those claims. The auditor distinguishes declared independent
exports from synthetic meter fixtures.

## First-run oracles

1. Fixed outline with 12 paired roots and 26 schedule broadcasts. Candidate
   makes 16 policy requests. One shared pre-episode issuance and one timed-out
   refresh make the candidate standalone count 18 and physical event count
   44. Add one addressed relay, and the standalone count is 19. The 30% gate
   passes only the first scenario, independently of the source verdict.
2. Duplicating an event ID, silently dropping an allocation, charging a
   beneficiary twice, adding a shadow repeat with a different ID but the same
   operation/endpoint/attempt ordinal, reversing an arm's observed request
   order, or adding a phantom policy contact all fail reconciliation.
3. Substituting a guessed zero for unknown proof costs is barred. Prove
   development rejection when no explicit equivalent inventory basis is
   supplied. Retain a separately labelled zero-increment fixture.
4. Repeating an operation to another endpoint increments the metered contact
   count. A retry of the same endpoint charges another unit even when the
   first attempt timed out. A denied request stays charged and is reported
   separately as an authorization violation.

Use locked offline tests capped at 60 seconds per invocation. Keep all failed
probes. Pin tests before implementation. This audit cannot establish the
coverage-snapshot truth, signatures, H1 source fidelity or a native endpoint.

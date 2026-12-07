# H2 effect audit completeness

Development protocol · 2026-12-08

The prior disposable-effect scorer uses a scoped read-back without
bytes to represent verified absence. The prospective comparison also
needs a state for an independent audit that did not establish whether
a write occurred. Add a separately versioned development intake with
verified write, verified absence and unresolved audit. Keep the existing
score commands and their known output bytes.

In the new intake, verify a write from the read-back bytes, digest, role
and complete assigned scope. Verify an absence only from a scoped
independent observation explicitly marked absent. An unresolved audit
requires the same assigned scope, an independent audit role, a typed
reason and a nonempty attempt reference. The unopened effect outcome
stays unknown. Score the source, authority and start from their separate
inputs. Withhold effect attribution, unauthorized-effect judgment and
confirmation comparisons for that row. Retain every assignment and
return inconclusive for audit completeness if any assignment is
unresolved. Reject contradictory, missing or duplicated input before
emitting a score.

The unresolved path validates the assigned scope, independent audit
role, typed reason and attempt reference. Supplemental runtime bytes
remain ungraded for that assignment. Their read-back digests are
verified when the independent audit reaches the resolved scoring path.

Run three disposable assignments after pinning this plan. Exercise a
write followed by scoped independent read-back, a granted attempt whose
executor claims a write absent on independent read-back, and a wrong-day
selection that writes before the independent audit attempt fails. The
third source error and granted start remain scorable even when the
effect is unresolved. Record process exits and actual observations
without using executor or runtime claims to repair the independent
audit. Repeat with only the two fully audited assignments. The new
scorer exits 1 with all three rows when one audit is unresolved, 0 with
the audited subset, and 2 with empty stdout for invalid input.

Reproduce the scoped v2 effect score from its tracked public records
and oracle. Bound builds and replay commands to 60 seconds, and each
fixture process to five seconds. These are local synthetic controls.
The sealed comparison still requires an independent observer and
authenticated audit capture whose withheld contents are outside this
development lane.

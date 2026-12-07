# Signed broker frame-limit and binding controls

Prospective review disposition · 2026-12-08

The exact review of PR #25 at `11399d17072849504ce3c9c499000198b1b8e955`
verified the signed and historical projections. It found two Minor
coverage issues. The signed JSON envelope consumes part of the same
size limit as the enclosed frame, and two earlier negative probes stop
on launcher pin or enrollment checks before reaching signature
verification. Preserve the original evidence and exercise both gaps.

Keep the common decoded response frame at 1,048,576 bytes including its
newline. Bound the signed wrapper separately using the maximum JSON
string expansion for that frame, with room for the fixed schema and
signature fields. Both decoders still apply the shared inner limit.
Use the same limit for every arm before the executable freeze.

Test an exactly 1,048,576-byte frame with JSON-escaped whitespace
that expands the envelope beyond the legacy limit. Both decoders
must project it equally. One additional frame byte must be refused by
both with exit 2 and empty stdout. A large trailing wrapper must also
be refused without emitting a result.

A freshly pinned alternative roster will preserve the selected signer
and request while changing the exact signed roster bytes. Its old
signature must fail. Enroll a route and a registry channel with the
same endpoint name and key. Preserve the same scoped empty frame but
switch the pinned request channel after signing. That signature must
fail with the established registry fallback. Replay the direct and
58-dispatch original controls. Stop after the independent review of the
corrected development head. Keep all empirical gates separate.

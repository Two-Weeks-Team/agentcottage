# Registry origin handling for claims and empty replies

Development correction of the independently reproduced discrepancy at
`f604c84:docs/research/evidence/independent/common-reply-boundary/README.md`.
Keep the common boundary and earlier frozen results pinned at their
existing evidence heads.

Require the same disposition for a structurally valid registry claim
and an explicit empty registry response under a wrong origin reference.
Both spend the registry contact, record `origin_rejected`, and provide
null coverage to the unchanged R2.1 policy. The policy then makes
its authorized schedule fallback. An origin-matched empty registry
response records `empty` and that same fallback. Preserve ordinary
wrong-origin rejection, incomplete capture stopping, and malformed
reply rejection. An empty registry message with route attachments is
a channel format error.

Keep the first failing Rust case. Add two actual process controls
for empty registry replies with matched and mismatched origins on the
existing four-route fixture. Expect one registry and four schedule
contacts and day 81. Retain the original literal claim and all prior
ordinary, legacy and carried-signature outputs byte for byte. Review
this development decision prospectively before any sealed protocol uses
it. Actual origin authentication and field evidence remain separate.

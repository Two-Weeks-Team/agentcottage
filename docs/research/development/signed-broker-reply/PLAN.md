# Signed common broker reply admission

Prospective development plan · 2026-12-08

The registered Stage 1 methods snapshot at
`d54d8a9736b106cf8db53d9ca88387e7996ff225` calls for a common response
boundary with a pinned endpoint roster, per-request binding and
verified origin. The [current common decoder](../common-reply-boundary/README.md)
compares a modeled origin reference. Add a separate development
entry point that verifies origins under pinned Ed25519 keys, then
uses the same response projection. Preserve the prior decoder and
all frozen comparators, cases and scoring evidence.

The trusted launcher pins the raw request and roster. Each request
includes its scope digest, sequence, channel, endpoint and a unique
request nonce supplied by the launcher. A response signs a domain and
the SHA-256 digests of these exact request, roster and response frame
bytes. The roster selects the endpoint key by channel and endpoint.
Delivered and explicit-empty replies require that endpoint key.
Timeout and unrecorded dispositions require a separately enrolled
broker observer key. The signer roles and the authorized key
assignments must be supplied and checked independently before fresh
custody. This verifier checks the provided keys and bindings. The
launcher remains responsible for nonce issuance, actual dispatch,
charging, retention, and preventing repeat consumption.

A failed delivered origin check withholds registry coverage and
allows the established registry fallback. The same failure stops an
ordinary route. A malformed or mismatched dispatch, unverified
observer disposition, roster mismatch or out-of-roster dispatch
stops without a delivered value. No route data or private source
truth is used to repair a registry claim. The signed bytes can be
replayed under the same request for audit. A different nonce or
scope requires its own signature.

Use public fixture keys. Check accepted route and registry replies,
strong origin and byte binding, independent timeout and integrity-gap
signers, and exact preservation of the literal registry coverage
fields and the legacy decoder output. Include wrong origin key,
changed payload bytes, changed request nonce, alternate channel,
wrong scope, unavailable endpoint, forged timeout, aliased identity
and an altered roster pin as rejection controls. Verify a clean
archive, record first results and replay, and stop on unreconciled
changes. The new command does not establish role enrollment or a
fresh holdout result.

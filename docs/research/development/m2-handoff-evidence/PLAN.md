# Durable proof of completed successor handoff

Prospective local qualification · 2026-12-08

Keep the existing signed M2 anchor, intended target, roles, scope, route
and spending bounds. The current origin retains the two payload digests
when recording handoff acceptance. Recover the corresponding signed
envelopes from the enrolled journal after restart even when local output
files are gone. Preserve the legacy digest records and their exact replay.

Commit the two signed receipt envelopes and their pair digest in the
same immediate SQLite transaction as the existing digest update. Store
no excerpt or signing keys. A repeated record must preserve the first
pair and reject conflicting accepted evidence. A matching historical
receipt pair can backfill an existing completed digest record.
Historical retrieval takes the signed observer receipt and uses the
settled fingerprint, recorded payload hashes, signed role identities,
nonce and exact chain of receipt links. A missing or modified pair
must fail without emitting evidence.

Check current origin epoch and lease before signing a new handoff
release, under the same write lock that serializes revocation. A release
already signed during its lease remains historical evidence. An
offline recipient cannot discover a later origin revocation from the
previously signed receipt alone. This pilot preserves the signed
recipient lease and existing authenticated delivery boundary.

Test using temp files, SQLite and four disposable fixture keys. Exercise
refusal before settlement and after revocation, exact read after restart
and revocation, idempotent record, refusal under a different run or
altered stored bytes, and backfill when the original signed pair is
available. Preserve prior CLI and test behavior outside the handoff
path. Run formatting, locked tests and strict offline Clippy from a
clean exact source. No remote file mutation, actor enrollment, actual
excerpt delivery, live observation or spending is part of this check.

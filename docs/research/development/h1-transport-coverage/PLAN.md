# Independently observed H1 transport coverage

Prospective development plan · 2026-12-08

Start from reviewed cost admission `1f70bdf387e8cecd0b3d52c191750a3c7ad69ff2`
and the independent coverage design at `34bac06b1403698c53538fe51275ebce7b31c860`.
The registered methods `d54d8a9736b106cf8db53d9ca88387e7996ff225` still
govern confirmatory evidence. This public preflight checks whether
an independent transport view detects joint omissions from otherwise
valid custody, launcher, meter and score inputs.

Pin the existing pre-run cost roster and a fourth observer identity
and key in a distinct scope. The scope fixes the trial window and
the two supported fixture channels. The observer signs separate
channel streams under that scope and the cost roster pin. Its signed
bytes do not depend on the submitted ledger. Require a closed,
contiguous, independently signed stream for each channel, including
a closed empty stream. Validate the window and retained raw request
bytes before reading the score. Match confirmed attempts to the
authenticated ledger by run, nonce, request digest and outcome.
Reject duplicate nonces and equivocal or malformed observation
records. A record of a pre-send cancellation contributes zero
charges. An undetermined boundary is unresolved and withholds the
score. Verified timeout and unrecorded reply still incur charges.

An observed attempt left out of the submitted ledger or lacking an
assigned run remains visible as an independently observed charge.
An authenticated input disagreement reports its reason and preserves
observations without emitting a comparative score. An invalid pin,
role, signature, window, duplicate nonce or interrupted sequence
refuses before any report. The original v2 command and its output
remain reproducible. The new command invokes the same crossed
scorer on the exact same verified input only after coverage passes.

Exercise a complete match including an authorized cancellation and
the timeout/retry, a jointly omitted acquisition and retry pair, an
attempt outside custody, a submitted charge without an observation,
an unresolved boundary, wrong outcome, missing stream, wrong window,
sequence gap, reused nonce and role/key substitution. The observer's
exact signed bytes must stay fixed across the complete and jointly
omitted inputs. Retain the signed inputs, report, hashes, refusal
exits, and bounded clean-archive reproduction.

This establishes reconciliation only within the pinned fixture
channels and signer trust. Production still needs independent
observation of route exclusivity, capture start and termination,
identity, equivalent access, and trial-wide nonce custody. A closely
matched signature cannot establish physical completeness outside
its authorized observation boundary. Require an independent reviewer
and use a fresh untouched holdout after the complete executable
and real capture scopes are frozen.

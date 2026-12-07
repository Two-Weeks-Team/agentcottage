# Cross-cohort nonce journal development contract

This disposable local model tests the once-only reservation step that remains outside the [physical attempt join](../physical-attempt-join/README.md) and the prospective authenticated H1 cost scorer at `d2c599cf86f25ece1c91a7b004704c5fff2201ff`. It does not dispatch, consume a real credential, authorize work, score costs or affect the M2 journal. It records reservations before a hypothetical send. It cannot prove a reservation produced any physical contact.

## Frozen assumptions

The fixture assumes one available SQLite file belonging to one named journal, with authenticated coordination of access represented only by the test setup. Uniqueness spans the complete named journal across cohorts and process restarts. A copied, rolled-back or replaced store, independent enrollment, cross-device linearizability and preservation of actual audit records are outside this model. A field system needs a coordinator-pinned current state and a witnessed durable command boundary.

Each batch has an exact SHA-256 input pin, a journal identity, a cohort and unique cohort-scoped attempt IDs. Each row retains the exact broker request bytes and their SHA-256. Read the nonce from those bytes. A changed batch, changed cohort or changed request never makes a previously reserved nonce fresh. A retry may carry a fresh nonce, but retrieval of the earlier reservation has no execution meaning.

Initialize one journal once. Reserve a batch atomically. Each valid fresh batch creates one durable receipt and one reservation per nonce. A repeated receipt request via the separate read-only audit command returns the original bytes even after process restart. A repeat via reserve exits 2 with empty stdout. A failed batch leaves no partial reservations. An unavailable or wrong journal and a bad input pin refuse. Two concurrent conflicting reservations may finish in either order, with exactly one successful reserve and one refusal. All checks stay within disposable local fixtures.

## Fixed decision criteria

The [oracle](fixture/oracle.json) pins expected return codes separately from the journal. The favorable controls are a new reservation, a fresh requested retry in a new cohort, and byte-identical audit recovery. The adverse controls are a second reserve of the same batch, a foreign-cohort nonce reuse with a newly computed request pin, a batch that conflicts only after its first row, and concurrence over one nonce. Missing and wrong-journal or stale-pin cases have separate controls. The exact same audit input has to return the stored receipt. Preserve the red results, exact input digests and both successful and refused observations.

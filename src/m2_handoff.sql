CREATE TABLE m2_handoffs (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES m2_origin_starts (execution_id),
    case_id TEXT NOT NULL REFERENCES decision_cases (id),
    predecessor TEXT NOT NULL,
    offer BLOB NOT NULL,
    offer_digest BLOB NOT NULL CHECK (length(offer_digest) = 32),
    remaining_units INTEGER NOT NULL CHECK (remaining_units >= 0),
    acceptance BLOB,
    acceptance_digest BLOB CHECK (acceptance_digest IS NULL OR length(acceptance_digest) = 32),
    accepted_at INTEGER,
    successor_appointment TEXT UNIQUE REFERENCES appointments (id),
    successor_grant TEXT UNIQUE REFERENCES appointment_grants (grant_id),
    CHECK ((acceptance IS NULL) = (acceptance_digest IS NULL)
       AND (acceptance IS NULL) = (accepted_at IS NULL)
       AND (acceptance IS NULL) = (successor_appointment IS NULL)
       AND (acceptance IS NULL) = (successor_grant IS NULL))
);
CREATE INDEX m2_handoff_predecessors ON m2_handoffs (case_id, predecessor)
    WHERE acceptance IS NOT NULL;

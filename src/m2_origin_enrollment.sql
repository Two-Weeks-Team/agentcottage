CREATE TABLE m2_origin_enrollment (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    execution_id TEXT NOT NULL,
    approval_id TEXT NOT NULL REFERENCES case_approvals (id),
    grant_id TEXT NOT NULL REFERENCES appointment_grants (grant_id),
    anchor_digest BLOB NOT NULL CHECK (length(anchor_digest) = 32),
    signer_pin BLOB NOT NULL CHECK (length(signer_pin) = 32),
    enrollment_digest BLOB NOT NULL CHECK (length(enrollment_digest) = 32),
    receipt BLOB NOT NULL,
    receipt_digest BLOB NOT NULL CHECK (length(receipt_digest) = 32)
);

CREATE TABLE m2_origin_preparations (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES execution_outbox (id),
    anchor_digest BLOB NOT NULL UNIQUE CHECK (length(anchor_digest) = 32),
    signer_pin BLOB NOT NULL CHECK (length(signer_pin) = 32),
    preparation_digest BLOB NOT NULL UNIQUE CHECK (length(preparation_digest) = 32),
    receiver_nonce BLOB NOT NULL UNIQUE CHECK (length(receiver_nonce) = 32),
    baseline_digest BLOB NOT NULL CHECK (length(baseline_digest) = 32),
    preparation_envelope BLOB NOT NULL,
    baseline_envelope BLOB NOT NULL,
    ready_at INTEGER NOT NULL
);

CREATE TABLE m2_origin_starts (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES m2_origin_preparations (execution_id),
    request_id BLOB NOT NULL UNIQUE CHECK (length(request_id) = 32),
    request_digest BLOB NOT NULL CHECK (length(request_digest) = 32),
    request_envelope BLOB NOT NULL,
    receipt BLOB NOT NULL,
    receipt_digest BLOB NOT NULL CHECK (length(receipt_digest) = 32)
);

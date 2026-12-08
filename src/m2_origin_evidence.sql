ALTER TABLE m2_origin_starts ADD COLUMN route_evidence BLOB;

CREATE TABLE m2_origin_denials (
    request_id BLOB PRIMARY KEY NOT NULL,
    execution_id TEXT NOT NULL REFERENCES m2_origin_preparations (execution_id),
    request_digest BLOB NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('offline', 'revoked')),
    receipt BLOB NOT NULL,
    route_evidence BLOB NOT NULL
);
CREATE TABLE m2_origin_readbacks (
    observation_digest BLOB PRIMARY KEY NOT NULL,
    execution_id TEXT NOT NULL REFERENCES m2_origin_starts (execution_id),
    readback BLOB NOT NULL,
    receiver_terminal BLOB
);

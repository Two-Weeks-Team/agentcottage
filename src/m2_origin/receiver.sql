CREATE TABLE receiver_run (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    anchor_digest BLOB NOT NULL,
    preparation BLOB NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('prepared', 'armed', 'applied', 'absent')),
    start_digest BLOB,
    terminal_receipt BLOB,
    stage_name TEXT,
    stage_identity BLOB,
    before_identity BLOB
);
CREATE TABLE receiver_offline (
    request_id BLOB PRIMARY KEY NOT NULL,
    request_digest BLOB NOT NULL,
    receipt BLOB NOT NULL
);
PRAGMA user_version = 1;

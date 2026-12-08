CREATE TABLE decision_cases (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    owner TEXT NOT NULL CHECK (length(owner) > 0),
    source_owner TEXT NOT NULL CHECK (length(source_owner) > 0),
    source_document TEXT NOT NULL CHECK (length(source_document) > 0),
    purpose TEXT NOT NULL CHECK (length(purpose) > 0),
    target TEXT NOT NULL CHECK (length(target) > 0),
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL CHECK (valid_from < valid_until),
    max_source_age INTEGER NOT NULL CHECK (max_source_age >= 0)
);

CREATE TABLE source_observations (
    owner TEXT NOT NULL CHECK (length(owner) > 0),
    document TEXT NOT NULL CHECK (length(document) > 0),
    revision INTEGER NOT NULL CHECK (revision > 0),
    observed_at INTEGER NOT NULL,
    effective_from INTEGER NOT NULL,
    effective_until INTEGER NOT NULL CHECK (effective_from < effective_until),
    body TEXT NOT NULL,
    PRIMARY KEY (owner, document, revision, observed_at, effective_from, effective_until, body)
);

CREATE TABLE case_start_grants (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    case_id TEXT NOT NULL REFERENCES decision_cases (id),
    principal TEXT NOT NULL CHECK (length(principal) > 0),
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL CHECK (valid_from < valid_until),
    revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0, 1)),
    UNIQUE (case_id, id)
);

CREATE TABLE case_approvals (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    case_id TEXT NOT NULL,
    grant_id TEXT NOT NULL,
    source_revision INTEGER NOT NULL CHECK (source_revision > 0),
    source_digest BLOB NOT NULL CHECK (length(source_digest) = 32),
    target_digest BLOB NOT NULL CHECK (length(target_digest) = 32),
    approved_at INTEGER NOT NULL,
    FOREIGN KEY (case_id, grant_id) REFERENCES case_start_grants (case_id, id)
);

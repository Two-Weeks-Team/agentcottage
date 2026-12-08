CREATE TABLE attention_questions (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    case_id TEXT NOT NULL REFERENCES decision_cases (id),
    fact TEXT NOT NULL CHECK (length(fact) > 0),
    opened_at INTEGER NOT NULL,
    fallback INTEGER NOT NULL DEFAULT 0 CHECK (fallback IN (0, 1))
);
CREATE INDEX attention_questions_by_case ON attention_questions (case_id);

CREATE TABLE attention_routes (
    question_id TEXT NOT NULL REFERENCES attention_questions (id),
    id TEXT NOT NULL CHECK (length(id) > 0),
    endpoint TEXT NOT NULL CHECK (length(endpoint) > 0),
    source_owner TEXT NOT NULL CHECK (length(source_owner) > 0),
    document TEXT NOT NULL CHECK (length(document) > 0),
    PRIMARY KEY (question_id, id)
);

CREATE TABLE attention_witnesses (
    question_id TEXT NOT NULL REFERENCES attention_questions (id),
    principal TEXT NOT NULL CHECK (length(principal) > 0),
    PRIMARY KEY (question_id, principal)
);

CREATE TABLE attention_votes (
    id INTEGER PRIMARY KEY,
    question_id TEXT NOT NULL,
    witness TEXT NOT NULL,
    basis BLOB NOT NULL CHECK (length(basis) = 32),
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL CHECK (valid_from < valid_until),
    selected BLOB NOT NULL,
    FOREIGN KEY (question_id, witness) REFERENCES attention_witnesses (question_id, principal),
    UNIQUE (question_id, witness, basis, valid_from, valid_until, selected)
);

CREATE TABLE attention_contacts (
    id INTEGER PRIMARY KEY,
    question_id TEXT NOT NULL,
    route_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('issuance', 'fallback', 'retry')),
    retry_of INTEGER UNIQUE REFERENCES attention_contacts (id),
    issued_at INTEGER NOT NULL,
    finished_at INTEGER CHECK (finished_at >= issued_at),
    source_revision INTEGER CHECK (source_revision > 0),
    source_digest BLOB CHECK (length(source_digest) = 32),
    observed_at INTEGER,
    effective_from INTEGER,
    effective_until INTEGER,
    FOREIGN KEY (question_id, route_id) REFERENCES attention_routes (question_id, id),
    CHECK ((retry_of IS NOT NULL) = (kind = 'retry')),
    CHECK ((source_revision IS NULL) = (source_digest IS NULL)),
    CHECK ((source_revision IS NULL) = (observed_at IS NULL)),
    CHECK ((source_revision IS NULL) = (effective_from IS NULL)),
    CHECK ((source_revision IS NULL) = (effective_until IS NULL)),
    CHECK (source_revision IS NULL OR finished_at IS NOT NULL)
);
CREATE UNIQUE INDEX one_attention_issuance_per_route
    ON attention_contacts (question_id, route_id) WHERE retry_of IS NULL;
CREATE INDEX attention_contacts_by_question ON attention_contacts (question_id, id);

CREATE TABLE attention_suppressions (
    question_id TEXT NOT NULL,
    route_id TEXT NOT NULL,
    reason TEXT NOT NULL CHECK (reason IN ('alias', 'issued', 'retried')),
    count INTEGER NOT NULL CHECK (count > 0),
    last_at INTEGER NOT NULL,
    PRIMARY KEY (question_id, route_id, reason),
    FOREIGN KEY (question_id, route_id) REFERENCES attention_routes (question_id, id)
);

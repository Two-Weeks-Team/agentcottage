CREATE TABLE IF NOT EXISTS routes (
    id TEXT PRIMARY KEY NOT NULL,
    principal TEXT NOT NULL,
    profile TEXT NOT NULL,
    device TEXT NOT NULL,
    provider TEXT NOT NULL,
    session TEXT NOT NULL,
    physical_id TEXT NOT NULL CHECK (length(physical_id) > 0),
    can_execute INTEGER NOT NULL CHECK (can_execute IN (0, 1)),
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL,
    CHECK (valid_from < valid_until)
);

CREATE TABLE IF NOT EXISTS claims (
    request_id TEXT PRIMARY KEY NOT NULL,
    principal TEXT NOT NULL,
    case_id TEXT NOT NULL,
    step TEXT NOT NULL,
    device TEXT NOT NULL,
    provider TEXT NOT NULL,
    session TEXT NOT NULL,
    physical_id TEXT NOT NULL CHECK (length(physical_id) > 0),
    route_id TEXT NOT NULL REFERENCES routes (id),
    profile TEXT NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('claimed', 'unknown', 'fixture-reconciled'))
);

CREATE UNIQUE INDEX IF NOT EXISTS outstanding_case_step
    ON claims (case_id, step) WHERE state IN ('claimed', 'unknown');
CREATE UNIQUE INDEX IF NOT EXISTS outstanding_native_target
    ON claims (device, provider, session) WHERE state IN ('claimed', 'unknown');
CREATE UNIQUE INDEX IF NOT EXISTS outstanding_physical_target
    ON claims (device, physical_id) WHERE state IN ('claimed', 'unknown');

CREATE TABLE IF NOT EXISTS wiki_pages (
    owner TEXT NOT NULL,
    document TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0),
    recorded_at INTEGER NOT NULL,
    body TEXT NOT NULL,
    PRIMARY KEY (owner, document, version)
);

CREATE TABLE IF NOT EXISTS wiki_grants (
    id TEXT PRIMARY KEY NOT NULL,
    principal TEXT NOT NULL,
    owner TEXT NOT NULL,
    document TEXT NOT NULL,
    case_id TEXT NOT NULL,
    purpose TEXT NOT NULL,
    operation TEXT NOT NULL CHECK (operation IN ('read', 'cache', 'write')),
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL,
    revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0, 1)),
    CHECK (valid_from < valid_until)
);

CREATE TABLE IF NOT EXISTS local_evidence (
    principal TEXT NOT NULL,
    owner TEXT NOT NULL,
    document TEXT NOT NULL,
    case_id TEXT NOT NULL,
    purpose TEXT NOT NULL,
    version INTEGER NOT NULL,
    recorded_at INTEGER NOT NULL,
    body TEXT NOT NULL,
    PRIMARY KEY (principal, owner, document, case_id, purpose, version)
);

CREATE TABLE IF NOT EXISTS artifact_contents (
    item TEXT NOT NULL,
    version INTEGER NOT NULL CHECK (version > 0),
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    payload BLOB NOT NULL,
    PRIMARY KEY (item, version)
);

CREATE TABLE IF NOT EXISTS prepared_artifacts (
    item TEXT NOT NULL,
    version INTEGER NOT NULL,
    device TEXT NOT NULL,
    profile TEXT NOT NULL,
    PRIMARY KEY (item, version, device, profile),
    FOREIGN KEY (item, version) REFERENCES artifact_contents (item, version)
);

CREATE TABLE IF NOT EXISTS artifact_approvals (
    id TEXT PRIMARY KEY NOT NULL,
    item TEXT NOT NULL,
    version INTEGER NOT NULL,
    device TEXT NOT NULL,
    profile TEXT NOT NULL,
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL,
    epoch INTEGER NOT NULL CHECK (epoch >= 0),
    revoked INTEGER NOT NULL DEFAULT 0 CHECK (revoked IN (0, 1)),
    CHECK (valid_from < valid_until),
    FOREIGN KEY (item, version, device, profile)
        REFERENCES prepared_artifacts (item, version, device, profile),
    UNIQUE (id, item, version, device, profile)
);

CREATE TABLE IF NOT EXISTS artifact_epochs (
    device TEXT NOT NULL,
    profile TEXT NOT NULL,
    epoch INTEGER NOT NULL CHECK (epoch >= 0),
    PRIMARY KEY (device, profile)
);

CREATE TABLE IF NOT EXISTS artifact_effects (
    item TEXT NOT NULL,
    version INTEGER NOT NULL,
    device TEXT NOT NULL,
    profile TEXT NOT NULL,
    approval_id TEXT NOT NULL UNIQUE,
    applied_at INTEGER NOT NULL,
    payload BLOB NOT NULL,
    PRIMARY KEY (item, version, device, profile),
    FOREIGN KEY (approval_id, item, version, device, profile)
        REFERENCES artifact_approvals (id, item, version, device, profile)
);

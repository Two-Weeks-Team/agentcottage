CREATE TABLE roles (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    owner TEXT NOT NULL CHECK (length(owner) > 0),
    purpose TEXT NOT NULL CHECK (length(purpose) > 0),
    target_id TEXT NOT NULL CHECK (length(target_id) > 0),
    device TEXT NOT NULL CHECK (length(device) > 0),
    physical_id TEXT NOT NULL CHECK (length(physical_id) > 0),
    budget_id TEXT NOT NULL REFERENCES execution_budgets (id),
    epoch INTEGER NOT NULL DEFAULT 0 CHECK (epoch >= 0)
);

CREATE TABLE appointments (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    role_id TEXT NOT NULL REFERENCES roles (id),
    principal TEXT NOT NULL CHECK (length(principal) > 0),
    connector TEXT NOT NULL CHECK (length(connector) > 0),
    issued_epoch INTEGER NOT NULL CHECK (issued_epoch >= 0),
    issued_at INTEGER NOT NULL,
    valid_from INTEGER NOT NULL,
    valid_until INTEGER NOT NULL CHECK (valid_from < valid_until AND issued_at < valid_until),
    state TEXT NOT NULL DEFAULT 'active' CHECK (state IN ('active', 'suspended', 'offboarded')),
    UNIQUE (id, issued_epoch)
);

CREATE UNIQUE INDEX one_current_appointment ON appointments (role_id)
    WHERE state <> 'offboarded';

CREATE TABLE appointment_grants (
    grant_id TEXT PRIMARY KEY NOT NULL REFERENCES case_start_grants (id),
    appointment_id TEXT NOT NULL,
    epoch INTEGER NOT NULL,
    FOREIGN KEY (appointment_id, epoch) REFERENCES appointments (id, issued_epoch)
);
CREATE INDEX grants_by_appointment ON appointment_grants (appointment_id);

CREATE TABLE appointment_cutoffs (
    appointment_id TEXT NOT NULL REFERENCES appointments (id),
    state TEXT NOT NULL CHECK (state IN ('suspended', 'offboarded')),
    epoch INTEGER NOT NULL CHECK (epoch > 0),
    recorded_at INTEGER NOT NULL,
    connector_ack_at INTEGER CHECK (connector_ack_at >= recorded_at),
    PRIMARY KEY (appointment_id, state),
    UNIQUE (appointment_id, epoch)
);

CREATE TABLE execution_effect_reports (
    sequence INTEGER PRIMARY KEY,
    report_id TEXT NOT NULL UNIQUE CHECK (length(report_id) > 0),
    execution_id TEXT NOT NULL REFERENCES execution_outbox (id),
    observer TEXT NOT NULL,
    device TEXT NOT NULL,
    physical_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    finding TEXT NOT NULL CHECK (finding IN ('unknown', 'mismatch', 'absent')),
    detail TEXT,
    digest BLOB CHECK (length(digest) = 32),
    observed_at INTEGER NOT NULL,
    CHECK ((finding = 'mismatch') = (digest IS NOT NULL)),
    CHECK ((finding = 'mismatch') = (detail IS NULL))
);
CREATE INDEX execution_effect_report_order ON execution_effect_reports (execution_id, sequence);
CREATE UNIQUE INDEX one_authoritative_absence ON execution_effect_reports (execution_id)
    WHERE finding = 'absent';

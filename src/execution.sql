ALTER TABLE claims ADD COLUMN execution_closed INTEGER NOT NULL DEFAULT 0
    CHECK (execution_closed IN (0, 1));

DROP INDEX outstanding_case_step;
DROP INDEX outstanding_native_target;
DROP INDEX outstanding_physical_target;

CREATE UNIQUE INDEX outstanding_case_step
    ON claims (case_id, step) WHERE state IN ('claimed', 'unknown') AND execution_closed = 0;
CREATE UNIQUE INDEX outstanding_native_target
    ON claims (device, provider, session) WHERE state IN ('claimed', 'unknown') AND execution_closed = 0;
CREATE UNIQUE INDEX outstanding_physical_target
    ON claims (device, physical_id) WHERE state IN ('claimed', 'unknown') AND execution_closed = 0;

CREATE TABLE execution_budgets (
    id TEXT PRIMARY KEY NOT NULL CHECK (length(id) > 0),
    owner TEXT NOT NULL CHECK (length(owner) > 0),
    accountant TEXT NOT NULL CHECK (length(accountant) > 0),
    unit_limit INTEGER NOT NULL CHECK (unit_limit >= 0)
);

CREATE TABLE execution_plans (
    approval_id TEXT PRIMARY KEY NOT NULL REFERENCES case_approvals (id),
    device TEXT NOT NULL CHECK (length(device) > 0),
    provider TEXT NOT NULL CHECK (length(provider) > 0),
    session TEXT NOT NULL CHECK (length(session) > 0),
    physical_id TEXT NOT NULL CHECK (length(physical_id) > 0),
    budget_id TEXT NOT NULL REFERENCES execution_budgets (id),
    max_units INTEGER NOT NULL CHECK (max_units >= 0),
    observer TEXT NOT NULL CHECK (length(observer) > 0),
    effect_digest BLOB NOT NULL CHECK (length(effect_digest) = 32)
);

CREATE INDEX plans_by_budget ON execution_plans (budget_id);

CREATE TABLE execution_outbox (
    id TEXT PRIMARY KEY NOT NULL REFERENCES claims (request_id) CHECK (length(id) > 0),
    approval_id TEXT NOT NULL REFERENCES execution_plans (approval_id),
    prepared_at INTEGER NOT NULL,
    started_at INTEGER CHECK (started_at >= prepared_at),
    cancelled_at INTEGER CHECK (cancelled_at >= prepared_at),
    CHECK (started_at IS NULL OR cancelled_at IS NULL)
);

CREATE UNIQUE INDEX execution_approval_in_use ON execution_outbox (approval_id)
    WHERE cancelled_at IS NULL;

CREATE TABLE effect_receipts (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES execution_outbox (id),
    observer TEXT NOT NULL,
    device TEXT NOT NULL,
    physical_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    observed_at INTEGER NOT NULL
);

CREATE TABLE cost_receipts (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES execution_outbox (id),
    receipt_id TEXT NOT NULL UNIQUE CHECK (length(receipt_id) > 0),
    units INTEGER NOT NULL CHECK (units >= 0),
    recorded_at INTEGER NOT NULL
);

CREATE TABLE cost_disputes (
    execution_id TEXT NOT NULL REFERENCES execution_outbox (id),
    receipt_id TEXT NOT NULL CHECK (length(receipt_id) > 0),
    units INTEGER NOT NULL CHECK (units >= 0),
    recorded_at INTEGER NOT NULL,
    PRIMARY KEY (execution_id, receipt_id, units)
);

CREATE INDEX disputed_receipt_id ON cost_disputes (receipt_id);

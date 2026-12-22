-- Additive metadata for v10 and v11. Neither the signed enrollment format nor
-- the v10 tables change. Only team admission installs the v11 writer fence.
CREATE TABLE IF NOT EXISTS revoked_case_approvals (
    approval_id TEXT PRIMARY KEY NOT NULL REFERENCES case_approvals(id)
);
CREATE TABLE wiki_revocations (
    grant_id TEXT PRIMARY KEY NOT NULL REFERENCES wiki_grants(id),
    revoked_at INTEGER
);
CREATE TABLE wiki_cancellations (
    execution_id TEXT PRIMARY KEY NOT NULL REFERENCES execution_outbox(id),
    grant_id TEXT NOT NULL REFERENCES wiki_revocations(grant_id)
);

-- Freeze the set of eligible grants at review. A later grant cannot lend
-- authority to an old approval. Backfill existing rows once, using the
-- approval clock and the live grants present at upgrade.
CREATE TABLE wiki_approval_reads (
    approval_id TEXT NOT NULL REFERENCES case_approvals(id),
    grant_id TEXT NOT NULL REFERENCES wiki_grants(id),
    PRIMARY KEY (approval_id, grant_id)
);
CREATE VIEW eligible_approval_reads AS
    SELECT a.id AS approval_id, g.id AS grant_id
    FROM case_approvals a JOIN decision_cases c ON c.id = a.case_id
    JOIN wiki_grants g ON g.principal = c.owner AND g.case_id = c.id
        AND g.owner = c.source_owner AND g.document = c.source_document AND g.purpose = c.purpose
    WHERE g.operation = 'read' AND g.revoked = 0
        AND g.valid_from <= a.approved_at AND a.approved_at < g.valid_until;

INSERT INTO wiki_approval_reads SELECT * FROM eligible_approval_reads;
CREATE TRIGGER remember_approval_reads AFTER INSERT ON case_approvals BEGIN
    INSERT INTO wiki_approval_reads SELECT * FROM eligible_approval_reads WHERE approval_id = NEW.id;
END;

-- A grant identifies one immutable principal, scope and operation. For
-- historical snapshots without an ingestion clock, retain the existing
-- candidate grants. New ingestions narrow this set to the exact clock.
CREATE TABLE wiki_cache_grants (
    grant_id TEXT NOT NULL REFERENCES wiki_grants(id),
    version INTEGER NOT NULL,
    PRIMARY KEY (grant_id, version)
);
CREATE VIEW eligible_cache_grants AS
    SELECT g.id AS grant_id, e.version, g.principal, g.owner, g.document, g.case_id, g.purpose
    FROM local_evidence e JOIN wiki_grants g USING (principal, owner, document, case_id, purpose)
    WHERE g.operation IN ('read', 'cache') AND g.revoked = 0 AND g.valid_until > e.recorded_at;

INSERT INTO wiki_cache_grants SELECT grant_id, version FROM eligible_cache_grants;
CREATE TRIGGER remember_cached_grants AFTER INSERT ON local_evidence BEGIN
    INSERT INTO wiki_cache_grants SELECT grant_id, version FROM eligible_cache_grants
    WHERE (principal, owner, document, case_id, purpose, version)
        = (NEW.principal, NEW.owner, NEW.document, NEW.case_id, NEW.purpose, NEW.version);
END;
CREATE TRIGGER forget_cached_grants AFTER DELETE ON local_evidence BEGIN
    DELETE FROM wiki_cache_grants WHERE version = OLD.version AND grant_id IN (
        SELECT id FROM wiki_grants WHERE (principal, owner, document, case_id, purpose)
        = (OLD.principal, OLD.owner, OLD.document, OLD.case_id, OLD.purpose));
END;

-- An already-open v10 client can still revoke a grant. Enforce the same
-- atomic cleanup even when that client has no receipt or clock API.
CREATE TRIGGER revoke_wiki_dependencies AFTER UPDATE OF revoked ON wiki_grants
WHEN OLD.revoked = 0 AND NEW.revoked = 1 BEGIN
    INSERT OR IGNORE INTO wiki_revocations (grant_id) VALUES (NEW.id);

    DELETE FROM local_evidence
    WHERE (principal, owner, document, case_id, purpose)
        = (NEW.principal, NEW.owner, NEW.document, NEW.case_id, NEW.purpose)
      AND version IN (SELECT version FROM wiki_cache_grants WHERE grant_id = NEW.id)
      AND NOT EXISTS (
        SELECT 1 FROM wiki_cache_grants b JOIN wiki_grants g ON g.id = b.grant_id
        JOIN wiki_revocations r ON r.grant_id = NEW.id
        WHERE b.version = local_evidence.version AND g.operation = NEW.operation
          AND (g.principal, g.owner, g.document, g.case_id, g.purpose)
            = (NEW.principal, NEW.owner, NEW.document, NEW.case_id, NEW.purpose)
          AND g.revoked = 0 AND (r.revoked_at IS NULL OR
            (g.valid_from <= r.revoked_at AND r.revoked_at < g.valid_until)));

    INSERT OR IGNORE INTO revoked_case_approvals (approval_id)
    SELECT a.approval_id FROM wiki_approval_reads a WHERE a.grant_id = NEW.id
      AND NOT EXISTS (
        SELECT 1 FROM wiki_approval_reads b JOIN wiki_grants g ON g.id = b.grant_id
        JOIN wiki_revocations r ON r.grant_id = NEW.id
        WHERE b.approval_id = a.approval_id AND g.revoked = 0
          AND (r.revoked_at IS NULL OR
            (g.valid_from <= r.revoked_at AND r.revoked_at < g.valid_until)));

    INSERT INTO wiki_cancellations (execution_id, grant_id)
    SELECT e.id, NEW.id FROM execution_outbox e
    JOIN revoked_case_approvals r ON r.approval_id = e.approval_id
    JOIN wiki_approval_reads a ON a.approval_id = e.approval_id
    WHERE a.grant_id = NEW.id AND e.started_at IS NULL AND e.cancelled_at IS NULL;

    UPDATE execution_outbox SET cancelled_at = COALESCE(
        (SELECT revoked_at FROM wiki_revocations WHERE grant_id = NEW.id), prepared_at)
    WHERE id IN (SELECT execution_id FROM wiki_cancellations WHERE grant_id = NEW.id);
    UPDATE claims SET execution_closed = 1
    WHERE request_id IN (SELECT execution_id FROM wiki_cancellations WHERE grant_id = NEW.id)
        AND execution_closed = 0;
    SELECT RAISE(ABORT, 'wiki claim release failed')
    WHERE changes() <> (SELECT COUNT(*) FROM wiki_cancellations WHERE grant_id = NEW.id);
END;

CREATE TRIGGER prevent_invalidated_preparation BEFORE INSERT ON execution_outbox
WHEN EXISTS (SELECT 1 FROM revoked_case_approvals WHERE approval_id = NEW.approval_id)
BEGIN
    SELECT RAISE(ABORT, 'wiki approval revoked');
END;

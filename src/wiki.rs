use crate::{Error, FixtureCaller, Ledger, Window};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WikiScope {
    pub owner: String,
    pub document: String,
    pub case_id: String,
    pub purpose: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WikiOperation {
    Read,
    /// Permits storing and retrieving a snapshot while a read grant is also active.
    Cache,
    /// A distinct grant scope. The fixture has no cross-wiki write operation.
    Write,
}

impl WikiOperation {
    fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Cache => "cache",
            Self::Write => "write",
        }
    }
}

#[derive(Debug, Clone)]
pub struct WikiGrant {
    pub id: String,
    pub principal: String,
    pub scope: WikiScope,
    pub operation: WikiOperation,
    pub window: Window,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiEvidence {
    pub scope: WikiScope,
    pub version: i64,
    pub recorded_at: i64,
    pub body: String,
}

/// The original cutoff. An unclocked or historical revocation has no known time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiRevocationReceipt {
    pub grant_id: String,
    pub revoked_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WikiCancellationTime {
    Recorded(i64),
    /// Only the preparation time is known.
    LowerBound(i64),
}

impl Ledger {
    pub fn publish_wiki_page(
        &self,
        caller: &FixtureCaller,
        document: &str,
        version: i64,
        recorded_at: i64,
        body: &str,
    ) -> Result<(), Error> {
        self.connection.execute(
            "INSERT INTO wiki_pages (owner, document, version, recorded_at, body)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![caller.0, document, version, recorded_at, body],
        )?;
        Ok(())
    }

    pub fn grant_wiki_access(
        &self,
        caller: &FixtureCaller,
        grant: &WikiGrant,
    ) -> Result<(), Error> {
        let scope = &grant.scope;
        if caller.0 != scope.owner {
            return Err(Error::WikiDenied);
        }
        self.connection.execute(
            "INSERT INTO wiki_grants
                (id, principal, owner, document, case_id, purpose, operation, valid_from, valid_until)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                grant.id, grant.principal, scope.owner, scope.document, scope.case_id, scope.purpose,
                grant.operation.as_str(), grant.window.from, grant.window.until,
            ],
        )?;
        Ok(())
    }

    /// Compatibility path for callers without a trusted clock.
    pub fn revoke_wiki_access(&self, caller: &FixtureCaller, id: &str) -> Result<(), Error> {
        self.revoke_wiki(caller, id, None).map(|_| ())
    }

    /// Use the trusted adapter clock. A retry returns the original receipt,
    /// including an unknown time if the first call had no clock.
    pub fn revoke_wiki_access_at(
        &self,
        caller: &FixtureCaller,
        id: &str,
        now: i64,
    ) -> Result<WikiRevocationReceipt, Error> {
        self.revoke_wiki(caller, id, Some(now))
    }

    /// Only the grant issuer may query its receipt.
    pub fn wiki_revocation_receipt(
        &self,
        caller: &FixtureCaller,
        id: &str,
    ) -> Result<Option<WikiRevocationReceipt>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        revocation_receipt(&tx, caller, id)
    }

    /// Only the case owner may inspect a wiki cancellation. None means
    /// there is no recorded link from this execution to a wiki revocation.
    pub fn wiki_cancellation_time(
        &self,
        owner: &FixtureCaller,
        id: &str,
    ) -> Result<Option<WikiCancellationTime>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let execution = crate::execution::require_execution(&tx, id)?;
        if execution.owner != owner.0 {
            return Err(Error::ExecutionUnavailable);
        }
        Ok(tx
            .query_row(
                "SELECT r.revoked_at, e.prepared_at FROM wiki_cancellations c
             JOIN wiki_revocations r ON r.grant_id = c.grant_id
             JOIN execution_outbox e ON e.id = c.execution_id
             WHERE c.execution_id = ?1",
                [id],
                |r| {
                    Ok(match r.get::<_, Option<i64>>(0)? {
                        Some(t) => WikiCancellationTime::Recorded(t),
                        None => WikiCancellationTime::LowerBound(r.get(1)?),
                    })
                },
            )
            .optional()?)
    }

    fn revoke_wiki(
        &self,
        caller: &FixtureCaller,
        id: &str,
        now: Option<i64>,
    ) -> Result<WikiRevocationReceipt, Error> {
        // Serialize with start consumption, including callers on other connections.
        let tx = Transaction::new_unchecked(&self.connection, TransactionBehavior::Immediate)?;
        if let Some(first) = revocation_receipt(&tx, caller, id)? {
            return Ok(first);
        }
        if let Some(at)=now && tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM wiki_approval_reads r
             JOIN case_approvals a ON r.approval_id = a.id
             LEFT JOIN execution_outbox e ON e.approval_id = a.id
             WHERE r.grant_id = ?1 AND (a.approved_at > ?2 OR e.prepared_at > ?2 OR e.started_at > ?2))",
            params![id, at],|r|r.get::<_,bool>(0))? {
            return Err(Error::InvalidTransition);
        }
        tx.execute(
            "INSERT INTO wiki_revocations (grant_id, revoked_at) VALUES (?1, ?2)",
            params![id, now],
        )?;
        // The same trigger also covers unclocked writes from older v10 clients.
        tx.execute("UPDATE wiki_grants SET revoked = 1 WHERE id = ?1", [id])?;
        tx.commit()?;
        Ok(WikiRevocationReceipt {
            grant_id: id.into(),
            revoked_at: now,
        })
    }

    pub fn read_wiki(
        &self,
        caller: &FixtureCaller,
        scope: &WikiScope,
        operation: WikiOperation,
        now: i64,
    ) -> Result<WikiEvidence, Error> {
        if operation != WikiOperation::Read {
            return Err(Error::WikiDenied);
        }
        let tx = self.connection.unchecked_transaction()?;
        require_grant(&tx, caller, scope, WikiOperation::Read, now)?;
        read_page(&tx, scope)
    }

    pub fn ingest_wiki(
        &mut self,
        caller: &FixtureCaller,
        scope: &WikiScope,
        now: i64,
    ) -> Result<WikiEvidence, Error> {
        let tx = self.write_transaction()?;
        require_grant(&tx, caller, scope, WikiOperation::Read, now)?;
        require_grant(&tx, caller, scope, WikiOperation::Cache, now)?;
        let evidence = read_page(&tx, scope)?;
        tx.execute(
            "INSERT INTO local_evidence
                (principal, owner, document, case_id, purpose, version, recorded_at, body)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (principal, owner, document, case_id, purpose, version) DO NOTHING",
            params![
                caller.0,
                scope.owner,
                scope.document,
                scope.case_id,
                scope.purpose,
                evidence.version,
                evidence.recorded_at,
                evidence.body,
            ],
        )?;
        // Refresh the binding even when the exact same version is explicitly
        // ingested under a new grant. Merely granting access never does this.
        let key = params![
            caller.0,
            scope.owner,
            scope.document,
            scope.case_id,
            scope.purpose,
            evidence.version
        ];
        tx.execute(
            "DELETE FROM wiki_cache_grants WHERE version = ?6 AND grant_id IN (
                SELECT id FROM wiki_grants WHERE principal = ?1 AND owner = ?2
                AND document = ?3 AND case_id = ?4 AND purpose = ?5)",
            key,
        )?;
        tx.execute(
            "INSERT INTO wiki_cache_grants (grant_id, version)
             SELECT id, ?6 FROM wiki_grants WHERE principal = ?1 AND owner = ?2
               AND document = ?3 AND case_id = ?4 AND purpose = ?5
               AND operation IN ('read', 'cache') AND revoked = 0
               AND valid_from <= ?7 AND valid_until > ?7",
            params![
                caller.0,
                scope.owner,
                scope.document,
                scope.case_id,
                scope.purpose,
                evidence.version,
                now
            ],
        )?;
        tx.commit()?;
        Ok(evidence)
    }

    pub fn local_evidence(
        &self,
        caller: &FixtureCaller,
        scope: &WikiScope,
        now: i64,
    ) -> Result<Vec<WikiEvidence>, Error> {
        // Grant checks and snapshot delivery observe the same SQLite read snapshot.
        let tx = self.connection.unchecked_transaction()?;
        require_grant(&tx, caller, scope, WikiOperation::Read, now)?;
        require_grant(&tx, caller, scope, WikiOperation::Cache, now)?;
        let mut query = tx.prepare(
            "SELECT version, recorded_at, body FROM local_evidence
             WHERE principal = ?1 AND owner = ?2 AND document = ?3
               AND case_id = ?4 AND purpose = ?5
               AND 2 = (
                 SELECT COUNT(DISTINCT g.operation)
                 FROM wiki_cache_grants b JOIN wiki_grants g ON g.id = b.grant_id
                 WHERE b.version = local_evidence.version AND g.principal = ?1 AND g.owner = ?2
                   AND g.document = ?3 AND g.case_id = ?4 AND g.purpose = ?5
                   AND g.revoked = 0 AND g.valid_from <= ?6 AND ?6 < g.valid_until)
             ORDER BY version",
        )?;
        let rows = query.query_map(
            params![
                caller.0,
                scope.owner,
                scope.document,
                scope.case_id,
                scope.purpose,
                now
            ],
            |row| {
                Ok(WikiEvidence {
                    scope: scope.clone(),
                    version: row.get(0)?,
                    recorded_at: row.get(1)?,
                    body: row.get(2)?,
                })
            },
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

fn revocation_receipt(
    connection: &Connection,
    caller: &FixtureCaller,
    id: &str,
) -> Result<Option<WikiRevocationReceipt>, Error> {
    let revoked: bool = connection
        .query_row(
            "SELECT revoked FROM wiki_grants WHERE id = ?1 AND owner = ?2",
            params![id, caller.0],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(Error::WikiDenied)?;
    if !revoked {
        return Ok(None);
    }
    let revoked_at = connection
        .query_row(
            "SELECT revoked_at FROM wiki_revocations WHERE grant_id = ?1",
            [id],
            |r| r.get(0),
        )
        .optional()?
        .flatten();
    Ok(Some(WikiRevocationReceipt {
        grant_id: id.into(),
        revoked_at,
    }))
}

pub(crate) fn require_unrevoked_approval(
    connection: &Connection,
    id: &str,
    now: i64,
) -> Result<(), Error> {
    let live: bool = connection.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM revoked_case_approvals WHERE approval_id = ?1)
            AND EXISTS (SELECT 1 FROM wiki_approval_reads a JOIN wiki_grants g ON g.id = a.grant_id
                        WHERE a.approval_id = ?1 AND g.revoked = 0
                          AND g.valid_from <= ?2 AND ?2 < g.valid_until)",
        params![id, now],
        |r| r.get(0),
    )?;
    if !live {
        return Err(Error::WikiDenied);
    }
    Ok(())
}

pub(crate) fn require_grant(
    connection: &Connection,
    caller: &FixtureCaller,
    scope: &WikiScope,
    operation: WikiOperation,
    now: i64,
) -> Result<(), Error> {
    require_grant_matching(connection, caller, scope, operation, now, None)
}

pub(crate) fn require_named_read(
    connection: &Connection,
    caller: &FixtureCaller,
    scope: &WikiScope,
    grant_id: &str,
    now: i64,
) -> Result<(), Error> {
    require_grant_matching(
        connection,
        caller,
        scope,
        WikiOperation::Read,
        now,
        Some(grant_id),
    )
}

fn require_grant_matching(
    connection: &Connection,
    caller: &FixtureCaller,
    scope: &WikiScope,
    operation: WikiOperation,
    now: i64,
    id: Option<&str>,
) -> Result<(), Error> {
    let allowed: bool = connection.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM wiki_grants
            WHERE principal = ?1 AND owner = ?2 AND document = ?3 AND case_id = ?4
              AND purpose = ?5 AND operation = ?6
              AND valid_from <= ?7 AND ?7 < valid_until AND revoked = 0
              AND (?8 IS NULL OR id = ?8)
         )",
        params![
            caller.0,
            scope.owner,
            scope.document,
            scope.case_id,
            scope.purpose,
            operation.as_str(),
            now,
            id,
        ],
        |row| row.get(0),
    )?;
    if !allowed {
        return Err(Error::WikiDenied);
    }
    Ok(())
}

fn read_page(connection: &Connection, scope: &WikiScope) -> Result<WikiEvidence, Error> {
    connection
        .query_row(
            "SELECT version, recorded_at, body FROM wiki_pages
             WHERE owner = ?1 AND document = ?2
             ORDER BY version DESC LIMIT 1",
            params![scope.owner, scope.document],
            |row| {
                Ok(WikiEvidence {
                    scope: scope.clone(),
                    version: row.get(0)?,
                    recorded_at: row.get(1)?,
                    body: row.get(2)?,
                })
            },
        )
        .optional()?
        .ok_or(Error::WikiDenied)
}

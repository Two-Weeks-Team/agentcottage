use crate::{
    CostReceipt, EffectReceipt, Error, FixtureCaller, Ledger, SourceVersion, StartReceipt, Window,
    appointment, budget, decision,
    execution::{self, StoredExecution},
    team_wire,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EffectFinding {
    Unknown(String),
    Mismatch([u8; 32]),
    /// Reference to the independent evidence that the receiver can no longer
    /// apply this start and that the approved effect did not occur.
    AuthoritativeAbsence(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionEffectReport {
    pub id: String,
    pub execution_id: String,
    pub device: String,
    pub physical_id: String,
    pub target_id: String,
    pub finding: EffectFinding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectReportReceipt {
    pub report: ExecutionEffectReport,
    pub observer: String,
    pub observed_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectUncertainty {
    Unknown,
    Mismatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetSettlement {
    Prepared,
    Cancelled,
    InFlight,
    Held(EffectUncertainty),
    Confirmed,
    Absent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CostSettlement {
    Unreported,
    Released,
    Settled(CostReceipt),
    Disputed { accepted: Option<CostReceipt> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionStatus {
    pub execution_id: String,
    pub start: Option<StartReceipt>,
    pub target: TargetSettlement,
    pub cost: CostSettlement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentReadbackScope<'a> {
    pub registration_id: &'a str,
    pub reader_device: &'a str,
    pub source_device: &'a str,
}

/// A trusted adapter must resolve live consent for the active registration
/// on each call. Omit it on withdrawal. The window starts no earlier than
/// that registration, so re-enrollment cannot expose an older readback.
pub struct DocumentReadbackConsent<'a> {
    owner: &'a FixtureCaller,
    scope: DocumentReadbackScope<'a>,
    window: Window,
}

impl<'a> DocumentReadbackConsent<'a> {
    pub fn from_trusted_adapter(
        owner: &'a FixtureCaller,
        scope: DocumentReadbackScope<'a>,
        window: Window,
    ) -> Self {
        Self {
            owner,
            scope,
            window,
        }
    }

    pub(crate) fn authorized_since(
        &self,
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        now: i64,
    ) -> Option<i64> {
        (!scope.registration_id.trim().is_empty()
            && self.owner.0 == owner.0
            && self.scope == scope
            && self.window.from <= now
            && now < self.window.until)
            .then_some(self.window.from)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentReadback {
    pub case_id: String,
    pub source: SourceVersion,
    pub executor: String,
    pub receipt: EffectReceipt,
}

impl Ledger {
    /// Persists independent reconciliation evidence for the original consumed start.
    /// Uncertainty retains the claim. Only a terminal absence attestation can release it here.
    pub fn record_execution_effect_report(
        &mut self,
        observer: &FixtureCaller,
        report: &ExecutionEffectReport,
        now: i64,
    ) -> Result<EffectReportReceipt, Error> {
        let tx = self.write_transaction()?;
        crate::m2_origin::require_fixture_settlement(&tx, &report.execution_id)?;
        let receipt = record_effect_report_on(&tx, observer, report, now)?;
        tx.commit()?;
        Ok(receipt)
    }

    pub fn execution_effect_reports(
        &self,
        owner: &FixtureCaller,
        id: &str,
    ) -> Result<Vec<EffectReportReceipt>, Error> {
        let tx = self.connection.unchecked_transaction()?;
        require_owner(&tx, owner, id)?;
        let mut statement = tx.prepare(&format!(
            "{REPORT_QUERY} WHERE execution_id = ?1 ORDER BY sequence"
        ))?;
        let rows = statement.query_map([id], report_from_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Read a stored, independent document receipt using the trusted clock.
    /// Uses the existing owner, operation-device and original source scope.
    /// Returns no fact if the receipt or its authorization is unavailable.
    pub fn document_readback(
        &self,
        owner: &FixtureCaller,
        scope: DocumentReadbackScope<'_>,
        consent: Option<&DocumentReadbackConsent<'_>>,
        id: &str,
        now: i64,
    ) -> Result<Option<DocumentReadback>, Error> {
        let Some(authorized_since) =
            consent.and_then(|proof| proof.authorized_since(owner, scope, now))
        else {
            return Ok(None);
        };
        let tx = self.connection.unchecked_transaction()?;
        document_readback_on(&tx, owner, scope, authorized_since, id, now)
    }

    pub fn execution_status(
        &self,
        owner: &FixtureCaller,
        id: &str,
    ) -> Result<ExecutionStatus, Error> {
        let tx = self.connection.unchecked_transaction()?;
        let execution = require_owner(&tx, owner, id)?;
        let start = execution
            .started_at
            .map(|started_at| -> Result<StartReceipt, Error> {
                Ok(StartReceipt {
                    execution_id: id.into(),
                    started_at,
                    authority: appointment::approval_authority(
                        &tx,
                        &execution.intent.request.approval_id,
                    )?,
                })
            })
            .transpose()?;
        let target = if execution.cancelled_at.is_some() {
            TargetSettlement::Cancelled
        } else if start.is_none() {
            TargetSettlement::Prepared
        } else if execution::effect_receipt(&tx, id)?.is_some() {
            TargetSettlement::Confirmed
        } else {
            let latest: Option<String> = tx
                .query_row(
                    "SELECT finding FROM execution_effect_reports WHERE execution_id = ?1
                 ORDER BY sequence DESC LIMIT 1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            match latest.as_deref() {
                Some("absent") => TargetSettlement::Absent,
                Some("unknown") => TargetSettlement::Held(EffectUncertainty::Unknown),
                Some("mismatch") => TargetSettlement::Held(EffectUncertainty::Mismatch),
                None => TargetSettlement::InFlight,
                _ => return Err(rusqlite::Error::InvalidQuery.into()),
            }
        };
        let accepted = budget::cost_receipt(&tx, id)?;
        let disputed: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM cost_disputes WHERE execution_id = ?1)",
            [id],
            |row| row.get(0),
        )?;
        let cost = if execution.cancelled_at.is_some() {
            CostSettlement::Released
        } else if disputed {
            CostSettlement::Disputed { accepted }
        } else {
            accepted.map_or(CostSettlement::Unreported, CostSettlement::Settled)
        };
        Ok(ExecutionStatus {
            execution_id: id.into(),
            start,
            target,
            cost,
        })
    }
}

pub(crate) fn record_effect_report_on(
    tx: &Transaction<'_>,
    observer: &FixtureCaller,
    report: &ExecutionEffectReport,
    now: i64,
) -> Result<EffectReportReceipt, Error> {
    let execution = execution::require_execution(tx, &report.execution_id)?;
    execution::require_observer(
        tx,
        &execution,
        observer,
        &report.device,
        &report.physical_id,
        &report.target_id,
        now,
    )?;
    if let Some(previous) = tx
        .query_row(
            &format!("{REPORT_QUERY} WHERE report_id = ?1"),
            [&report.id],
            report_from_row,
        )
        .optional()?
    {
        if previous.report != *report || previous.observer != observer.0 {
            return Err(Error::EffectReportConflict);
        }
        return Ok(previous);
    }
    if report.id.trim().is_empty() {
        return Err(Error::InvalidEffectReport);
    }
    let (kind, detail, digest) = match &report.finding {
        EffectFinding::Unknown(reason) if !reason.trim().is_empty() => {
            ("unknown", Some(reason), None)
        }
        EffectFinding::Mismatch(digest) if *digest != execution.intent.effect_digest => {
            ("mismatch", None, Some(digest))
        }
        EffectFinding::AuthoritativeAbsence(proof) if !proof.trim().is_empty() => {
            // A lost response or missing file cannot prove absence of a write.
            if execution::document_start(tx, &report.execution_id)? {
                return Err(Error::InvalidEffectReport);
            }
            ("absent", Some(proof), None)
        }
        _ => return Err(Error::InvalidEffectReport),
    };
    if execution::effect_receipt(tx, &report.execution_id)?.is_some()
        || has_authoritative_absence(tx, &report.execution_id)?
    {
        return Err(Error::InvalidTransition);
    }
    check_observation_order(tx, &report.execution_id, now)?;

    tx.execute(
        "INSERT INTO execution_effect_reports
                (report_id, execution_id, observer, device, physical_id, target_id, finding, detail,
                 digest, observed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            report.id,
            report.execution_id,
            observer.0,
            report.device,
            report.physical_id,
            report.target_id,
            kind,
            detail,
            digest,
            now,
        ],
    )?;
    if matches!(report.finding, EffectFinding::AuthoritativeAbsence(_)) {
        execution::close_claim(tx, &report.execution_id)?;
    }
    Ok(EffectReportReceipt {
        report: report.clone(),
        observer: observer.0.clone(),
        observed_at: now,
    })
}

pub(crate) fn has_authoritative_absence(
    connection: &Connection,
    id: &str,
) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM execution_effect_reports WHERE execution_id = ?1 AND finding = 'absent'
         )",
        [id],
        |row| row.get(0),
    )
}

pub(crate) fn check_observation_order(
    connection: &Connection,
    id: &str,
    now: i64,
) -> Result<(), Error> {
    let previous_at: Option<i64> = connection.query_row(
        "SELECT MAX(observed_at) FROM execution_effect_reports WHERE execution_id = ?1",
        [id],
        |row| row.get(0),
    )?;
    if previous_at.is_some_and(|at| now < at) {
        return Err(Error::InvalidEffectReport);
    }
    Ok(())
}

// The caller has checked fresh consent and supplies a single read transaction
// for both direct lookup and snapshots.
pub(crate) fn document_readback_on(
    tx: &Transaction<'_>,
    owner: &FixtureCaller,
    scope: DocumentReadbackScope<'_>,
    authorized_since: i64,
    id: &str,
    now: i64,
) -> Result<Option<DocumentReadback>, Error> {
    let execution = match require_owner(tx, owner, id) {
        Ok(execution) => execution,
        Err(Error::ExecutionUnavailable) => return Ok(None),
        Err(error) => return Err(error),
    };
    let request = &execution.intent.request;
    match decision::active_case(tx, &request.case_id, now) {
        Ok(_) => {}
        Err(Error::CaseDenied) => return Ok(None),
        Err(error) => return Err(error),
    }
    let (Some(started_at), Some(receipt)) =
        (execution.started_at, execution::effect_receipt(tx, id)?)
    else {
        return Ok(None);
    };
    let observation = &receipt.observation;
    let native = &request.native_target;
    if receipt.observer == execution.executor
        || receipt.observed_at < started_at.max(authorized_since)
        || receipt.observed_at > now
        || observation.device != native.device
        || observation.device != scope.source_device
        || observation.physical_id != native.physical_id
        || observation.target.id != execution.intent.target.id
        || observation.target.digest != execution.intent.effect_digest
    {
        return Ok(None);
    }
    let prepared = tx
        .query_row(
            "SELECT w.operation_id,a.source_revision,a.source_digest
             FROM team_writes w JOIN team_operation_devices d USING(operation_id)
             JOIN case_approvals a ON a.id=?2
             WHERE w.execution_id=?1 AND d.origin_device=?3
               AND ?4 IN (d.origin_device,d.decision_device)",
            params![
                id,
                request.approval_id,
                scope.source_device,
                scope.reader_device
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    SourceVersion {
                        revision: row.get(1)?,
                        digest: row.get(2)?,
                    },
                ))
            },
        )
        .optional()?;
    let Some((operation_id, source)) = prepared else {
        return Ok(None);
    };
    let Some(evidence_id) =
        team_wire::started_receipt_evidence(tx, id, &operation_id, &request.case_id, now)?
    else {
        return Ok(None);
    };
    let evidence_matches: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM project_evidence e
         WHERE e.id=?1 AND e.revision=?2 AND e.digest=?3
           AND e.shared_at<=?4 AND ?4<e.expires_at
           AND NOT EXISTS (SELECT 1 FROM project_cutoffs c
               WHERE c.case_id=e.case_id AND e.id<=c.through_id))",
        params![evidence_id, source.revision, source.digest, now],
        |row| row.get(0),
    )?;
    Ok(evidence_matches.then(|| DocumentReadback {
        case_id: request.case_id.clone(),
        source,
        executor: execution.executor,
        receipt,
    }))
}

fn require_owner(
    connection: &Connection,
    owner: &FixtureCaller,
    id: &str,
) -> Result<StoredExecution, Error> {
    let execution = execution::require_execution(connection, id)?;
    if execution.owner != owner.0 {
        return Err(Error::ExecutionUnavailable);
    }
    Ok(execution)
}

const REPORT_QUERY: &str =
    "SELECT report_id, execution_id, observer, device, physical_id, target_id, finding, detail,
            digest, observed_at FROM execution_effect_reports";

fn report_from_row(row: &Row<'_>) -> rusqlite::Result<EffectReportReceipt> {
    let finding = match row.get::<_, String>(6)?.as_str() {
        "unknown" => EffectFinding::Unknown(row.get(7)?),
        "mismatch" => EffectFinding::Mismatch(row.get(8)?),
        "absent" => EffectFinding::AuthoritativeAbsence(row.get(7)?),
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(EffectReportReceipt {
        report: ExecutionEffectReport {
            id: row.get(0)?,
            execution_id: row.get(1)?,
            device: row.get(3)?,
            physical_id: row.get(4)?,
            target_id: row.get(5)?,
            finding,
        },
        observer: row.get(2)?,
        observed_at: row.get(9)?,
    })
}

mod appointment;
mod artifact;
mod attention;
mod budget;
mod cache_candidate;
mod claim;
mod decision;
mod execution;
mod handoff;
mod m2_origin;
mod project_memory;
mod read_gap;
mod readback_agents;
mod readback_projection;
mod readback_snapshot;
mod readback_source;
mod settlement;
#[cfg(unix)]
mod skill_transfer;
mod team;
#[cfg(unix)]
pub mod team_bridge;
#[cfg(unix)]
mod team_document;
pub mod team_wire;
mod wiki;

pub use appointment::*;
pub use artifact::*;
pub use attention::*;
pub use budget::*;
pub use cache_candidate::*;
pub use claim::*;
pub use decision::*;
pub use execution::*;
pub use handoff::*;
pub use m2_origin::*;
pub use project_memory::*;
pub use read_gap::*;
pub use readback_projection::*;
pub use readback_snapshot::*;
pub use settlement::*;
#[cfg(unix)]
pub use skill_transfer::*;
pub use team::*;
pub use wiki::*;

use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::{path::Path, time::Duration};

const BASELINE_SCHEMA_VERSION: i64 = 2;
const DECISION_SCHEMA_VERSION: i64 = 3;
const EXECUTION_SCHEMA_VERSION: i64 = 4;
const ATTENTION_SCHEMA_VERSION: i64 = 5;
const APPOINTMENT_SCHEMA_VERSION: i64 = 6;
const M2_ORIGIN_SCHEMA_VERSION: i64 = 7;
const M2_EVIDENCE_SCHEMA_VERSION: i64 = 8;
const M2_HANDOFF_SCHEMA_VERSION: i64 = 9;
const M2_ENROLLMENT_SCHEMA_VERSION: i64 = 10;
// Opt in only on team admission. Older clients must
// reject those ledgers instead of ignoring the additional authority checks.
const TEAM_SCHEMA_VERSION: i64 = 11;
const PROJECT_SCHEMA_VERSION: i64 = 12;
const DOCUMENT_SCHEMA_VERSION: i64 = 13;
const ACCEPTED_HANDOFF_SCHEMA_VERSION: i64 = 14;

#[derive(Debug, Clone)]
pub struct FixtureCaller(String);

impl FixtureCaller {
    /// Constructs a caller from the principal supplied by the trusted fixture adapter.
    /// The adapter is responsible for authenticating the principal before calling this.
    pub fn from_trusted_adapter(principal: impl Into<String>) -> Self {
        Self(principal.into())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    /// Inclusive start according to the trusted fixture clock.
    pub from: i64,
    /// Exclusive end according to the trusted fixture clock.
    pub until: i64,
}

pub struct Ledger {
    connection: Connection,
}

impl Ledger {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::from_connection(Connection::open(std::path::absolute(path)?)?, true)
    }

    /// Opens an enrolled ledger without creating a new file.
    /// A partial C5 schema is rejected before any optional tables or migrations
    /// can mask missing history.
    pub fn open_existing(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::from_connection(Self::connect_existing(path)?, false)
    }

    fn connect_existing(path: impl AsRef<Path>) -> Result<Connection, Error> {
        Ok(Connection::open_with_flags(
            std::path::absolute(path)?,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?)
    }

    /// Open the already enrolled schema with its normal write-fence markers.
    /// The caller can install needed tables within its own write transaction.
    #[cfg(unix)]
    fn open_enrolled_for_write(path: impl AsRef<Path>) -> Result<Self, Error> {
        let ledger = Self::configure_connection(Self::connect_existing(path)?)?;
        let version: i64 = ledger
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        if !(TEAM_SCHEMA_VERSION..=ACCEPTED_HANDOFF_SCHEMA_VERSION).contains(&version) {
            return Err(Error::UnsupportedSchema(version));
        }
        Ok(ledger)
    }

    fn configure_connection(connection: Connection) -> Result<Self, Error> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch("PRAGMA foreign_keys = ON; PRAGMA synchronous = FULL;")?;
        // Capability marker for cooperating ledger versions. A v10 client
        // already holding this file open cannot compile v11 write triggers.
        use rusqlite::functions::FunctionFlags;
        connection.create_scalar_function(
            "agentcottage_v11",
            0,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS,
            |_| Ok(1_i64),
        )?;
        let ledger = Self { connection };
        ledger.connection.create_scalar_function(
            "agentcottage_v12",
            0,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS,
            |_| Ok(1_i64),
        )?;
        ledger.connection.create_scalar_function(
            "agentcottage_v13",
            0,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS,
            |_| Ok(1_i64),
        )?;
        ledger.connection.create_scalar_function(
            "agentcottage_v14",
            0,
            FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS,
            |_| Ok(1_i64),
        )?;
        Ok(ledger)
    }

    fn from_connection(connection: Connection, initialize: bool) -> Result<Self, Error> {
        let mut ledger = Self::configure_connection(connection)?;
        let tx = ledger.write_transaction()?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version == 0 {
            if !initialize {
                return Err(Error::UnsupportedSchema(version));
            }
            let has_schema: bool =
                tx.query_row("SELECT EXISTS (SELECT 1 FROM sqlite_schema)", [], |row| {
                    row.get(0)
                })?;
            if has_schema {
                return Err(Error::UnsupportedSchema(version));
            }
            tx.execute_batch(include_str!("schema.sql"))?;
        } else if !(BASELINE_SCHEMA_VERSION..=ACCEPTED_HANDOFF_SCHEMA_VERSION).contains(&version) {
            return Err(Error::UnsupportedSchema(version));
        }
        // Check C5 history before installing optional tables or migrating.
        cache_candidate::c5_schema_installed(&tx)?;
        if version < DECISION_SCHEMA_VERSION {
            tx.execute_batch(include_str!("decisions.sql"))?;
        }
        if version < EXECUTION_SCHEMA_VERSION {
            tx.execute_batch(include_str!("execution.sql"))?;
        }
        if version < ATTENTION_SCHEMA_VERSION {
            tx.execute_batch(include_str!("attention.sql"))?;
        }
        if version < APPOINTMENT_SCHEMA_VERSION {
            tx.execute_batch(include_str!("appointments.sql"))?;
        }
        if version < M2_ORIGIN_SCHEMA_VERSION {
            tx.execute_batch(include_str!("m2_origin.sql"))?;
        }
        if version < M2_EVIDENCE_SCHEMA_VERSION {
            tx.execute_batch(include_str!("m2_origin_evidence.sql"))?;
        }
        if version < M2_HANDOFF_SCHEMA_VERSION {
            tx.execute_batch(include_str!("m2_handoff.sql"))?;
        }
        if version < M2_ENROLLMENT_SCHEMA_VERSION {
            tx.execute_batch(include_str!("m2_origin_enrollment.sql"))?;
            tx.pragma_update(None, "user_version", M2_ENROLLMENT_SCHEMA_VERSION)?;
        }
        if !tx.table_exists(None, "wiki_approval_reads")? {
            tx.execute_batch(include_str!("wiki_access.sql"))?;
        }
        project_memory::install(&tx)?;
        cache_candidate::install(&tx)?;
        team_wire::install(&tx)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS team_writes(
              execution_id TEXT PRIMARY KEY NOT NULL REFERENCES execution_outbox(id),
              operation_id TEXT NOT NULL UNIQUE REFERENCES bridge_operations(operation_id),
              directory TEXT NOT NULL, original TEXT NOT NULL,
              staged TEXT, attempts INTEGER NOT NULL DEFAULT 0 CHECK(attempts IN (0,1)),
              CHECK((attempts=0)=(staged IS NULL))
            );",
        )?;
        readback_source::install(&tx)?;
        if version >= TEAM_SCHEMA_VERSION {
            tx.prepare("SELECT appointment_id, epoch, max_units FROM team_admissions LIMIT 0")?;
            tx.prepare("SELECT approval_id, appointment_id FROM team_plan_observers LIMIT 0")?;
            // Older handoff ledgers stored accepted scopes without a version
            // transition. An outstanding offer alone has no successor scope.
            if version < ACCEPTED_HANDOFF_SCHEMA_VERSION
                && tx.table_exists(None, "team_offers")?
                && tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM team_offers WHERE successor IS NOT NULL)",
                    [],
                    |row| row.get::<_, bool>(0),
                )?
            {
                tx.pragma_update(None, "user_version", ACCEPTED_HANDOFF_SCHEMA_VERSION)?;
            }
            install_write_fence(&tx)?;
        }
        tx.commit()?;
        Ok(ledger)
    }

    fn write_transaction(&mut self) -> rusqlite::Result<Transaction<'_>> {
        self.connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("state file error: {0}")]
    StateFile(#[from] std::io::Error),
    #[error("SQLite ledger error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("unsupported ledger schema version {0}; use a fresh state file")]
    UnsupportedSchema(i64),
    #[error("no live, permitted route for this native session and physical workspace")]
    NoRoute,
    #[error("request ID is already bound to a different claim")]
    RequestConflict,
    #[error("this case step has an outstanding claim")]
    CaseBusy,
    #[error("this native target has an outstanding claim")]
    TargetBusy,
    #[error("this physical workspace has an outstanding claim")]
    PhysicalTargetBusy,
    #[error("claim unavailable to this principal")]
    ClaimUnavailable,
    #[error("claim cannot enter the requested state")]
    InvalidTransition,
    #[error("wiki access denied")]
    WikiDenied,
    #[error("case unavailable to this principal or outside its active interval")]
    CaseDenied,
    #[error("case ID already exists")]
    CaseExists,
    #[error("case start grant is missing, out of scope, revoked or outside its active interval")]
    CaseGrantDenied,
    #[error("case approval ID already exists")]
    CaseApprovalExists,
    #[error("case approval is unavailable")]
    CaseApprovalUnavailable,
    #[error("case decision is held: {0}")]
    DecisionHeld(HoldReason),
    #[error("the source revision or digest differs from the reviewed source")]
    SourceChanged,
    #[error("the target identity or digest differs from the approved target")]
    TargetChanged,
    #[error(
        "attention requires source routes with unambiguous endpoints and a distinct witness roster"
    )]
    InvalidAttentionQuestion,
    #[error("attention question unavailable")]
    AttentionQuestionUnavailable,
    #[error("attention contact unavailable for this operation")]
    AttentionContactUnavailable,
    #[error(
        "coverage proof must match the current question and be attested by an enrolled witness"
    )]
    CoverageDenied,
    #[error("the approval has no execution plan")]
    ExecutionPlanUnavailable,
    #[error("the approval is bound to another execution")]
    ExecutionApprovalBound,
    #[error("execution unavailable to this principal")]
    ExecutionUnavailable,
    #[error("role or appointment unavailable to this principal")]
    AppointmentUnavailable,
    #[error("the role already has a current appointment")]
    RoleOccupied,
    #[error("appointment is outside its term, fenced or in a stale authority epoch")]
    AppointmentInactive,
    #[error("the grant or execution plan exceeds the appointed role scope")]
    AppointmentScopeMismatch,
    #[error("the role authority epoch has reached its limit")]
    AuthorityEpochExhausted,
    #[error("connector acknowledgment must match the current cutoff and approved connector")]
    ConnectorDenied,
    #[error("effect observation requires the approved independent observer")]
    ObserverDenied,
    #[error("effect observation does not match the approved target and result")]
    EffectMismatch,
    #[error("effect report requires an exact target and valid, current reconciliation evidence")]
    InvalidEffectReport,
    #[error("effect report ID is bound to a different observation")]
    EffectReportConflict,
    #[error("invalid M2 run anchor scope or lease")]
    M2InvalidAnchor,
    #[error("M2 signer trust or signature verification failed")]
    M2SignatureDenied,
    #[error("M2 connection or origin journal differs from the verified anchor")]
    M2OriginMismatch,
    #[error("M2 enrollment scope or owner-approved source is invalid")]
    M2InvalidEnrollment,
    #[error("the origin ledger is already bound to a different enrollment")]
    M2EnrollmentConflict,
    #[error("M2 preparation or independent baseline differs from the approved execution")]
    M2PreparationMismatch,
    #[error("M2 request is outside its permitted start window")]
    M2RequestExpired,
    #[error("M2 request ID or execution already has a different start binding")]
    M2RequestConflict,
    #[error("the M2 execution requires the signed origin entrypoint")]
    M2SignedStartRequired,
    #[error("the original M2 receipt is unavailable or has failed verification")]
    M2ReceiptUnavailable,
    #[error("invalid M2 signed payload")]
    M2InvalidPayload,
    #[error("the M2 preparation was cancelled")]
    M2PreparationCancelled,
    #[error("the signed M2 receiver journal is missing or does not match the enrollment")]
    M2ReceiverJournalMismatch,
    #[error("the M2 checkout, README or prepared preimage does not match the approved scope")]
    M2TargetMismatch,
    #[error("independent M2 proof disagrees with the adapter route or clock")]
    M2RouteEvidenceMismatch,
    #[error("signed M2 receiver evidence does not bind this exact request and start")]
    M2ReceiverEvidenceMismatch,
    #[error("the exact M2 request was closed without issuance while offline")]
    M2OfflineFinal,
    #[error("the M2 effect is uncertain and remains held")]
    M2EffectUncertain,
    #[error("OS randomness for M2 enrollment is unavailable")]
    M2RandomUnavailable,
    #[error("OS clock for M2 is unavailable")]
    M2ClockUnavailable,
    #[error("M2 settlement requires signed independent read-back")]
    M2SignedSettlementRequired,
    #[error("M2 handoff requires the exact independently confirmed origin evidence")]
    M2HandoffUnverified,
    #[error("M2 handoff receipt does not match the approved scope or archived bytes")]
    M2HandoffConflict,
    #[error("M2 handoff acceptance has not been recorded")]
    M2HandoffUnaccepted,
    #[error("execution budget unavailable to this case owner")]
    BudgetUnavailable,
    #[error("the execution exceeds the available budget")]
    BudgetExceeded,
    #[error("the budget has an unresolved disputed cost report")]
    BudgetDisputed,
    #[error("cost settlement requires the approved accountant")]
    AccountantDenied,
    #[error("cost report requires a receipt ID and nonnegative units")]
    InvalidCostReport,
    #[error("artifact identity, version, digest or destination does not match")]
    ArtifactMismatch,
    #[error("payload does not match the required SHA-256")]
    DigestMismatch,
    #[error("approval is missing, revoked, outside its active interval or in a stale epoch")]
    ApprovalInactive,
    #[error("artifact version already installed under another approval")]
    ArtifactAlreadyInstalled,
    #[error("artifact epoch cannot move backward")]
    EpochRegression,
}

fn team_schema(connection: &Connection) -> rusqlite::Result<bool> {
    connection.pragma_query_value(None, "user_version", |r| {
        Ok(r.get::<_, i64>(0)? >= TEAM_SCHEMA_VERSION)
    })
}

fn ensure_team_schema(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    if !team_schema(tx)? {
        tx.execute_batch(
            "CREATE TABLE team_admissions (
            appointment_id TEXT PRIMARY KEY NOT NULL,
            epoch INTEGER NOT NULL,
            max_units INTEGER NOT NULL CHECK (max_units >= 0),
            FOREIGN KEY (appointment_id, epoch) REFERENCES appointments (id, issued_epoch)
        );
        CREATE TABLE team_plan_observers (
            approval_id TEXT PRIMARY KEY NOT NULL REFERENCES case_approvals (id),
            appointment_id TEXT NOT NULL REFERENCES team_admissions (appointment_id)
        );",
        )?;
        install_write_fence(tx)?;
        tx.pragma_update(None, "user_version", TEAM_SCHEMA_VERSION)?;
    }
    Ok(())
}

// A document start may follow an accepted handoff on the same ledger.
fn require_schema_version(tx: &Transaction<'_>, minimum: i64) -> rusqlite::Result<()> {
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if version < minimum {
        tx.pragma_update(None, "user_version", minimum)?;
        install_write_fence(tx)?;
    }
    Ok(())
}

// Install in the same immediate transaction as activation. SQLite invalidates
// cached statements on schema changes. This fences old clients, not arbitrary
// SQL issued by someone with write access to the file.
fn install_write_fence(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS team_readbacks (
            execution_id TEXT NOT NULL REFERENCES execution_outbox(id),
            appointment_id TEXT NOT NULL REFERENCES team_admissions(appointment_id),
            authorized_at INTEGER NOT NULL,
            PRIMARY KEY(execution_id, appointment_id)
        );",
    )?;
    install_table_write_fences(tx, None)
}

fn install_table_write_fences(tx: &Transaction<'_>, only: Option<&str>) -> rusqlite::Result<()> {
    let version: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let marker = if version == ACCEPTED_HANDOFF_SCHEMA_VERSION {
        "v14"
    } else if version == DOCUMENT_SCHEMA_VERSION {
        "v13"
    } else if version == PROJECT_SCHEMA_VERSION {
        "v12"
    } else {
        "v11"
    };
    let mut statement = tx.prepare(
        "WITH operations(op) AS (VALUES ('INSERT'), ('UPDATE'), ('DELETE'))
         SELECT t.name, op FROM sqlite_schema t CROSS JOIN operations
         WHERE t.type = 'table' AND t.name NOT GLOB 'sqlite_*'
           AND (?2 IS NULL OR t.name=?2)
           AND NOT EXISTS (SELECT 1 FROM sqlite_schema g WHERE g.type = 'trigger'
               AND g.name = ?1 || '_' || op || '_' || t.name)",
    )?;
    let missing = statement
        .query_map(rusqlite::params![marker, only], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (table, op) in missing {
        let name = table.replace('"', "\"\"");
        tx.execute_batch(&format!(
            r#"CREATE TRIGGER "{marker}_{op}_{name}" BEFORE {op} ON "{name}"
               WHEN agentcottage_{marker}() <> 1 BEGIN SELECT RAISE(ABORT,'obsolete ledger client'); END;"#
        ))?;
    }
    Ok(())
}

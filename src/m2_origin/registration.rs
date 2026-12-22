use super::{M2Connection, M2Envelope, VerifiedM2Anchor, anchor, evidence};
use crate::{
    AppointmentAuthority, AppointmentSpec, CaseApproval, CaseSpec, CaseStartGrant, Error,
    ExecutionBudget, ExecutionPlan, FixtureCaller, FixtureRoute, Ledger, RoleSpec, RouteAccess,
    SourceObservation, SourceVersion, WikiGrant, WikiOperation, WikiScope, sha256,
};
use ed25519_dalek::SigningKey;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::ErrorKind, time::Duration};
use tempfile::NamedTempFile;

pub const M2_ENROLLMENT_DOMAIN: &str = "agentcottage/m2/origin-enrollment/v1";

/// Source fields describe a versioned fact the owner has reviewed and adopted for the pilot.
/// This records provenance under the owner in the ledger.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2EnrollmentSpec {
    pub role_id: String,
    pub grant_id: String,
    pub budget_id: String,
    pub purpose: String,
    pub source_document: String,
    pub source_revision: i64,
    pub source_observed_at: i64,
    pub max_source_age: i64,
    pub source_body: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SignedEnrollment {
    anchor_digest: [u8; 32],
    signer_pin: [u8; 32],
    spec: M2EnrollmentSpec,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2EnrollmentReceipt {
    pub anchor_digest: [u8; 32],
    pub signer_pin: [u8; 32],
    pub enrollment_digest: [u8; 32],
    pub case_id: String,
    pub approval_id: String,
    pub grant_id: String,
    pub budget_id: String,
    pub max_units: i64,
    pub authority: AppointmentAuthority,
    pub source_revision: i64,
    pub source_digest: [u8; 32],
    pub enrolled_at: i64,
    pub effective_at: i64,
}

/// Signs the owner's explicit enrollment inputs separately from the four-party run anchor.
pub fn sign_m2_enrollment(
    anchor: &VerifiedM2Anchor,
    spec: M2EnrollmentSpec,
    key: &SigningKey,
) -> Result<M2Envelope, Error> {
    evidence::require_key(key, anchor.keys.owner)?;
    validate_spec(&spec)?;
    let signed = evidence::sign(
        M2_ENROLLMENT_DOMAIN,
        &SignedEnrollment {
            anchor_digest: anchor.digest(),
            signer_pin: anchor.pin,
            spec,
        },
        key,
    )?;
    if signed.payload.len() > anchor::MAX_PAYLOAD_BYTES {
        return Err(Error::M2InvalidEnrollment);
    }
    Ok(signed)
}

/// Creates the product origin ledger for an approved isolated run, without preparing
/// an execution, claiming a target, or granting start authority before the signed lease.
pub fn enroll_m2_origin(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    enrollment: &M2Envelope,
    key: &SigningKey,
    clock: impl Fn() -> Result<i64, Error>,
) -> Result<M2EnrollmentReceipt, Error> {
    evidence::require_key(key, anchor.keys.owner)?;
    evidence::require_connection(anchor, connection)?;
    let signed: SignedEnrollment =
        anchor::open(M2_ENROLLMENT_DOMAIN, enrollment, &anchor.keys.owner)?;
    if signed.anchor_digest != anchor.digest()
        || signed.signer_pin != anchor.pin
        || anchor.scope.authority.epoch != 0
    {
        return Err(Error::M2InvalidEnrollment);
    }
    let spec = signed.spec;
    validate_spec(&spec)?;

    let path = &anchor.scope.origin_journal;
    let parent = path.parent().ok_or(Error::M2OriginMismatch)?;
    if parent.canonicalize()?.as_path() != parent {
        return Err(Error::M2OriginMismatch);
    }
    let digest = enrollment.digest();
    match path.symlink_metadata() {
        Ok(_) => return recover_enrollment(anchor, connection, digest),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }

    let now = clock()?;
    let window = anchor.scope.lease;
    if now < spec.source_observed_at || now >= window.until {
        return Err(Error::M2InvalidEnrollment);
    }
    let effective_at = now.max(window.from);
    let temporary = NamedTempFile::new_in(parent)?;
    let mut ledger = Ledger::open(temporary.path())?;
    let receipt = seed_ledger(&mut ledger, anchor, &spec, digest, now, effective_at)?;
    drop(ledger);
    temporary.as_file().sync_all()?;
    let publishing_at = clock()?;
    if publishing_at < now || publishing_at >= window.until {
        return Err(Error::M2RequestExpired);
    }
    match temporary.persist_noclobber(path) {
        Ok(_) => File::open(parent)?.sync_all()?,
        Err(error) if error.error.kind() == ErrorKind::AlreadyExists => {
            return recover_enrollment(anchor, connection, digest);
        }
        Err(error) => return Err(error.error.into()),
    }
    Ok(receipt)
}

fn validate_spec(spec: &M2EnrollmentSpec) -> Result<(), Error> {
    let ids = [
        &spec.role_id,
        &spec.grant_id,
        &spec.budget_id,
        &spec.purpose,
        &spec.source_document,
    ];
    if ids.into_iter().any(|id| !anchor::valid_id(id))
        || spec.source_revision <= 0
        || spec.source_observed_at < 0
        || spec.max_source_age < 0
        || spec.source_body.trim().is_empty()
    {
        return Err(Error::M2InvalidEnrollment);
    }
    Ok(())
}

fn seed_ledger(
    ledger: &mut Ledger,
    anchor: &VerifiedM2Anchor,
    spec: &M2EnrollmentSpec,
    enrollment_digest: [u8; 32],
    now: i64,
    effective_at: i64,
) -> Result<M2EnrollmentReceipt, Error> {
    let run = &anchor.scope;
    let native = &run.execution.native_target;
    let owner = FixtureCaller::from_trusted_adapter(&run.actors.owner);
    let executor = FixtureCaller::from_trusted_adapter(&run.actors.executor);
    let window = run.lease;
    let source_scope = WikiScope {
        owner: run.actors.owner.clone(),
        document: spec.source_document.clone(),
        case_id: run.execution.case_id.clone(),
        purpose: spec.purpose.clone(),
    };
    ledger.create_case(
        &owner,
        &CaseSpec {
            scope: source_scope.clone(),
            target: run.checkout.target_id.clone(),
            window,
            max_source_age: spec.max_source_age,
        },
    )?;
    ledger.grant_wiki_access(
        &owner,
        &WikiGrant {
            id: "m2-enrollment-source-read".into(),
            principal: run.actors.owner.clone(),
            scope: source_scope,
            operation: WikiOperation::Read,
            window,
        },
    )?;
    ledger.record_source(
        &owner,
        &SourceObservation {
            document: spec.source_document.clone(),
            revision: spec.source_revision,
            observed_at: spec.source_observed_at,
            effective: window,
            body: spec.source_body.clone(),
        },
    )?;
    ledger.create_execution_budget(
        &owner,
        &ExecutionBudget {
            id: spec.budget_id.clone(),
            limit: 0,
            accountant: run.actors.owner.clone(),
        },
    )?;
    // Keep the signed spec and digest intact. Reserved names in a legacy
    // M2 enrollment identify a local role, never a team admission.
    let local_role = if crate::RolePolicy::actions(&spec.role_id).is_some() {
        format!("m2:{}", spec.role_id)
    } else {
        spec.role_id.clone()
    };
    ledger.create_role(
        &owner,
        &RoleSpec {
            id: local_role.clone(),
            purpose: spec.purpose.clone(),
            target_id: run.checkout.target_id.clone(),
            device: native.device.clone(),
            physical_id: native.physical_id.clone(),
            budget_id: spec.budget_id.clone(),
        },
    )?;
    let authority = ledger.appoint(
        &owner,
        &AppointmentSpec {
            id: run.authority.appointment_id.clone(),
            role_id: local_role,
            principal: run.actors.executor.clone(),
            connector: run.actors.executor.clone(),
            window,
        },
        now,
    )?;
    if authority != run.authority {
        return Err(Error::M2InvalidEnrollment);
    }
    ledger.grant_appointment_start(
        &owner,
        &authority.appointment_id,
        &CaseStartGrant {
            id: spec.grant_id.clone(),
            case_id: run.execution.case_id.clone(),
            principal: run.actors.executor.clone(),
            window,
        },
        effective_at,
    )?;
    ledger.register_route(
        &executor,
        &FixtureRoute {
            id: run.connection.route_id.clone(),
            profile: run.connection.pairing.clone(),
            target: native.clone(),
            access: RouteAccess::Execute,
            window,
        },
    )?;
    let source_digest = sha256(spec.source_body.as_bytes());
    // Approval takes effect when its lease becomes active. The receipt retains
    // the separate actual enrollment timestamp.
    ledger.approve_execution(
        &owner,
        &CaseApproval {
            id: run.execution.approval_id.clone(),
            case_id: run.execution.case_id.clone(),
            grant_id: spec.grant_id.clone(),
            source: SourceVersion {
                revision: spec.source_revision,
                digest: source_digest,
            },
            target: super::approved_target(anchor),
        },
        &ExecutionPlan {
            native_target: native.clone(),
            budget_id: spec.budget_id.clone(),
            max_units: 0,
            observer: run.actors.observer.clone(),
            effect_digest: run.checkout.after_digest,
        },
        effective_at,
    )?;
    let receipt = M2EnrollmentReceipt {
        anchor_digest: anchor.digest(),
        signer_pin: anchor.pin,
        enrollment_digest,
        case_id: run.execution.case_id.clone(),
        approval_id: run.execution.approval_id.clone(),
        grant_id: spec.grant_id.clone(),
        budget_id: spec.budget_id.clone(),
        max_units: 0,
        authority,
        source_revision: spec.source_revision,
        source_digest,
        enrolled_at: now,
        effective_at,
    };
    let bytes = anchor::encode(&receipt)?;
    ledger.connection.execute(
        "INSERT INTO m2_origin_enrollment
         (singleton, execution_id, approval_id, grant_id, anchor_digest, signer_pin,
          enrollment_digest, receipt, receipt_digest)
         VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            run.execution.id,
            receipt.approval_id,
            receipt.grant_id,
            receipt.anchor_digest,
            receipt.signer_pin,
            enrollment_digest,
            bytes,
            sha256(&bytes)
        ],
    )?;
    Ok(receipt)
}

fn recover_enrollment(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    digest: [u8; 32],
) -> Result<M2EnrollmentReceipt, Error> {
    let path = &anchor.scope.origin_journal;
    if !path.symlink_metadata()?.is_file() {
        return Err(Error::M2OriginMismatch);
    }
    let ledger = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    ledger.busy_timeout(Duration::from_secs(5))?;
    super::require_origin(&ledger, anchor, connection)?;
    let tx = ledger.unchecked_transaction()?;
    let registered: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = 'm2_origin_enrollment' AND type = 'table')",
        [],
        |row| row.get(0),
    )?;
    if !registered {
        return Err(Error::M2EnrollmentConflict);
    }
    require_enrolled_anchor(&tx, anchor)?;
    let (archived_digest, bytes, bytes_digest): ([u8; 32], Vec<u8>, [u8; 32]) = tx
        .query_row(
            "SELECT enrollment_digest, receipt, receipt_digest FROM m2_origin_enrollment",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or(Error::M2EnrollmentConflict)?;
    if archived_digest != digest || sha256(&bytes) != bytes_digest {
        return Err(Error::M2EnrollmentConflict);
    }
    let receipt: M2EnrollmentReceipt = anchor::decode(&bytes)?;
    if receipt.anchor_digest != anchor.digest()
        || receipt.signer_pin != anchor.pin
        || receipt.enrollment_digest != digest
    {
        return Err(Error::M2EnrollmentConflict);
    }
    Ok(receipt)
}

pub(super) fn require_enrolled_anchor(
    ledger: &Connection,
    anchor: &VerifiedM2Anchor,
) -> Result<(), Error> {
    let scope: Option<([u8; 32], [u8; 32])> = ledger
        .query_row(
            "SELECT anchor_digest, signer_pin FROM m2_origin_enrollment",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    if scope.is_some_and(|registered| registered != (anchor.digest(), anchor.pin)) {
        return Err(Error::M2EnrollmentConflict);
    }
    Ok(())
}

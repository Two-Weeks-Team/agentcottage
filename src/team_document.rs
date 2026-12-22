//! Single registered synthetic document. The parent chooses a private
//! workspace as cwd. No path or document text comes from a request.
use crate::{
    CaseApproval, Decision, Error, ExecutionPlan, ExecutionRequest, FixtureCaller, Ledger,
    NativeTarget, SourceVersion, StartAttempt, TargetSnapshot, decision, execution, sha256,
    team_wire::TeamEnvelopeV1,
};
use rusqlite::{OptionalExtension, Transaction, params};
use rustix::fs::{Mode, OFlags, XattrFlags, fsetxattr, open};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, Metadata},
    io::{Read, Write},
    os::unix::fs::MetadataExt,
    path::Path,
};

const TARGET: &str = "schedule.md";
const BEFORE: &[u8] = b"Deadline 2026-12-22";
const AFTER: &[u8] = b"Deadline 2026-12-27";
const MARKER: &str = "user.agentcottage.operation";

fn identity(m: &Metadata) -> String {
    format!("{}-{}", m.dev(), m.ino())
}
fn version(m: &Metadata) -> String {
    format!("{}-{}-{}", identity(m), m.mtime(), m.mtime_nsec())
}
fn exact_file(bytes: &[u8]) -> Result<File, Error> {
    exact_file_in(Path::new("."), bytes)
}

fn exact_file_in(root: &Path, bytes: &[u8]) -> Result<File, Error> {
    if !fs::read_dir(root)?.any(|entry| entry.is_ok_and(|e| e.file_name() == TARGET)) {
        return Err(Error::TargetChanged);
    }
    let file = File::from(
        open(
            root.join(TARGET),
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| Error::TargetChanged)?,
    );
    let stat = file.metadata()?;
    if !stat.is_file() || stat.nlink() != 1 || stat.len() != bytes.len() as u64 {
        return Err(Error::TargetChanged);
    }
    let mut contents = Vec::new();
    (&file)
        .take(bytes.len() as u64 + 1)
        .read_to_end(&mut contents)?;
    let current = fs::symlink_metadata(root.join(TARGET))?;
    if contents != bytes || current.nlink() != 1 || identity(&current) != identity(&stat) {
        return Err(Error::TargetChanged);
    }
    Ok(file)
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(crate) struct Binding {
    directory: String,
    original: String,
    grant: String,
    worker: String,
    observer: String,
    observer_assignment: String,
    route: String,
    budget: String,
    native: NativeTarget,
}

// Capture the live authority at preparation. A new grant, even with the
// same scope, or another observer must not silently inherit the decision.
pub(crate) fn binding(
    tx: &Transaction<'_>,
    e: &TeamEnvelopeV1,
    assignment: &str,
    now: i64,
) -> Result<Binding, Error> {
    if e.case_id != "due-01"
        || e.target_id != TARGET
        || e.revision != 2
        || e.target_digest != hex(BEFORE)
        || e.draft_digest != hex(AFTER)
        || e.source_digest != hex(b"2026-12-27")
    {
        return Err(Error::TargetChanged);
    }
    let directory = identity(&fs::metadata(".")?);
    let original = identity(&exact_file(BEFORE)?.metadata()?);
    let binding = tx
        .query_row(
            "SELECT g.id,a.principal,o.principal,o.id,z.id,r.budget_id,r.device,r.physical_id
        FROM appointments a JOIN roles r ON r.id=a.role_id
        JOIN appointment_grants b ON b.appointment_id=a.id AND b.epoch=r.epoch
        JOIN case_start_grants g ON g.id=b.grant_id AND g.principal=a.principal
        JOIN routes z ON z.principal=a.principal AND z.device=r.device
             AND z.physical_id=r.physical_id AND z.provider='team.v1' AND z.session=a.id
        JOIN roles v ON v.id='observer' AND v.owner=r.owner AND v.purpose=r.purpose
             AND v.target_id=r.target_id AND v.device=r.device AND v.physical_id=r.physical_id
        JOIN appointments o ON o.role_id=v.id AND o.issued_epoch=v.epoch
        JOIN team_admissions t ON t.appointment_id=o.id AND t.epoch=v.epoch
        WHERE a.id=?1 AND g.case_id=?2 AND r.id='executor' AND g.revoked=0
          AND g.valid_from<=?3 AND ?3<g.valid_until
          AND z.can_execute=1 AND z.valid_from<=?3 AND ?3<z.valid_until
          AND o.state='active' AND o.issued_at<=?3 AND o.valid_from<=?3 AND ?3<o.valid_until
        ORDER BY g.id,z.id LIMIT 1",
            params![assignment, e.case_id, now],
            |r| {
                Ok(Binding {
                    directory,
                    original,
                    grant: r.get(0)?,
                    worker: r.get(1)?,
                    observer: r.get(2)?,
                    observer_assignment: r.get(3)?,
                    route: r.get(4)?,
                    budget: r.get(5)?,
                    native: NativeTarget {
                        device: r.get(6)?,
                        provider: "team.v1".into(),
                        session: assignment.into(),
                        physical_id: r.get(7)?,
                    },
                })
            },
        )
        .optional()?
        .ok_or(Error::CaseGrantDenied)?;
    crate::handoff::require_accepted_case(tx, &binding.observer_assignment, &e.case_id)?;
    Ok(binding)
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    sha256(bytes).iter().fold(String::new(), |mut s, b| {
        write!(&mut s, "{b:02x}").unwrap();
        s
    })
}

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Start {
    pub(crate) execution_id: String,
    started_at: i64,
}

// The durable start is the only authority to publish. Replays never get
// another write permit, including a crash between commit and publish.
pub(crate) fn start(
    tx: &Transaction<'_>,
    e: &TeamEnvelopeV1,
    bound: &Binding,
    now: i64,
) -> Result<Start, Error> {
    let case = decision::active_case(tx, &e.case_id, now)?;
    let Decision::Ready(source) = decision::resolve_source(tx, &case, now)? else {
        return Err(Error::CaseDenied);
    };
    let target = TargetSnapshot {
        id: TARGET.into(),
        digest: sha256(BEFORE),
    };
    let id = format!("team:{}", e.operation_id);
    let request = ExecutionRequest {
        id: id.clone(),
        case_id: e.case_id.clone(),
        approval_id: id.clone(),
        native_target: bound.native.clone(),
    };
    let plan = ExecutionPlan {
        native_target: bound.native.clone(),
        budget_id: bound.budget.clone(),
        max_units: 0,
        observer: bound.observer.clone(),
        effect_digest: sha256(AFTER),
    };
    let worker = FixtureCaller(bound.worker.clone());
    execution::approve_on(
        tx,
        &case.owner,
        &CaseApproval {
            id: id.clone(),
            case_id: e.case_id.clone(),
            grant_id: bound.grant.clone(),
            source: SourceVersion {
                revision: e.revision,
                digest: source.version.digest,
            },
            target: target.clone(),
        },
        &plan,
        now,
    )?;
    execution::prepare_execution_on(tx, &worker, &request, &target, &[&bound.route], now)?;
    let StartAttempt::Started(receipt) =
        execution::consume_execution_start_on(tx, &worker, &request, &target, now)?
    else {
        return Err(Error::RequestConflict);
    };
    tx.execute(
        "INSERT INTO team_writes(execution_id,operation_id,directory,original) VALUES(?1,?2,?3,?4)",
        params![id, e.operation_id, bound.directory, bound.original],
    )?;
    // A v12 client cannot distinguish a fixture observation from a
    // document that requires an independently inspected operation marker.
    crate::require_schema_version(tx, crate::DOCUMENT_SCHEMA_VERSION)?;
    Ok(Start {
        execution_id: receipt.execution_id,
        started_at: receipt.started_at,
    })
}

impl Start {
    pub(crate) fn publish(
        &self,
        db: &mut Ledger,
        operation: &str,
        bound: &Binding,
    ) -> Result<(), Error> {
        let check = || -> Result<(), Error> {
            if identity(&fs::metadata(".")?) != bound.directory
                || identity(&exact_file(BEFORE)?.metadata()?) != bound.original
            {
                return Err(Error::TargetChanged);
            }
            Ok(())
        };
        check()?;
        let mut staged = tempfile::NamedTempFile::new_in(".")?;
        staged.write_all(AFTER)?;
        fsetxattr(
            staged.as_file(),
            MARKER,
            operation.as_bytes(),
            XattrFlags::CREATE,
        )
        .map_err(|_| Error::EffectMismatch)?;
        staged.as_file().sync_all()?;
        let staged_version = version(&staged.as_file().metadata()?);
        let tx = db.write_transaction()?;
        if tx.execute(
            "UPDATE team_writes SET staged=?2,attempts=1
                WHERE execution_id=?1 AND attempts=0 AND operation_id=?3",
            params![self.execution_id, staged_version, operation],
        )? != 1
        {
            return Err(Error::RequestConflict);
        }
        tx.commit()?;
        check()?;
        let meta = fs::symlink_metadata(staged.path())?;
        if !meta.is_file() || meta.nlink() != 1 || version(&meta) != staged_version {
            return Err(Error::TargetChanged);
        }
        staged.persist(TARGET).map_err(|e| e.error)?;
        File::open(".")?.sync_all()?;
        Ok(())
    }
}

// Read through a fresh read-only descriptor. Neither the writer's return
// value nor an observer-supplied hash is evidence that *this* write landed.
pub(crate) fn verify(
    tx: &Transaction<'_>,
    stored: &execution::StoredExecution,
) -> Result<(), Error> {
    let intent = &stored.intent;
    let id = &intent.request.id;
    let operation = id.strip_prefix("team:").ok_or(Error::EffectMismatch)?;
    if intent.target.id != TARGET
        || intent.target.digest != sha256(BEFORE)
        || intent.effect_digest != sha256(AFTER)
        || stored.cancelled_at.is_some()
    {
        return Err(Error::EffectMismatch);
    }
    // Unique execution_id and operation_id plus attempts=1 bind exactly
    // one staged replacement to the still outstanding start.
    let (directory, original, staged): (String, String, String) = tx
        .query_row(
            "SELECT w.directory,w.original,w.staged FROM team_writes w
         JOIN claims c ON c.request_id=w.execution_id
         JOIN bridge_operations b ON b.operation_id=w.operation_id
         WHERE w.execution_id=?1 AND w.operation_id=?2 AND w.attempts=1
           AND c.execution_closed=0 AND json_extract(b.state,'$.start.execution_id')=?1
           AND json_extract(b.state,'$.start.started_at')=?3",
            params![id, operation, stored.started_at],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or(Error::EffectMismatch)?;
    Publication {
        directory,
        original,
        staged,
        operation,
    }
    .verify_in(Path::new("."), File::sync_all)
}

struct Publication<'a> {
    directory: String,
    original: String,
    staged: String,
    operation: &'a str,
}

impl Publication<'_> {
    fn verify_in(
        &self,
        root: &Path,
        sync: impl FnOnce(&File) -> std::io::Result<()>,
    ) -> Result<(), Error> {
        let dir = File::open(root)?;
        if identity(&dir.metadata()?) != self.directory {
            return Err(Error::EffectMismatch);
        }
        // A reader can see the rename before the publisher syncs it.
        // Establish which replacement is visible before the barrier and
        // pin that inode while opening the path again after the barrier.
        let _pinned = self.inspect(root)?;
        sync(&dir)?;
        self.inspect(root)?;
        Ok(())
    }

    fn inspect(&self, root: &Path) -> Result<File, Error> {
        let file = exact_file_in(root, AFTER).map_err(|_| Error::EffectMismatch)?;
        let mut marker = [0u8; 128];
        let len = rustix::fs::fgetxattr(&file, MARKER, &mut marker[..])
            .map_err(|_| Error::EffectMismatch)?;
        let meta = file.metadata()?;
        let path = fs::symlink_metadata(root.join(TARGET))?;
        if marker.get(..len) != Some(self.operation.as_bytes())
            || identity(&fs::metadata(root)?) != self.directory
            || identity(&meta) == self.original
            || version(&meta) != self.staged
            || !path.is_file()
            || path.nlink() != 1
            || version(&path) != self.staged
        {
            return Err(Error::EffectMismatch);
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_only_the_registered_replacement_then_reopen_it() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join(TARGET);
        let old = File::create(&path).unwrap();
        let mut staged = tempfile::NamedTempFile::new_in(root.path()).unwrap();
        staged.write_all(AFTER).unwrap();
        fsetxattr(staged.as_file(), MARKER, b"op", XattrFlags::CREATE).unwrap();
        staged.as_file().sync_all().unwrap();
        let publication = Publication {
            directory: identity(&fs::metadata(root.path()).unwrap()),
            original: identity(&old.metadata().unwrap()),
            staged: version(&staged.as_file().metadata().unwrap()),
            operation: "op",
        };
        let premature = |_: &File| panic!("must identify the published replacement before sync");
        assert!(publication.verify_in(root.path(), premature).is_err());
        let published = staged.persist(&path).unwrap();
        assert!(matches!(
            publication.verify_in(root.path(), |dir| {
                assert_eq!(identity(&dir.metadata()?), publication.directory);
                Err(std::io::Error::other("sync failed"))
            }),
            Err(Error::StateFile(_))
        ));
        publication
            .verify_in(root.path(), |dir| dir.sync_all())
            .unwrap();
        assert!(matches!(
            publication.verify_in(root.path(), |dir| {
                fsetxattr(&published, MARKER, b"other", XattrFlags::REPLACE).unwrap();
                dir.sync_all()
            }),
            Err(Error::EffectMismatch)
        ));
        fsetxattr(&published, MARKER, b"op", XattrFlags::REPLACE).unwrap();
        assert!(matches!(
            publication.verify_in(root.path(), |dir| {
                let new = tempfile::NamedTempFile::new_in(root.path())?;
                fs::copy(&path, new.path())?;
                fsetxattr(new.as_file(), MARKER, b"op", XattrFlags::empty()).unwrap();
                new.persist(&path).unwrap();
                dir.sync_all()
            }),
            Err(Error::EffectMismatch)
        ));
    }
}

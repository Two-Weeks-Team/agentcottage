//! Local M2 receipt boundary using separate SQLite authority and receiver files.
//! The Orca transport supplies actor enrollment and authenticated cross-host delivery.

pub mod anchor;
pub mod wire;
pub use anchor::VerifiedAnchor;

use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[cfg(test)]
mod tests;

pub const APPENDIX: &[u8] = b"\n<!-- AgentCottage native validation pilot M2-v1 -->\n";

#[derive(Debug, thiserror::Error)]
pub enum PilotError {
    #[error("start authority unavailable")]
    Offline,
    #[error("signed start request expired")]
    ExpiredStartRequest,
    #[error("request denied: identity, target, grant or precondition mismatch")]
    Denied,
    #[error("invocation outcome is uncertain and requires a separate observation")]
    Uncertain,
    #[error("system clock is before the Unix epoch")]
    InvalidClock,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
    #[error(transparent)]
    Filesystem(#[from] std::io::Error),
}

type Result<T> = std::result::Result<T, PilotError>;

pub fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

#[derive(Clone)]
pub struct Intent {
    pub id: String,
    pub target: PathBuf,
    pub before: [u8; 32],
    pub after: [u8; 32],
    pub executor: String,
    pub observer: String,
    pub epoch: u32,
}

impl Intent {
    fn fingerprint(&self) -> [u8; 32] {
        let mut hash = Sha256::new();
        for field in [
            self.id.as_bytes(),
            self.target.as_os_str().as_encoded_bytes(),
            &self.before,
            &self.after,
            self.executor.as_bytes(),
            self.observer.as_bytes(),
            &self.epoch.to_be_bytes(),
            APPENDIX,
        ] {
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field);
        }
        hash.finalize().into()
    }

    fn valid_roles(&self) -> bool {
        !self.id.is_empty()
            && self.epoch > 0
            && !self.executor.is_empty()
            && !self.observer.is_empty()
            && self.observer != self.executor
    }
}

pub struct Prepared([u8; 32]);
pub struct Start([u8; 32], Option<u64>);

#[derive(Clone, Copy)]
enum Run<'a> {
    Fixture(&'a Intent),
    Anchored(&'a VerifiedAnchor),
    Wired(&'a VerifiedAnchor, &'a [u8; 32]),
}

impl<'a> Run<'a> {
    fn intent(self) -> &'a Intent {
        match self {
            Self::Fixture(intent) => intent,
            Self::Anchored(anchor) | Self::Wired(anchor, _) => anchor.intent(),
        }
    }

    fn anchor(self) -> Option<&'a VerifiedAnchor> {
        match self {
            Self::Fixture(_) => None,
            Self::Anchored(anchor) | Self::Wired(anchor, _) => Some(anchor),
        }
    }

    fn fingerprint(self) -> [u8; 32] {
        let intent = self.intent().fingerprint();
        match self {
            Self::Fixture(_) => intent,
            Self::Anchored(anchor) => {
                let mut sha = Sha256::new();
                sha.update(b"agentcottage-m2-anchored-start-v1\0");
                sha.update(intent);
                sha.update(anchor.manifest_digest);
                sha.update(anchor.signers_digest);
                sha.finalize().into()
            }
            Self::Wired(anchor, nonce) => {
                let mut sha = Sha256::new();
                sha.update(b"agentcottage-m2-wire-start-v1\0");
                sha.update(Self::Anchored(anchor).fingerprint());
                sha.update(nonce);
                sha.finalize().into()
            }
        }
    }

    fn ensure_active(self) -> Result<()> {
        if let Some(anchor) = self.anchor() {
            let now = UNIX_EPOCH
                .elapsed()
                .map_err(|_| PilotError::InvalidClock)?
                .as_secs();
            if !(anchor.valid_from..anchor.expires_at).contains(&now) {
                return Err(PilotError::Denied);
            }
        }
        Ok(())
    }

    fn ensure_start_path(self) -> Result<()> {
        if matches!(self, Self::Anchored(anchor) if anchor.start_request_required) {
            return Err(PilotError::Denied);
        }
        Ok(())
    }
}

pub struct Observation {
    actor: String,
    target: PathBuf,
    observed: [u8; 32],
}

pub fn observe(target: &Path, actor: &str) -> Result<Observation> {
    Ok(Observation {
        actor: actor.into(),
        target: target.canonicalize()?,
        observed: digest(&fs::read(target)?),
    })
}

pub struct Origin(Connection);

#[derive(Debug, PartialEq, Eq)]
pub enum AuthorityState {
    Reserved,
    Held,
    Settled,
}

impl Origin {
    pub fn open_read_only(database: &Path) -> Result<Self> {
        Ok(Self(Connection::open_with_flags(
            database,
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?))
    }

    pub fn open(database: &Path) -> Result<Self> {
        let connection = Connection::open(database)?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS authority (
                id TEXT PRIMARY KEY,
                fingerprint BLOB NOT NULL,
                epoch INTEGER NOT NULL,
                started INTEGER NOT NULL DEFAULT 0,
                settled INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS authority_anchor (
                id TEXT PRIMARY KEY REFERENCES authority(id),
                manifest_digest BLOB NOT NULL,
                signers_digest BLOB NOT NULL,
                valid_from INTEGER NOT NULL,
                expires_at INTEGER NOT NULL
            );
            CREATE TABLE IF NOT EXISTS authority_wire (
                id TEXT PRIMARY KEY REFERENCES authority(id),
                prepared_digest BLOB NOT NULL,
                baseline_digest BLOB NOT NULL,
                start_digest BLOB,
                observed_digest BLOB,
                handoff_digest BLOB,
                accepted_digest BLOB
            );
            CREATE TABLE IF NOT EXISTS authority_wire_start (
                id TEXT PRIMARY KEY REFERENCES authority_wire(id),
                envelope BLOB NOT NULL,
                envelope_digest BLOB NOT NULL
            );
            CREATE TABLE IF NOT EXISTS authority_wire_handoff (
                id TEXT PRIMARY KEY REFERENCES authority_wire(id),
                receipt_pair BLOB NOT NULL,
                pair_digest BLOB NOT NULL
            )",
        )?;
        Ok(Self(connection))
    }

    pub fn reserve(&mut self, intent: &Intent, prepared: &Prepared) -> Result<()> {
        self.reserve_run(Run::Fixture(intent), prepared)
    }

    pub fn reserve_anchored(&mut self, anchor: &VerifiedAnchor, prepared: &Prepared) -> Result<()> {
        self.reserve_run(Run::Anchored(anchor), prepared)
    }

    fn reserve_run(&mut self, run: Run<'_>, prepared: &Prepared) -> Result<()> {
        let reservation = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        Self::reserve_on(&reservation, run, prepared)?;
        reservation.commit()?;
        Ok(())
    }

    fn reserve_on(reservation: &Connection, run: Run<'_>, prepared: &Prepared) -> Result<()> {
        let intent = run.intent();
        let fingerprint = run.fingerprint();
        if !intent.valid_roles() || prepared.0 != fingerprint {
            return Err(PilotError::Denied);
        }
        run.ensure_active()?;
        reservation.execute(
            "INSERT INTO authority (id, fingerprint, epoch) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO NOTHING",
            params![intent.id, &fingerprint[..], intent.epoch],
        )?;
        Self::query_state(reservation, run)?;
        if let Some(anchor) = run.anchor() {
            let (valid_from, expires_at) = lease_for_sql(anchor)?;
            reservation.execute(
                "INSERT INTO authority_anchor (id, manifest_digest, signers_digest, valid_from, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (id) DO NOTHING",
                params![
                    intent.id,
                    &anchor.manifest_digest[..],
                    &anchor.signers_digest[..],
                    valid_from,
                    expires_at
                ],
            )?;
        }
        Ok(())
    }

    pub fn state(&self, intent: &Intent) -> Result<AuthorityState> {
        Self::query_state(&self.0, Run::Fixture(intent))
    }

    pub fn anchored_state(&self, anchor: &VerifiedAnchor) -> Result<AuthorityState> {
        Self::query_state(&self.0, Run::Anchored(anchor))
    }

    fn query_state(connection: &Connection, run: Run<'_>) -> Result<AuthorityState> {
        connection
            .query_row(
                "SELECT started, settled FROM authority WHERE id = ?1 AND fingerprint = ?2",
                params![run.intent().id, &run.fingerprint()[..]],
                |row| match (row.get(0)?, row.get(1)?) {
                    (true, true) => Ok(AuthorityState::Settled),
                    (true, false) => Ok(AuthorityState::Held),
                    _ => Ok(AuthorityState::Reserved),
                },
            )
            .optional()?
            .ok_or(PilotError::Denied)
    }

    pub fn revoke(&mut self, intent: &Intent) -> Result<()> {
        self.revoke_run(Run::Fixture(intent)).map(|_| ())
    }

    pub fn revoke_anchored(&mut self, anchor: &VerifiedAnchor) -> Result<()> {
        self.revoke_run(Run::Anchored(anchor)).map(|_| ())
    }

    fn revoke_run(&mut self, run: Run<'_>) -> Result<i64> {
        let intent = run.intent();
        self.0
            .query_row(
                "UPDATE authority SET epoch = epoch + 1
             WHERE id = ?1 AND fingerprint = ?2 AND epoch = ?3 RETURNING epoch",
                params![intent.id, &run.fingerprint()[..], intent.epoch],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(PilotError::Denied)
    }

    pub fn reconcile(&mut self, intent: &Intent, observation: &Observation) -> Result<()> {
        if observation.actor != intent.observer
            || observation.target != intent.target
            || observation.observed != intent.after
        {
            return Err(PilotError::Denied);
        }
        let changes = self.0.execute(
            "UPDATE authority SET settled = 1
             WHERE id = ?1 AND fingerprint = ?2 AND started = 1",
            params![intent.id, &intent.fingerprint()[..]],
        )?;
        require_change(changes)
    }
}

pub fn request_start(origin: Option<&mut Origin>, intent: &Intent) -> Result<Start> {
    request_run_start(origin, Run::Fixture(intent))
}

pub fn request_anchored_start(
    origin: Option<&mut Origin>,
    anchor: &VerifiedAnchor,
) -> Result<Start> {
    request_run_start(origin, Run::Anchored(anchor))
}

fn request_run_start(origin: Option<&mut Origin>, run: Run<'_>) -> Result<Start> {
    let origin = origin.ok_or(PilotError::Offline)?;
    request_start_on(&origin.0, run)
}

fn request_start_on(connection: &Connection, run: Run<'_>) -> Result<Start> {
    run.ensure_start_path()?;
    let intent = run.intent();
    let fingerprint = run.fingerprint();
    let anchor = run.anchor();
    let anchor_digest = anchor.map(|anchor| &anchor.manifest_digest[..]);
    let signers_digest = anchor.map(|anchor| &anchor.signers_digest[..]);
    let lease = anchor.map(lease_for_sql).transpose()?;
    let changes = connection.execute(
        "UPDATE authority SET started = 1
         WHERE id = ?1 AND fingerprint = ?2 AND epoch = ?3 AND started = 0
           AND (?4 IS NULL OR EXISTS (
               SELECT 1 FROM authority_anchor
               WHERE id = ?1 AND manifest_digest = ?4 AND signers_digest = ?5
                 AND valid_from = ?6 AND expires_at = ?7
                 AND valid_from <= unixepoch() AND expires_at > unixepoch()
           ))",
        params![
            intent.id,
            &fingerprint[..],
            intent.epoch,
            anchor_digest,
            signers_digest,
            lease.map(|(valid_from, _)| valid_from),
            lease.map(|(_, expires_at)| expires_at)
        ],
    )?;
    require_change(changes)?;
    Ok(Start(fingerprint, None))
}

fn lease_for_sql(anchor: &VerifiedAnchor) -> Result<(i64, i64)> {
    Ok((
        i64::try_from(anchor.valid_from).map_err(|_| PilotError::Denied)?,
        i64::try_from(anchor.expires_at).map_err(|_| PilotError::Denied)?,
    ))
}

pub struct Receiver(Connection);

#[derive(Debug, PartialEq, Eq)]
pub enum Application {
    Applied,
    Replay,
}

impl Receiver {
    pub fn open(database: &Path) -> Result<Self> {
        let connection = Connection::open(database)?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS receiver (
                id TEXT PRIMARY KEY,
                fingerprint BLOB NOT NULL,
                target TEXT NOT NULL UNIQUE,
                phase TEXT NOT NULL DEFAULT 'prepared'
            );
            CREATE TABLE IF NOT EXISTS receiver_wire (
                id TEXT PRIMARY KEY,
                anchor_binding BLOB NOT NULL,
                nonce BLOB NOT NULL
            )",
        )?;
        Ok(Self(connection))
    }

    pub fn prepare(&mut self, intent: &Intent) -> Result<Prepared> {
        self.prepare_run(Run::Fixture(intent))
    }

    pub fn prepare_anchored(&mut self, anchor: &VerifiedAnchor) -> Result<Prepared> {
        self.prepare_run(Run::Anchored(anchor))
    }

    fn prepare_run(&mut self, run: Run<'_>) -> Result<Prepared> {
        let intent = run.intent();
        if !intent.valid_roles() {
            return Err(PilotError::Denied);
        }
        run.ensure_active()?;
        checked_payload(intent)?;
        let target = intent.target.to_str().ok_or(PilotError::Denied)?;
        let fingerprint = run.fingerprint();
        self.0.execute(
            "INSERT INTO receiver (id, fingerprint, target) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO NOTHING",
            params![intent.id, &fingerprint[..], target],
        )?;
        if self.phase(run)?.as_deref() != Some("prepared") {
            return Err(PilotError::Denied);
        }
        Ok(Prepared(fingerprint))
    }

    fn phase(&self, run: Run<'_>) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT phase FROM receiver WHERE id = ?1 AND fingerprint = ?2",
                params![run.intent().id, &run.fingerprint()[..]],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn begin(&mut self, run: Run<'_>, start: &Start) -> Result<bool> {
        run.ensure_start_path()?;
        let intent = run.intent();
        if start.0 != run.fingerprint() {
            return Err(PilotError::Denied);
        }
        match self.phase(run)?.as_deref() {
            Some("applied") => return Ok(false),
            Some("prepared") => {}
            Some("invoking") => return Err(PilotError::Uncertain),
            _ => return Err(PilotError::Denied),
        }
        run.ensure_active()?;
        check_start_deadline(start.1)?;
        checked_payload(intent)?;
        let changes = self.0.execute(
            "UPDATE receiver SET phase = 'invoking'
             WHERE id = ?1 AND fingerprint = ?2 AND phase = 'prepared'",
            params![intent.id, &start.0[..]],
        )?;
        if changes != 1 {
            return Err(PilotError::Uncertain);
        }
        Ok(true)
    }

    pub fn apply(&mut self, intent: &Intent, start: &Start) -> Result<Application> {
        self.apply_run(Run::Fixture(intent), start)
    }

    pub fn apply_anchored(
        &mut self,
        anchor: &VerifiedAnchor,
        start: &Start,
    ) -> Result<Application> {
        self.apply_run(Run::Anchored(anchor), start)
    }

    fn apply_run(&mut self, run: Run<'_>, start: &Start) -> Result<Application> {
        if !self.begin(run, start)? {
            return Ok(Application::Replay);
        }
        replace_exact(run, start.1)?;
        let changes = self.0.execute(
            "UPDATE receiver SET phase = 'applied'
             WHERE id = ?1 AND fingerprint = ?2 AND phase = 'invoking'",
            params![run.intent().id, &start.0[..]],
        )?;
        if changes != 1 {
            return Err(PilotError::Uncertain);
        }
        Ok(Application::Applied)
    }
}

fn require_change(changes: usize) -> Result<()> {
    if changes == 1 {
        Ok(())
    } else {
        Err(PilotError::Denied)
    }
}

fn checked_payload(intent: &Intent) -> Result<Vec<u8>> {
    if intent.target.file_name() != Some("README.md".as_ref())
        || intent.target.canonicalize()? != intent.target
        || !fs::symlink_metadata(&intent.target)?.is_file()
    {
        return Err(PilotError::Denied);
    }
    let previous = fs::read(&intent.target)?;
    if digest(&previous) != intent.before {
        return Err(PilotError::Denied);
    }
    let payload = [previous.as_slice(), APPENDIX].concat();
    if digest(&payload) != intent.after {
        return Err(PilotError::Denied);
    }
    Ok(payload)
}

fn check_start_deadline(deadline: Option<u64>) -> Result<()> {
    if let Some(deadline) = deadline {
        let now = UNIX_EPOCH
            .elapsed()
            .map_err(|_| PilotError::InvalidClock)?
            .as_secs();
        if now >= deadline {
            return Err(PilotError::Denied);
        }
    }
    Ok(())
}

fn replace_exact(run: Run<'_>, deadline: Option<u64>) -> Result<()> {
    let intent = run.intent();
    let parent = intent.target.parent().ok_or(PilotError::Denied)?;
    let payload = checked_payload(intent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary
        .as_file()
        .set_permissions(fs::metadata(&intent.target)?.permissions())?;
    temporary.write_all(&payload)?;
    temporary.as_file().sync_all()?;
    checked_payload(intent)?;
    run.ensure_active()?;
    check_start_deadline(deadline)?;
    temporary
        .persist(&intent.target)
        .map_err(|error| error.error)?;
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

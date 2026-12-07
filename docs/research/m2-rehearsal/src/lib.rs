//! Local rehearsal of the M2 receipt boundary using separate SQLite files.
//! Caller identities and online availability are test inputs in this crate.

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[cfg(test)]
mod tests;

pub const APPENDIX: &[u8] = b"\n<!-- AgentCottage native validation pilot M2-v1 -->\n";

#[derive(Debug, thiserror::Error)]
pub enum PilotError {
    #[error("fixture authority unavailable")]
    Offline,
    #[error("request denied: identity, target, grant or precondition mismatch")]
    Denied,
    #[error("invocation outcome is uncertain and requires a separate observation")]
    Uncertain,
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
pub struct Start([u8; 32]);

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
    pub fn open(database: &Path) -> Result<Self> {
        let connection = Connection::open(database)?;
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS authority (
                id TEXT PRIMARY KEY,
                fingerprint BLOB NOT NULL,
                epoch INTEGER NOT NULL,
                started INTEGER NOT NULL DEFAULT 0,
                settled INTEGER NOT NULL DEFAULT 0
            )",
        )?;
        Ok(Self(connection))
    }

    pub fn reserve(&mut self, intent: &Intent, prepared: &Prepared) -> Result<()> {
        let fingerprint = intent.fingerprint();
        if !intent.valid_roles() || prepared.0 != fingerprint {
            return Err(PilotError::Denied);
        }
        self.0.execute(
            "INSERT INTO authority (id, fingerprint, epoch) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO NOTHING",
            params![intent.id, &fingerprint[..], intent.epoch],
        )?;
        self.state(intent)?;
        Ok(())
    }

    pub fn state(&self, intent: &Intent) -> Result<AuthorityState> {
        self.0
            .query_row(
                "SELECT started, settled FROM authority WHERE id = ?1 AND fingerprint = ?2",
                params![intent.id, &intent.fingerprint()[..]],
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
        let changes = self.0.execute(
            "UPDATE authority SET epoch = epoch + 1
             WHERE id = ?1 AND fingerprint = ?2 AND epoch = ?3",
            params![intent.id, &intent.fingerprint()[..], intent.epoch],
        )?;
        require_change(changes)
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
    let origin = origin.ok_or(PilotError::Offline)?;
    let fingerprint = intent.fingerprint();
    let changes = origin.0.execute(
        "UPDATE authority SET started = 1
         WHERE id = ?1 AND fingerprint = ?2 AND epoch = ?3 AND started = 0",
        params![intent.id, &fingerprint[..], intent.epoch],
    )?;
    require_change(changes)?;
    Ok(Start(fingerprint))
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
            )",
        )?;
        Ok(Self(connection))
    }

    pub fn prepare(&mut self, intent: &Intent) -> Result<Prepared> {
        if !intent.valid_roles() {
            return Err(PilotError::Denied);
        }
        checked_payload(intent)?;
        let target = intent.target.to_str().ok_or(PilotError::Denied)?;
        let fingerprint = intent.fingerprint();
        self.0.execute(
            "INSERT INTO receiver (id, fingerprint, target) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO NOTHING",
            params![intent.id, &fingerprint[..], target],
        )?;
        if self.phase(intent)?.as_deref() != Some("prepared") {
            return Err(PilotError::Denied);
        }
        Ok(Prepared(fingerprint))
    }

    fn phase(&self, intent: &Intent) -> Result<Option<String>> {
        Ok(self
            .0
            .query_row(
                "SELECT phase FROM receiver WHERE id = ?1 AND fingerprint = ?2",
                params![intent.id, &intent.fingerprint()[..]],
                |row| row.get(0),
            )
            .optional()?)
    }

    fn begin(&mut self, intent: &Intent, start: &Start) -> Result<bool> {
        if start.0 != intent.fingerprint() {
            return Err(PilotError::Denied);
        }
        match self.phase(intent)?.as_deref() {
            Some("applied") => return Ok(false),
            Some("prepared") => {}
            Some("invoking") => return Err(PilotError::Uncertain),
            _ => return Err(PilotError::Denied),
        }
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
        if !self.begin(intent, start)? {
            return Ok(Application::Replay);
        }
        replace_exact(intent)?;
        let changes = self.0.execute(
            "UPDATE receiver SET phase = 'applied'
             WHERE id = ?1 AND fingerprint = ?2 AND phase = 'invoking'",
            params![intent.id, &start.0[..]],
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

fn replace_exact(intent: &Intent) -> Result<()> {
    let parent = intent.target.parent().ok_or(PilotError::Denied)?;
    let payload = checked_payload(intent)?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary
        .as_file()
        .set_permissions(fs::metadata(&intent.target)?.permissions())?;
    temporary.write_all(&payload)?;
    temporary.as_file().sync_all()?;
    checked_payload(intent)?;
    temporary
        .persist(&intent.target)
        .map_err(|error| error.error)?;
    fs::File::open(parent)?.sync_all()?;
    Ok(())
}

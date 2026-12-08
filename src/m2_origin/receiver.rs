use super::{
    M2Apply, M2Connection, M2Delivery, M2Envelope, M2Preparation, M2ReceiverTerminal,
    M2StartBinding, M2StartReceipt, M2TerminalOutcome, VerifiedM2Anchor, anchor,
    evidence::{
        self, require_connection, require_receiver_fresh, verify_delivery, verify_terminal,
    },
    target::Checkout,
};
use crate::{Error, sha256};
use ed25519_dalek::SigningKey;
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use std::{fs::OpenOptions, os::unix::fs::OpenOptionsExt, path::Path, time::Duration};

pub struct M2Receiver {
    pub(super) database: Connection,
}

struct ReceiverRun {
    state: String,
    start_digest: Option<[u8; 32]>,
    terminal_receipt: Option<Vec<u8>>,
    stage_name: Option<String>,
    stage_identity: Option<[u8; 16]>,
    before_identity: Option<[u8; 16]>,
}

impl M2Receiver {
    /// Creates the enrolled receiver journal exactly once. The parent directory is controlled
    /// by the receiver on the authenticated device. Reopen the original file after restart.
    pub fn register(
        anchor: &VerifiedM2Anchor,
        path: &Path,
        connection: &M2Connection,
        key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<Self, Error> {
        require_journal(anchor, path)?;
        require_connection(anchor, connection)?;
        evidence::require_key(key, anchor.keys.executor)?;
        let checkout = Checkout::open(anchor)?.observe(anchor)?;
        if !super::matches_checkout(anchor, &checkout) {
            return Err(Error::M2TargetMismatch);
        }
        let now = clock()?;
        super::require_lease(anchor, now)?;
        let file = OpenOptions::new()
            .mode(0o600)
            .write(true)
            .create_new(true)
            .open(path)?;
        file.sync_all()?;
        let mut database = connect(path)?;
        let tx = database.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(include_str!("receiver.sql"))?;
        let prepared = M2Preparation {
            anchor_digest: anchor.digest(),
            receiver_nonce: random_bytes()?,
            receiver_journal: path.into(),
            checkout,
            prepared_at: now,
        };
        let signed = evidence::sign(super::M2_PREPARATION_DOMAIN, &prepared, key)?;
        tx.execute(
            "INSERT INTO receiver_run (singleton, anchor_digest, preparation, state)
             VALUES (1, ?1, ?2, 'prepared')",
            params![anchor.digest(), anchor::encode(&signed)?],
        )?;
        tx.commit()?;
        std::fs::File::open(path.parent().ok_or(Error::M2ReceiverJournalMismatch)?)?.sync_all()?;
        Ok(Self { database })
    }

    pub fn open(anchor: &VerifiedM2Anchor, path: &Path) -> Result<Self, Error> {
        require_journal(anchor, path)?;
        let metadata = std::fs::symlink_metadata(path)?;
        if !metadata.is_file() || path.canonicalize()? != path {
            return Err(Error::M2ReceiverJournalMismatch);
        }
        let database = connect(path)?;
        let version: i64 = database.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 1 {
            return Err(Error::M2ReceiverJournalMismatch);
        }
        verify_enrollment(&database, anchor)?;
        Ok(Self { database })
    }

    pub fn preparation(&self) -> Result<M2Envelope, Error> {
        let bytes: Vec<u8> = self.database.query_row(
            "SELECT preparation FROM receiver_run WHERE singleton = 1",
            [],
            |row| row.get(0),
        )?;
        anchor::decode_envelope(&bytes)
    }

    /// Applies one fresh start. Once the rename is authorized in the journal, recovery can
    /// recognize that rename by file identity. A later call never performs it again.
    pub fn apply(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        input: M2Apply<'_>,
        key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<Vec<u8>, Error> {
        require_connection(anchor, connection)?;
        evidence::require_key(key, anchor.keys.executor)?;
        let (start, binding) = verify_delivery(anchor, input.delivery)?;
        let tx = self
            .database
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_receiver(&tx, anchor, &start)?;
        let run = load_run(&tx)?;
        if run.state != "prepared" {
            let bytes = recover_on(&tx, anchor, &start, &binding, &run)?;
            tx.commit()?;
            return Ok(bytes);
        }

        let checkout = Checkout::open(anchor)?;
        let original = checkout.read()?;
        let expected = &anchor.scope.checkout;
        if sha256(&original.bytes) != expected.before_digest
            || sha256(input.append) != expected.append_digest
        {
            return Err(Error::M2TargetMismatch);
        }
        let mut after = original.bytes.clone();
        after.extend_from_slice(input.append);
        if sha256(&after) != expected.after_digest {
            return Err(Error::M2TargetMismatch);
        }
        let now = clock()?;
        require_receiver_fresh(&start, now)?;
        verify_apply_route(anchor, connection, &input, &start, &binding, now)?;
        let name = stage_name()?;
        let staged = checkout.stage(&name, &original, input.append)?;
        let stage_id = staged.identity();
        let ready_at = clock()?;
        if ready_at < now {
            return Err(Error::M2RequestExpired);
        }
        require_receiver_fresh(&start, ready_at)?;
        verify_apply_route(anchor, connection, &input, &start, &binding, ready_at)?;
        let candidate = signed_terminal(
            &binding,
            M2TerminalOutcome::Applied,
            ready_at,
            expected.after_digest,
            Some(input.route_proof.clone()),
            None,
            key,
        )?;
        tx.execute(
            "UPDATE receiver_run SET state = 'armed', start_digest = ?1,
             terminal_receipt = ?2, stage_name = ?3,
             stage_identity = ?4, before_identity = ?5 WHERE singleton = 1",
            params![
                binding.start_digest,
                candidate,
                name,
                stage_id,
                original.identity,
            ],
        )?;
        tx.commit()?;
        staged.retain();

        let tx = self
            .database
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let armed = load_run(&tx)?;
        if armed.state != "armed" || armed.start_digest != Some(binding.start_digest) {
            return Err(Error::M2ReceiverEvidenceMismatch);
        }
        let checkout = Checkout::open(anchor)?;
        let current = checkout.read()?;
        let staged = checkout.read_named(&name)?;
        if current.identity != original.identity
            || current.bytes != original.bytes
            || staged.identity != stage_id
            || sha256(&staged.bytes) != expected.after_digest
        {
            return Err(Error::M2TargetMismatch);
        }
        let apply_at = clock()?;
        if apply_at < ready_at {
            return Err(Error::M2RequestExpired);
        }
        require_receiver_fresh(&start, apply_at)?;
        verify_apply_route(anchor, connection, &input, &start, &binding, apply_at)?;
        checkout.install(&name)?;
        let bytes = recover_on(&tx, anchor, &start, &binding, &armed)?;
        tx.commit()?;
        Ok(bytes)
    }

    /// Reads durable evidence. An armed but unobserved write remains uncertain.
    pub fn recover(
        &mut self,
        anchor: &VerifiedM2Anchor,
        delivery: M2Delivery<'_>,
    ) -> Result<Vec<u8>, Error> {
        let (start, binding) = verify_delivery(anchor, delivery)?;
        let tx = self
            .database
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_enrolled_start(&tx, anchor, &start)?;
        let run = load_run(&tx)?;
        let bytes = recover_on(&tx, anchor, &start, &binding, &run)?;
        tx.commit()?;
        Ok(bytes)
    }

    /// Permanently excludes application of the exact expired start. An armed operation is
    /// sealable only while its preimage and its still-uninstalled staging inode both remain.
    pub fn seal_absence(
        &mut self,
        anchor: &VerifiedM2Anchor,
        connection: &M2Connection,
        delivery: M2Delivery<'_>,
        key: &SigningKey,
        clock: impl Fn() -> Result<i64, Error>,
    ) -> Result<Vec<u8>, Error> {
        require_connection(anchor, connection)?;
        evidence::require_key(key, anchor.keys.executor)?;
        let (start, binding) = verify_delivery(anchor, delivery)?;
        let tx = self
            .database
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        require_enrolled_start(&tx, anchor, &start)?;
        let run = load_run(&tx)?;
        if run.state == "absent" {
            return recover_on(&tx, anchor, &start, &binding, &run);
        }
        let now = clock()?;
        if now < start.expires_at {
            return Err(Error::M2RequestExpired);
        }
        let checkout = Checkout::open(anchor)?;
        let current = checkout.read()?;
        let before = anchor.scope.checkout.before_digest;
        if sha256(&current.bytes) != before {
            return Err(Error::M2EffectUncertain);
        }
        let offline_refusal = tx
            .query_row(
                "SELECT receipt FROM receiver_offline WHERE request_id = ?1",
                [start.request_id],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?
            .map(|bytes| anchor::decode_envelope(&bytes))
            .transpose()?;
        if let Some(offline_refusal) = &offline_refusal {
            super::disposition::verify_offline_for_start(anchor, &start, offline_refusal)?;
            if run.state != "prepared" {
                return Err(Error::M2EffectUncertain);
            }
        }
        let mut stage_to_remove = None;
        match run.state.as_str() {
            "prepared" => {}
            "armed" => {
                let name = stage_from_run(&run)?;
                if run.start_digest != Some(binding.start_digest)
                    || run.before_identity != Some(current.identity)
                    || checkout.staged_identity(name).ok() != run.stage_identity
                    || run.stage_identity.is_none()
                {
                    return Err(Error::M2EffectUncertain);
                }
                stage_to_remove = Some(name);
            }
            _ => return Err(Error::M2EffectUncertain),
        }
        let bytes = signed_terminal(
            &binding,
            M2TerminalOutcome::SealedAbsent,
            now,
            before,
            None,
            offline_refusal,
            key,
        )?;
        tx.execute(
            "UPDATE receiver_run SET state = 'absent', start_digest = ?1, terminal_receipt = ?2
             WHERE singleton = 1",
            params![binding.start_digest, bytes],
        )?;
        tx.commit()?;
        if let Some(name) = stage_to_remove
            && checkout.staged_identity(name).ok() == run.stage_identity
        {
            let _ = checkout.remove_stage(name);
        }
        Ok(bytes)
    }
}

fn recover_on(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
    start: &M2StartReceipt,
    binding: &M2StartBinding,
    run: &ReceiverRun,
) -> Result<Vec<u8>, Error> {
    let bytes = run
        .terminal_receipt
        .as_ref()
        .ok_or(Error::M2EffectUncertain)?;
    if run.start_digest != Some(binding.start_digest) {
        return Err(Error::M2ReceiverEvidenceMismatch);
    }
    let terminal = verify_terminal(anchor, start, binding, bytes)?;
    match (run.state.as_str(), terminal.outcome) {
        ("applied", M2TerminalOutcome::Applied) | ("absent", M2TerminalOutcome::SealedAbsent) => {}
        ("armed", M2TerminalOutcome::Applied) => {
            let checkout = Checkout::open(anchor)?;
            let current = checkout.read()?;
            if Some(current.identity) != run.stage_identity
                || sha256(&current.bytes) != terminal.readme_digest
            {
                return Err(Error::M2EffectUncertain);
            }
            checkout.sync()?;
            connection.execute(
                "UPDATE receiver_run SET state = 'applied' WHERE singleton = 1",
                [],
            )?;
        }
        _ => return Err(Error::M2ReceiverEvidenceMismatch),
    }
    Ok(bytes.clone())
}

fn require_journal(anchor: &VerifiedM2Anchor, path: &Path) -> Result<(), Error> {
    let parent = path.parent().ok_or(Error::M2ReceiverJournalMismatch)?;
    if path != anchor.scope.receiver_journal || parent.canonicalize()?.as_path() != parent {
        return Err(Error::M2ReceiverJournalMismatch);
    }
    Ok(())
}

fn connect(path: &Path) -> Result<Connection, Error> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.execute_batch("PRAGMA synchronous = FULL;")?;
    Ok(connection)
}

pub(super) fn verify_enrollment(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
) -> Result<(M2Envelope, M2Preparation), Error> {
    let (digest, bytes): ([u8; 32], Vec<u8>) = connection.query_row(
        "SELECT anchor_digest, preparation FROM receiver_run WHERE singleton = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let signed = anchor::decode_envelope(&bytes)?;
    let prepared: M2Preparation =
        anchor::open(super::M2_PREPARATION_DOMAIN, &signed, &anchor.keys.executor)?;
    if digest != anchor.digest()
        || prepared.anchor_digest != digest
        || prepared.receiver_journal != anchor.scope.receiver_journal
        || prepared.receiver_nonce == [0; 32]
        || !super::matches_checkout(anchor, &prepared.checkout)
    {
        return Err(Error::M2ReceiverJournalMismatch);
    }
    Ok((signed, prepared))
}

fn require_receiver(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
    start: &M2StartReceipt,
) -> Result<(), Error> {
    require_enrolled_start(connection, anchor, start)?;
    let offline: bool = connection.query_row(
        "SELECT EXISTS (SELECT 1 FROM receiver_offline WHERE request_id = ?1)",
        [start.request_id],
        |row| row.get(0),
    )?;
    if offline {
        return Err(Error::M2OfflineFinal);
    }
    Ok(())
}

fn require_enrolled_start(
    connection: &Connection,
    anchor: &VerifiedM2Anchor,
    start: &M2StartReceipt,
) -> Result<(), Error> {
    let (signed, prepared) = verify_enrollment(connection, anchor)?;
    if start.preparation_digest != signed.digest()
        || start.receiver_nonce != prepared.receiver_nonce
    {
        return Err(Error::M2ReceiverJournalMismatch);
    }
    Ok(())
}

fn load_run(connection: &Connection) -> Result<ReceiverRun, Error> {
    Ok(connection.query_row(
        "SELECT state, start_digest, terminal_receipt, stage_name, stage_identity, before_identity
         FROM receiver_run WHERE singleton = 1",
        [],
        |row| {
            Ok(ReceiverRun {
                state: row.get(0)?,
                start_digest: row.get(1)?,
                terminal_receipt: row.get(2)?,
                stage_name: row.get(3)?,
                stage_identity: row.get(4)?,
                before_identity: row.get(5)?,
            })
        },
    )?)
}

fn verify_apply_route(
    anchor: &VerifiedM2Anchor,
    connection: &M2Connection,
    input: &M2Apply<'_>,
    start: &M2StartReceipt,
    binding: &M2StartBinding,
    now: i64,
) -> Result<(), Error> {
    evidence::verify_route(
        anchor,
        connection,
        input.route_proof,
        binding.start_digest,
        true,
        start.issued_at..start.expires_at,
        now,
    )?;
    Ok(())
}

fn signed_terminal(
    binding: &M2StartBinding,
    outcome: M2TerminalOutcome,
    recorded_at: i64,
    readme_digest: [u8; 32],
    route_evidence: Option<M2Envelope>,
    offline_refusal: Option<M2Envelope>,
    key: &SigningKey,
) -> Result<Vec<u8>, Error> {
    let terminal = M2ReceiverTerminal {
        binding: binding.clone(),
        outcome,
        recorded_at,
        readme_digest,
        route_evidence,
        offline_refusal,
    };
    anchor::encode(&evidence::sign(super::M2_TERMINAL_DOMAIN, &terminal, key)?)
}

fn random_bytes<const N: usize>() -> Result<[u8; N], Error> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::M2RandomUnavailable)?;
    Ok(bytes)
}

fn stage_name() -> Result<String, Error> {
    let suffix = random_bytes::<16>()?;
    Ok(format!(
        ".agentcottage-{:032x}",
        u128::from_be_bytes(suffix)
    ))
}

fn stage_from_run(run: &ReceiverRun) -> Result<&str, Error> {
    let name = run.stage_name.as_deref().ok_or(Error::M2EffectUncertain)?;
    let suffix = name
        .strip_prefix(".agentcottage-")
        .ok_or(Error::M2EffectUncertain)?;
    if suffix.len() != 32 || !suffix.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::M2EffectUncertain);
    }
    Ok(name)
}

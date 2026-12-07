use crate::{Intent, digest};
use serde::Deserialize;
use std::{
    collections::BTreeSet,
    error::Error,
    fs::{self, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

pub const ROLES: [&str; 4] = ["owner", "executor", "observer", "successor"];
pub const BASELINE_HEAD: &str = "1460755873575c1ef73734065f27cad6402078ad";
const NAMESPACE: &str = "agentcottage-m2-anchor-v1";
const MAX_INPUT_BYTES: u64 = 16_384;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// A locally verified signature bundle with the scope derived from the signed bytes.
pub struct VerifiedAnchor {
    pub(crate) intent: Intent,
    pub(crate) manifest_digest: [u8; 32],
    pub(crate) signers_digest: [u8; 32],
    pub(crate) signers: Vec<u8>,
    pub(crate) handoff_digest: [u8; 32],
    pub(crate) valid_from: u64,
    pub(crate) expires_at: u64,
    pub(crate) start_request_required: bool,
    pub(crate) journals: Option<JournalPaths>,
}

#[derive(Clone, Copy)]
pub enum JournalRole {
    Origin,
    Receiver,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct JournalPaths {
    origin: PathBuf,
    receiver: PathBuf,
}

impl VerifiedAnchor {
    pub fn intent(&self) -> &Intent {
        &self.intent
    }

    pub fn manifest_digest(&self) -> [u8; 32] {
        self.manifest_digest
    }

    pub fn signers_digest(&self) -> [u8; 32] {
        self.signers_digest
    }

    pub fn expires_at(&self) -> u64 {
        self.expires_at
    }

    pub fn journal_for(&self, role: JournalRole) -> Option<&Path> {
        self.journals.as_ref().map(|journals| match role {
            JournalRole::Origin => journals.origin.as_path(),
            JournalRole::Receiver => journals.receiver.as_path(),
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    schema: String,
    case_id: String,
    environment: String,
    host_binding: String,
    worktree_id: String,
    canonical_worktree: String,
    baseline_head: String,
    relative_path: String,
    before_sha256: String,
    after_sha256: String,
    operation: String,
    grant_epoch: u32,
    valid_from: u64,
    expires_at: u64,
    #[serde(default)]
    start_request_required: bool,
    origin_conversation: String,
    actors: Actors,
    handoff_excerpt_sha256: String,
    journals: Option<JournalPaths>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Actors {
    owner: String,
    executor: String,
    observer: String,
    successor: String,
}

fn valid_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 256 && value.bytes().all(|byte| byte.is_ascii_graphic())
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn valid_journal_path(path: &Path, checkout: &Path) -> bool {
    path.is_absolute()
        && path.file_name().is_some()
        && path
            .components()
            .all(|part| matches!(part, Component::RootDir | Component::Normal(_)))
        && path.components().collect::<PathBuf>().as_os_str() == path.as_os_str()
        && !path.starts_with(checkout)
        && !path
            .as_os_str()
            .as_encoded_bytes()
            .iter()
            .any(|byte| byte.is_ascii_control())
}

fn validate_anchor(anchor: &Anchor, now: Option<u64>) -> Result<()> {
    if anchor.schema != NAMESPACE
        || anchor.case_id != "agentcottage-native-m2-v1"
        || anchor.environment != "MacMiniHome"
        || anchor.host_binding != "5aa91194-1ef1-484d-9cee-f493ee09cfa3"
        || anchor.worktree_id != "identity:wt2:local:b4adfc4f-bf78-4580-9011-354d55b2b8e0"
        || anchor.canonical_worktree
            != "/Users/centisgood/orca/workspaces/agentcottage-native-pilot/native-validation-pilot"
        || anchor.baseline_head != BASELINE_HEAD
        || anchor.relative_path != "README.md"
        || anchor.before_sha256
            != "5d960fe610b32ecfccd03304b97b6b7c178c3d7abb7db968a1d321d77f82f824"
        || anchor.after_sha256 != "5b3d69a3348ef63a6ca8b8c7a7f2de32a26cfeb7d0a71c9cfb762a2e577f47a3"
        || anchor.operation != "append_m2_v1_comment"
    {
        return Err("anchor differs from the registered M2 route, target or operation".into());
    }
    if anchor.grant_epoch == 0
        || anchor.valid_from >= anchor.expires_at
        || now.is_some_and(|now| !(anchor.valid_from..anchor.expires_at).contains(&now))
        || anchor.expires_at.saturating_sub(anchor.valid_from) > 3_600
    {
        return Err("anchor grant epoch or one-hour lease is invalid".into());
    }
    let actors = [
        anchor.actors.owner.as_str(),
        &anchor.actors.executor,
        &anchor.actors.observer,
        &anchor.actors.successor,
    ];
    if !actors.iter().all(|actor| valid_id(actor))
        || actors.into_iter().collect::<BTreeSet<_>>().len() != ROLES.len()
        || !valid_id(&anchor.origin_conversation)
        || !valid_digest(&anchor.handoff_excerpt_sha256)
    {
        return Err("anchor requires distinct actor IDs, an origin and a handoff digest".into());
    }
    let checkout = Path::new(&anchor.canonical_worktree);
    if let Some(journals) = &anchor.journals
        && (journals.origin == journals.receiver
            || !valid_journal_path(&journals.origin, checkout)
            || !valid_journal_path(&journals.receiver, checkout))
    {
        return Err(
            "anchor requires distinct absolute canonical journal paths outside the target checkout"
                .into(),
        );
    }
    Ok(())
}

pub(crate) fn read_input(path: &Path) -> Result<Vec<u8>> {
    let opened = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|error| format!("cannot open input: {error}"))?;
    if !opened.metadata()?.is_file() {
        return Err("anchor, signer and signature inputs must be regular files".into());
    }
    let mut bytes = Vec::new();
    opened.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err("anchor, signer or signature input exceeds the size limit".into());
    }
    Ok(bytes)
}

fn hash_hex(bytes: &[u8]) -> String {
    digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn validate_signers(bytes: &[u8], pin: &str) -> Result<()> {
    if !valid_digest(pin) || hash_hex(bytes) != pin {
        return Err("trusted signer file differs from its external digest pin".into());
    }
    let mut roles = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for line in std::str::from_utf8(bytes)?.lines() {
        let parts: Vec<_> = line.split_ascii_whitespace().collect();
        let [role, "ssh-ed25519", key] = parts.as_slice() else {
            return Err("expected one bare ED25519 key per role".into());
        };
        if !ROLES.contains(role)
            || !roles.insert(*role)
            || !keys.insert(*key)
            || key.len() != 68
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/'))
        {
            return Err("expected four distinct pinned role keys".into());
        }
    }
    if roles.len() != ROLES.len() {
        return Err("expected a pinned key for every role".into());
    }
    Ok(())
}

pub fn verify(
    anchor_path: &Path,
    signers_path: &Path,
    pin: &str,
    signatures: &Path,
) -> Result<VerifiedAnchor> {
    verify_bundle(anchor_path, signers_path, pin, signatures, true)
}

/// Verify past approval for replay and reconciliation. Fresh effects still
/// require the active lease at the authority and receiver.
pub fn verify_historical(
    anchor_path: &Path,
    signers_path: &Path,
    pin: &str,
    signatures: &Path,
) -> Result<VerifiedAnchor> {
    verify_bundle(anchor_path, signers_path, pin, signatures, false)
}

fn verify_bundle(
    anchor_path: &Path,
    signers_path: &Path,
    pin: &str,
    signatures: &Path,
    require_current: bool,
) -> Result<VerifiedAnchor> {
    let bytes = read_input(anchor_path)?;
    let anchor = serde_json::from_slice::<Anchor>(&bytes)?;
    let current_time = || -> Result<Option<u64>> {
        if require_current {
            Ok(Some(
                SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
            ))
        } else {
            Ok(None)
        }
    };
    validate_anchor(&anchor, current_time()?)?;
    let signers = read_input(signers_path)?;
    validate_signers(&signers, pin)?;
    let snapshot = tempfile::tempdir()?;
    let pinned_signers = snapshot.path().join("allowed_signers");
    fs::write(&pinned_signers, &signers)?;
    for role in ROLES {
        let filename = format!("{role}.sig");
        let signature = snapshot.path().join(&filename);
        fs::write(&signature, read_input(&signatures.join(filename))?)?;
        if !signature_valid(NAMESPACE, role, &pinned_signers, &signature, &bytes)? {
            return Err(format!("anchor signature verification failed for {role}").into());
        }
    }
    validate_anchor(&anchor, current_time()?)?;
    Ok(VerifiedAnchor {
        intent: Intent {
            id: anchor.case_id,
            target: Path::new(&anchor.canonical_worktree).join(anchor.relative_path),
            before: parse_digest(&anchor.before_sha256)?,
            after: parse_digest(&anchor.after_sha256)?,
            executor: anchor.actors.executor,
            observer: anchor.actors.observer,
            epoch: anchor.grant_epoch,
        },
        manifest_digest: digest(&bytes),
        signers_digest: digest(&signers),
        signers,
        handoff_digest: parse_digest(&anchor.handoff_excerpt_sha256)?,
        valid_from: anchor.valid_from,
        expires_at: anchor.expires_at,
        start_request_required: anchor.start_request_required,
        journals: anchor.journals,
    })
}

pub(crate) fn signature_valid(
    namespace: &str,
    role: &str,
    signers: &Path,
    signature: &Path,
    bytes: &[u8],
) -> Result<bool> {
    let mut child = Command::new("/usr/bin/ssh-keygen")
        .args(["-Y", "verify", "-n", namespace, "-I", role, "-f"])
        .arg(signers)
        .arg("-s")
        .arg(signature)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let write = child
        .stdin
        .take()
        .expect("ssh-keygen stdin is piped")
        .write_all(bytes);
    let status = child.wait()?;
    Ok(write.is_ok() && status.success())
}

fn parse_digest(value: &str) -> Result<[u8; 32]> {
    if !valid_digest(value) {
        return Err("invalid SHA-256 string".into());
    }
    let mut decoded = [0_u8; 32];
    for (byte, pair) in decoded.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair)?, 16)?;
    }
    Ok(decoded)
}

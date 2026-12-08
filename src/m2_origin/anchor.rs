use crate::{AppointmentAuthority, Error, ExecutionRequest, Window, sha256};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::BTreeSet,
    path::{Component, Path, PathBuf},
};

pub const M2_ANCHOR_DOMAIN: &str = "agentcottage/m2/anchor/v1";
pub const M2_PREPARATION_DOMAIN: &str = "agentcottage/m2/preparation/v1";
pub const M2_BASELINE_DOMAIN: &str = "agentcottage/m2/baseline/v1";
pub const M2_REQUEST_DOMAIN: &str = "agentcottage/m2/start-request/v1";
pub const M2_RECEIPT_DOMAIN: &str = "agentcottage/m2/start-receipt/v1";
pub(super) const MAX_PAYLOAD_BYTES: usize = 16_384;
// SQLite stores an envelope as JSON arrays of decimal bytes.
const MAX_ENVELOPE_BYTES: usize = 4 * (MAX_PAYLOAD_BYTES + 64) + 64;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Connection {
    pub origin_device: String,
    pub receiver_device: String,
    pub pairing: String,
    pub route_id: String,
    pub origin_conversation: String,
}

impl M2Connection {
    /// Checks the form of operator-supplied route observations.
    /// The observations are collected through the approved transport.
    pub fn validate(&self) -> Result<(), Error> {
        let fields = [
            &self.origin_device,
            &self.receiver_device,
            &self.pairing,
            &self.route_id,
            &self.origin_conversation,
        ];
        if fields.into_iter().any(|id| !valid_id(id)) || self.origin_device == self.receiver_device
        {
            return Err(Error::M2InvalidAnchor);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Actors {
    pub owner: String,
    pub executor: String,
    pub observer: String,
    pub successor: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2RoleKeys {
    pub owner: [u8; 32],
    pub executor: [u8; 32],
    pub observer: [u8; 32],
    pub successor: [u8; 32],
}

impl M2RoleKeys {
    fn ordered(&self) -> [[u8; 32]; 4] {
        [self.owner, self.executor, self.observer, self.successor]
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum M2Operation {
    AppendReadme,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Checkout {
    pub canonical_worktree: PathBuf,
    pub baseline_head: String,
    pub relative_file: String,
    pub operation: M2Operation,
    pub target_id: String,
    pub before_digest: [u8; 32],
    pub after_digest: [u8; 32],
    pub append_digest: [u8; 32],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Anchor {
    pub connection: M2Connection,
    pub actors: M2Actors,
    pub execution: ExecutionRequest,
    pub checkout: M2Checkout,
    pub origin_journal: PathBuf,
    pub receiver_journal: PathBuf,
    pub authority: AppointmentAuthority,
    pub lease: Window,
    pub handoff_digest: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct M2Envelope {
    pub payload: Vec<u8>,
    pub signature: Vec<u8>,
}

impl M2Envelope {
    pub fn digest(&self) -> [u8; 32] {
        // A validated envelope always has a fixed-length Ed25519 signature.
        let mut bytes = m2_signature_message("agentcottage/m2/envelope/v1", &self.payload);
        bytes.extend_from_slice(&self.signature);
        sha256(&bytes)
    }
}

pub struct VerifiedM2Anchor {
    pub(super) scope: M2Anchor,
    pub(super) keys: M2RoleKeys,
    pub(super) pin: [u8; 32],
    digest: [u8; 32],
}

impl VerifiedM2Anchor {
    /// Verifies the four signatures in owner, executor, observer, successor order.
    /// The trusted origin configuration supplies the expected pin independently of the bundle.
    pub fn verify(
        payload: &[u8],
        keys: &M2RoleKeys,
        expected_pin: [u8; 32],
        signatures: &[Vec<u8>; 4],
    ) -> Result<Self, Error> {
        let ordered = keys.ordered();
        if expected_pin != m2_role_keys_pin(keys)
            || ordered.into_iter().collect::<BTreeSet<_>>().len() != 4
        {
            return Err(Error::M2SignatureDenied);
        }
        for (key, signature) in ordered.iter().zip(signatures) {
            verify_signature(M2_ANCHOR_DOMAIN, payload, signature, key)?;
        }
        let scope: M2Anchor = decode(payload)?;
        validate_anchor(&scope)?;
        Ok(Self {
            scope,
            keys: keys.clone(),
            pin: expected_pin,
            digest: sha256(payload),
        })
    }

    pub fn digest(&self) -> [u8; 32] {
        self.digest
    }

    pub fn scope(&self) -> &M2Anchor {
        &self.scope
    }
}

/// Raw Ed25519 signs these domain-separated bytes; payload bytes are preserved exactly.
pub fn m2_signature_message(domain: &str, payload: &[u8]) -> Vec<u8> {
    let mut message = Vec::with_capacity(domain.len() + 1 + payload.len());
    message.extend_from_slice(domain.as_bytes());
    message.push(0);
    message.extend_from_slice(payload);
    message
}

pub fn m2_role_keys_pin(keys: &M2RoleKeys) -> [u8; 32] {
    let bytes = keys.ordered().concat();
    sha256(&m2_signature_message(
        "agentcottage/m2/role-keys/v1",
        &bytes,
    ))
}

pub(super) fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
    if bytes.is_empty() || bytes.len() > MAX_PAYLOAD_BYTES {
        return Err(Error::M2InvalidPayload);
    }
    serde_json::from_slice(bytes).map_err(|_| Error::M2InvalidPayload)
}

pub(super) fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, Error> {
    serde_json::to_vec(value).map_err(|_| Error::M2InvalidPayload)
}

pub(super) fn decode_envelope(bytes: &[u8]) -> Result<M2Envelope, Error> {
    if bytes.len() > MAX_ENVELOPE_BYTES {
        return Err(Error::M2InvalidPayload);
    }
    serde_json::from_slice(bytes).map_err(|_| Error::M2InvalidPayload)
}

pub(super) fn open<T: DeserializeOwned>(
    domain: &str,
    envelope: &M2Envelope,
    key: &[u8; 32],
) -> Result<T, Error> {
    verify_signature(domain, &envelope.payload, &envelope.signature, key)?;
    decode(&envelope.payload)
}

fn verify_signature(
    domain: &str,
    payload: &[u8],
    signature: &[u8],
    key: &[u8; 32],
) -> Result<(), Error> {
    if payload.is_empty() || payload.len() > MAX_PAYLOAD_BYTES {
        return Err(Error::M2InvalidPayload);
    }
    let key = VerifyingKey::from_bytes(key).map_err(|_| Error::M2SignatureDenied)?;
    let signature = Signature::from_slice(signature).map_err(|_| Error::M2SignatureDenied)?;
    key.verify_strict(&m2_signature_message(domain, payload), &signature)
        .map_err(|_| Error::M2SignatureDenied)
}

fn validate_anchor(anchor: &M2Anchor) -> Result<(), Error> {
    let actors = [
        &anchor.actors.owner,
        &anchor.actors.executor,
        &anchor.actors.observer,
        &anchor.actors.successor,
    ];
    let route = &anchor.connection;
    route.validate()?;
    let native = &anchor.execution.native_target;
    let checkout = &anchor.checkout;
    let ids = [
        &native.provider,
        &native.session,
        &native.physical_id,
        &anchor.execution.id,
        &anchor.execution.case_id,
        &anchor.execution.approval_id,
        &anchor.authority.appointment_id,
        &checkout.target_id,
    ];
    if actors.into_iter().any(|actor| !valid_id(actor))
        || actors.into_iter().collect::<BTreeSet<_>>().len() != 4
        || ids.into_iter().any(|id| !valid_id(id))
        || route.receiver_device != native.device
        || anchor.authority.epoch < 0
        || anchor.lease.from < 0
        || anchor.lease.until <= anchor.lease.from
        || anchor.lease.until.saturating_sub(anchor.lease.from) > 3600
    {
        return Err(Error::M2InvalidAnchor);
    }
    let paths = [
        &checkout.canonical_worktree,
        &anchor.origin_journal,
        &anchor.receiver_journal,
    ];
    if paths.into_iter().any(|path| !canonical_spelling(path))
        || anchor.origin_journal == anchor.receiver_journal
        || anchor
            .origin_journal
            .starts_with(&checkout.canonical_worktree)
        || anchor
            .receiver_journal
            .starts_with(&checkout.canonical_worktree)
        || checkout.relative_file != "README.md"
        || !valid_git_id(&checkout.baseline_head)
        || checkout.append_digest == [0; 32]
        || checkout.before_digest == checkout.after_digest
    {
        return Err(Error::M2InvalidAnchor);
    }
    Ok(())
}

pub(super) fn valid_id(value: &str) -> bool {
    !value.is_empty() && value.len() <= 256 && value.bytes().all(|byte| byte.is_ascii_graphic())
}

fn valid_git_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        && value.bytes().any(|byte| byte != b'0')
}

fn canonical_spelling(path: &Path) -> bool {
    path.is_absolute()
        && path.file_name().is_some()
        && path
            .components()
            .all(|component| matches!(component, Component::RootDir | Component::Normal(_)))
        && path.components().collect::<PathBuf>().as_os_str() == path.as_os_str()
        && !path
            .as_os_str()
            .as_encoded_bytes()
            .iter()
            .any(|byte| byte.is_ascii_control())
}

use crate::{AppointmentAuthority, AppointmentSpec, Error, FixtureCaller, RoleSpec};

/// Fixed team responsibilities. A role describes work, never human consent.
#[derive(Debug)]
pub struct RolePolicy {
    spec: RoleSpec,
    allow: &'static [&'static str],
    deny: &'static [&'static str],
}

impl RolePolicy {
    pub fn new(spec: RoleSpec) -> Option<Self> {
        let allow = Self::actions(&spec.id)?;
        Some(Self {
            spec,
            allow,
            deny: &["approve"],
        })
    }

    pub(crate) fn actions(id: &str) -> Option<&'static [&'static str]> {
        match id {
            "researcher" | "reviewer" => Some(&["read", "propose"]),
            "executor" => Some(&["save"]),
            "observer" => Some(&["readback"]),
            _ => None,
        }
    }

    pub fn spec(&self) -> &RoleSpec {
        &self.spec
    }

    pub fn permits(&self, action: &str) -> bool {
        !self.deny.contains(&action) && self.allow.contains(&action)
    }
}

#[test]
fn explicit_denial_overrides_an_accidental_allow() {
    let mut policy = RolePolicy::new(RoleSpec {
        id: "executor".into(),
        purpose: "deadline".into(),
        target_id: "schedule.md".into(),
        device: "mac-a".into(),
        physical_id: "workspace".into(),
        budget_id: "period".into(),
    })
    .unwrap();
    policy.allow = &["save", "approve"];
    assert!(!policy.permits("approve"));
}

/// Facts supplied by the authenticated connector adapter. Model descriptions
/// and self-reported tools are not accepted as evidence.
pub struct VerifiedConnection {
    principal: FixtureCaller,
    connector: FixtureCaller,
    device: String,
    expires_at: i64,
    capabilities: Vec<String>,
}

impl VerifiedConnection {
    pub fn from_trusted_adapter(
        principal: FixtureCaller,
        connector: FixtureCaller,
        device: &str,
        expires_at: i64,
        capabilities: &[&str],
    ) -> Self {
        Self {
            principal,
            connector,
            device: device.into(),
            expires_at,
            capabilities: capabilities.iter().map(|s| (*s).to_owned()).collect(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AssignmentError {
    #[error("connection does not cover the requested term")]
    ConnectionExpired,
    #[error("connection is for a different device")]
    WrongDevice,
    #[error("principal or connector does not match the verified connection")]
    IdentityMismatch,
    #[error("required capability has not been verified")]
    MissingCapability,
    #[error("requested cost cannot be negative")]
    InvalidCost,
    #[error(transparent)]
    Ledger(#[from] Error),
}

impl RolePolicy {
    pub(crate) fn eligible(
        &self,
        spec: &AppointmentSpec,
        connection: &VerifiedConnection,
        units: i64,
        now: i64,
    ) -> Result<(), AssignmentError> {
        if connection.principal.0 != spec.principal || connection.connector.0 != spec.connector {
            return Err(AssignmentError::IdentityMismatch);
        }
        if now >= connection.expires_at || spec.window.until > connection.expires_at {
            return Err(AssignmentError::ConnectionExpired);
        }
        if connection.device != self.spec.device {
            return Err(AssignmentError::WrongDevice);
        }
        if self.allow.iter().any(|&action| {
            self.permits(action) && !connection.capabilities.iter().any(|cap| cap == action)
        }) {
            return Err(AssignmentError::MissingCapability);
        }
        if units < 0 {
            return Err(AssignmentError::InvalidCost);
        }
        Ok(())
    }
}

impl AppointmentAuthority {
    /// The team wire format starts at one. Keep existing zero-based ledger
    /// epochs intact, including historical receipts.
    pub fn assignment_epoch(&self) -> Result<i64, Error> {
        self.epoch
            .checked_add(1)
            .filter(|epoch| *epoch > 0)
            .ok_or(Error::AuthorityEpochExhausted)
    }
}

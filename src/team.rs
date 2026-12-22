use crate::RoleSpec;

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

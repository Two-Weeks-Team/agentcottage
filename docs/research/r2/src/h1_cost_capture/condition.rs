use super::{Capture, Roster, source};
use crate::{
    broker_reply::reference,
    crossed::{Key, Plan, Registry, Runs},
    linked_capture::attestation::Binding,
    signed::decode_hex,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignedInventory {
    inventory: Inventory,
    signature: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    schema: String,
    oracle_sha256: String,
    endpoint: String,
    roots: Vec<Root>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Root {
    root: String,
    directory_sha256: String,
    available_claim_sha256: String,
    unavailable: Unavailable,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Unavailable {
    Empty,
    Timeout,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum IssueKind {
    UnresolvedDelivery,
    RegistryEndpointMismatch,
    RegistryReplyMismatch,
    RegistryClaimNotCurrent,
    RegistryFreshnessUnverified,
}

#[derive(Serialize)]
struct Issue {
    run: String,
    request_sha256: String,
    kind: IssueKind,
}

#[derive(Serialize)]
struct Profile {
    key: Key,
    planned_roots: Vec<String>,
    observed_registry_attempts: usize,
    nonclosure_registry_attempts: usize,
    uncontacted_roots: BTreeSet<String>,
    issues: Vec<Issue>,
}

#[derive(Serialize)]
pub(crate) struct Report {
    profiles: Vec<Profile>,
}

impl Report {
    pub(crate) fn withheld_profiles(&self) -> BTreeMap<Key, &'static str> {
        self.profiles
            .iter()
            .filter(|profile| !profile.issues.is_empty())
            .map(|profile| {
                (
                    profile.key,
                    "registry receipt disagrees with the frozen condition",
                )
            })
            .collect()
    }
}

pub(crate) struct CaptureScope<'a> {
    pub(crate) plan: &'a Plan,
    pub(crate) oracle_pin: &'a str,
    pub(crate) runs: &'a Runs,
    pub(crate) roster: &'a Roster,
    pub(crate) capture: &'a Capture,
    pub(crate) evidence: &'a source::Evidence<'a>,
}

pub(crate) fn reconcile(
    signed: &SignedInventory,
    scope: CaptureScope<'_>,
    source_audit: &source::Audit<'_>,
) -> Result<Report, String> {
    let inventory = &signed.inventory;
    let evidence = scope.evidence;
    let binding = Binding {
        domain: "agentcottage.h1.registry-inventory-signature.v1",
        plan_sha256: evidence.cost_binding.plan_sha256,
        roster_sha256: evidence.cost_binding.roster_sha256,
        broker_cell_sha256: evidence.broker_pin,
    };
    let (_, key) = scope.roster.custodian.identity_key()?;
    if inventory.schema != "agentcottage.h1.registry-inventory-development.v1"
        || inventory.oracle_sha256 != scope.oracle_pin
        || !reference(&inventory.endpoint)
        || !evidence.broker.has_registry_endpoint(&inventory.endpoint)
        || !binding.verify("custodian", &key, inventory, &signed.signature)?
    {
        return Err("invalid registry inventory scope or custody signature".into());
    }
    let planned: BTreeSet<_> = scope
        .plan
        .closure
        .iter()
        .map(|row| row.id.as_str())
        .collect();
    let roots: BTreeMap<_, _> = inventory
        .roots
        .iter()
        .map(|row| (row.root.as_str(), row))
        .collect();
    if planned.len() != 4
        || inventory.roots.len() != planned.len()
        || !roots.keys().copied().eq(planned.iter().copied())
        || roots.values().any(|root| {
            decode_hex::<32>(&root.directory_sha256).is_none()
                || decode_hex::<32>(&root.available_claim_sha256).is_none()
        })
        || scope.capture.assignments.iter().any(|assignment| {
            roots
                .get(assignment.root.as_str())
                .is_some_and(|root| root.directory_sha256 != assignment.directory_sha256)
        })
    {
        return Err(
            "registry inventory requires the four frozen closure directories and claim pins".into(),
        );
    }

    let mut profiles: BTreeMap<_, _> = scope
        .runs
        .cells
        .iter()
        .map(|cell| {
            (
                cell.key,
                Profile {
                    key: cell.key,
                    planned_roots: planned
                        .iter()
                        .filter(|root| {
                            offered(cell.key.registry, root, &scope.plan.intermittent_roots)
                        })
                        .map(|root| (*root).to_owned())
                        .collect(),
                    observed_registry_attempts: 0,
                    nonclosure_registry_attempts: 0,
                    uncontacted_roots: planned.iter().map(|root| (*root).to_owned()).collect(),
                    issues: Vec::new(),
                },
            )
        })
        .collect();
    for observation in &source_audit.registry_observations {
        let assignment = observation.assignment;
        let profile = profiles
            .get_mut(&assignment.key)
            .ok_or("registry receipt belongs to an unassigned profile")?;
        let Some(root) = roots.get(assignment.root.as_str()) else {
            profile.nonclosure_registry_attempts += 1;
            continue;
        };
        profile.observed_registry_attempts += 1;
        profile.uncontacted_roots.remove(&assignment.root);
        let proof_offered = offered(
            assignment.key.registry,
            &assignment.root,
            &scope.plan.intermittent_roots,
        );
        if let Some(kind) = issue(observation, &inventory.endpoint, root, proof_offered) {
            profile.issues.push(Issue {
                run: assignment.run.clone(),
                request_sha256: observation.request_sha256.clone(),
                kind,
            });
        }
    }
    Ok(Report {
        profiles: profiles.into_values().collect(),
    })
}

fn offered(registry: Registry, root: &str, intermittent: &[String; 2]) -> bool {
    match registry {
        Registry::Complete => true,
        Registry::Intermittent => intermittent.iter().any(|value| value == root),
        Registry::Unavailable => false,
    }
}

fn issue(
    observed: &source::RegistryObservation<'_>,
    expected_endpoint: &str,
    root: &Root,
    proof_offered: bool,
) -> Option<IssueKind> {
    if observed.endpoint != expected_endpoint {
        return Some(IssueKind::RegistryEndpointMismatch);
    }
    if observed.outcome == "unrecorded" {
        return Some(IssueKind::UnresolvedDelivery);
    }
    let expected = if proof_offered {
        ("delivered", Some(root.available_claim_sha256.as_str()))
    } else {
        let outcome = match root.unavailable {
            Unavailable::Empty => "empty",
            Unavailable::Timeout => "timeout",
        };
        (outcome, None)
    };
    if (observed.outcome, observed.claim_sha256.as_deref()) != expected {
        return Some(IssueKind::RegistryReplyMismatch);
    }
    if !proof_offered {
        return None;
    }
    match observed.current_claim {
        Some(true) => None,
        Some(false) => Some(IssueKind::RegistryClaimNotCurrent),
        None => Some(IssueKind::RegistryFreshnessUnverified),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::Arm;

    #[test]
    fn the_balanced_pair_does_not_depend_on_attachment_loss() {
        let intermittent = ["r0".into(), "r2".into()];
        for root in ["r0", "r1", "r2", "r3"] {
            assert!(offered(Registry::Complete, root, &intermittent));
            assert!(!offered(Registry::Unavailable, root, &intermittent));
            assert_eq!(
                offered(Registry::Intermittent, root, &intermittent),
                matches!(root, "r0" | "r2")
            );
        }
    }

    #[test]
    fn literal_claim_and_unavailable_modes_stay_distinct() {
        let mut root = Root {
            root: "r0".into(),
            directory_sha256: "aa".repeat(32),
            available_claim_sha256: "bb".repeat(32),
            unavailable: Unavailable::Timeout,
        };
        let assignment = super::super::Assignment {
            key: Key {
                mask: 0,
                erased_witness: 1,
                registry: Registry::Intermittent,
            },
            arm: Arm::FrozenR21,
            root: "r0".into(),
            run: "unit-run".into(),
            directory_sha256: root.directory_sha256.clone(),
        };
        let mut observed = source::RegistryObservation {
            assignment: &assignment,
            endpoint: "registry".into(),
            request_sha256: "cc".repeat(32),
            outcome: "delivered",
            claim_sha256: Some(root.available_claim_sha256.clone()),
            current_claim: Some(true),
        };
        assert_eq!(issue(&observed, "registry", &root, true), None);
        observed.current_claim = Some(false);
        assert_eq!(
            issue(&observed, "registry", &root, true),
            Some(IssueKind::RegistryClaimNotCurrent)
        );
        observed.current_claim = None;
        assert_eq!(
            issue(&observed, "registry", &root, true),
            Some(IssueKind::RegistryFreshnessUnverified)
        );
        assert_eq!(
            issue(&observed, "foreign", &root, true),
            Some(IssueKind::RegistryEndpointMismatch)
        );
        assert_eq!(
            issue(&observed, "registry", &root, false),
            Some(IssueKind::RegistryReplyMismatch)
        );
        observed.claim_sha256 = None;
        for (outcome, expected) in [
            ("timeout", None),
            ("empty", Some(IssueKind::RegistryReplyMismatch)),
            ("origin_rejected", Some(IssueKind::RegistryReplyMismatch)),
            ("unrecorded", Some(IssueKind::UnresolvedDelivery)),
        ] {
            observed.outcome = outcome;
            assert_eq!(issue(&observed, "registry", &root, false), expected);
        }
        root.unavailable = Unavailable::Empty;
        observed.outcome = "empty";
        assert_eq!(issue(&observed, "registry", &root, false), None);
    }
}

use crate::{
    model::{self, Arm, Case, Manifest, Receipt, Trace},
    resilient, run,
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const TRUST_SCHEMA: &str = "agentcottage.h1.snapshot-trust.v1";
pub(crate) const FIXTURE_SCHEMA: &str = "agentcottage.h1.signed-development.v1";

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TrustEvidence {
    DevelopmentFixture,
    DeclaredStudyTrust,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Witness {
    pub role: u8,
    pub actor_ref: String,
    pub public_key_hex: String,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub case_id: String,
    pub snapshot_sha256: String,
    pub authority_ref: String,
    pub grant_epoch: u32,
    pub valid_from_tick: u32,
    pub expires_at_tick: u32,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TrustManifest {
    pub schema: String,
    pub profile: String,
    pub evidence: TrustEvidence,
    pub witnesses: Vec<Witness>,
    pub snapshots: Vec<Snapshot>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Attachment {
    pub witness: u8,
    pub signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignedFixture {
    pub case: Case,
    pub relays: BTreeMap<String, Vec<Attachment>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Check {
    pub route: String,
    pub witness: u8,
    pub verified: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct SignedResult {
    pub id: String,
    pub candidate: Trace,
    pub schedule_broadcast: Trace,
    pub relied_on_proof: bool,
    pub checks: Vec<Check>,
}

#[derive(Serialize)]
pub(crate) struct SignedRun {
    schema: &'static str,
    scope: &'static str,
    trust_sha256: String,
    fixtures_sha256: String,
    profile: String,
    evidence: TrustEvidence,
    rows: Vec<SignedResult>,
}

pub(crate) struct Trust {
    profile: String,
    pin: String,
    evidence: TrustEvidence,
    witnesses: BTreeMap<u8, VerifyingKey>,
    snapshots: BTreeMap<String, Snapshot>,
}

// The order of these fields is part of the signed wire statement. No
// user-supplied serialization is parsed as the expected statement.
#[derive(Serialize)]
struct CoverageStatement<'a> {
    domain: &'static str,
    profile: &'a str,
    trust_sha256: &'a str,
    case_id: &'a str,
    root: &'a str,
    target: &'a str,
    snapshot_sha256: &'a str,
    tick: u32,
    valid_from_tick: u32,
    expires_at_tick: u32,
    grant_epoch: u32,
    revision: u32,
    day: u16,
    schedule_routes: &'a [&'a str],
}

pub(crate) fn digest_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

impl Trust {
    pub(crate) fn from_pinned_bytes(bytes: &[u8], pin: &str) -> Result<Self, String> {
        if digest_hex(bytes) != pin {
            return Err("coverage trust manifest does not match its pinned SHA-256".into());
        }
        let input: TrustManifest = serde_json::from_slice(bytes)
            .map_err(|error| crate::private_json_error("coverage trust manifest", &error))?;
        if input.schema != TRUST_SCHEMA || !reference(&input.profile) || input.witnesses.len() != 3
        {
            return Err(
                "expected a named coverage profile with exactly three witness roles".into(),
            );
        }
        let mut witnesses = BTreeMap::new();
        let mut identities = BTreeSet::new();
        let mut keys = BTreeSet::new();
        for witness in input.witnesses {
            let key = verifying_key(&witness.public_key_hex)
                .ok_or("expected a canonical, nonweak prime-order Ed25519 witness key")?;
            if !reference(&witness.actor_ref)
                || !(1..=3).contains(&witness.role)
                || !identities.insert(witness.actor_ref)
                || !keys.insert(key.to_bytes())
                || witnesses.insert(witness.role, key).is_some()
            {
                return Err("expected distinct pinned witness roles, actors and keys".into());
            }
        }

        let mut snapshots = BTreeMap::new();
        for snapshot in input.snapshots {
            if !reference(&snapshot.case_id)
                || !reference(&snapshot.authority_ref)
                || decode_hex::<32>(&snapshot.snapshot_sha256).is_none()
                || snapshot.grant_epoch == 0
                || snapshot.valid_from_tick >= snapshot.expires_at_tick
                || snapshots
                    .insert(snapshot.case_id.clone(), snapshot)
                    .is_some()
            {
                return Err("invalid or duplicate coverage snapshot commitment".into());
            }
        }
        Ok(Self {
            profile: input.profile,
            pin: pin.into(),
            evidence: input.evidence,
            witnesses,
            snapshots,
        })
    }

    pub(crate) fn run(
        &self,
        fixtures: Manifest<SignedFixture>,
        verified_fixture_pin: &str,
    ) -> Result<SignedRun, String> {
        if fixtures.schema != FIXTURE_SCHEMA {
            return Err(format!(
                "expected signed development schema {FIXTURE_SCHEMA}"
            ));
        }
        let cases: Vec<_> = fixtures.rows.iter().map(|fixture| &fixture.case).collect();
        model::validate_cases(&cases)?;
        let rows = fixtures
            .rows
            .iter()
            .map(|fixture| self.evaluate(fixture))
            .collect::<Result<_, _>>()?;
        Ok(SignedRun {
            schema: "agentcottage.h1.signed-coverage-traces.v1",
            scope: "signed_snapshot_development_inquiry",
            trust_sha256: self.pin.clone(),
            fixtures_sha256: verified_fixture_pin.into(),
            profile: self.profile.clone(),
            evidence: self.evidence,
            rows,
        })
    }

    pub(crate) fn evaluate(&self, input: &SignedFixture) -> Result<SignedResult, String> {
        let case = &input.case;
        let snapshot = self.current_snapshot(case);
        let mut checks = Vec::new();
        let mut statement = None;
        let candidate = resilient::evaluate_with(case, |route, local, eligible, witnesses| {
            let (Some(snapshot), Some(attachments)) = (snapshot, input.relays.get(route)) else {
                return Ok::<_, String>(());
            };
            if attachments.is_empty() {
                return Ok(());
            }
            let message = statement
                .get_or_insert_with(|| self.coverage_statement(case, snapshot, local, eligible));
            let message = message.as_deref().map_err(Clone::clone)?;
            for attachment in attachments {
                let verified = self.verify_attachment(message, attachment);
                if verified {
                    witnesses.insert(attachment.witness);
                }
                checks.push(Check {
                    route: route.into(),
                    witness: attachment.witness,
                    verified,
                });
            }
            Ok(())
        })?;
        let schedule_broadcast = run::run_arm(case, Arm::ScheduleBroadcast);
        Ok(SignedResult {
            id: case.id.clone(),
            relied_on_proof: candidate.attempts.len() < schedule_broadcast.attempts.len(),
            candidate,
            schedule_broadcast,
            checks,
        })
    }

    pub(crate) fn verify_attachment(&self, message: &[u8], attachment: &Attachment) -> bool {
        self.witnesses
            .get(&attachment.witness)
            .zip(decode_hex::<64>(&attachment.signature_hex))
            .is_some_and(|(key, signature)| {
                key.verify_strict(message, &Signature::from_bytes(&signature))
                    .is_ok()
            })
    }

    pub(crate) fn current_snapshot(&self, case: &Case) -> Option<&Snapshot> {
        self.snapshots.get(&case.id).filter(|snapshot| {
            snapshot.grant_epoch == case.action.current_epoch
                && snapshot.valid_from_tick <= case.tick
                && case.tick < snapshot.expires_at_tick
        })
    }

    pub(crate) fn evidence(&self) -> TrustEvidence {
        self.evidence
    }

    pub(crate) fn coverage_statement(
        &self,
        case: &Case,
        snapshot: &Snapshot,
        local: &Receipt,
        eligible: &[&str],
    ) -> Result<Vec<u8>, String> {
        serde_json::to_vec(&CoverageStatement {
            domain: "agentcottage.h1.complete-coverage.v1",
            profile: &self.profile,
            trust_sha256: &self.pin,
            case_id: &case.id,
            root: &case.root,
            target: &case.target,
            snapshot_sha256: &snapshot.snapshot_sha256,
            tick: case.tick,
            valid_from_tick: snapshot.valid_from_tick,
            expires_at_tick: snapshot.expires_at_tick,
            grant_epoch: snapshot.grant_epoch,
            revision: local.revision,
            day: local.day,
            schedule_routes: eligible,
        })
        .map_err(|error| error.to_string())
    }
}

fn reference(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}

pub(crate) fn verifying_key(hex: &str) -> Option<VerifyingKey> {
    let bytes = decode_hex::<32>(hex)?;
    let key = VerifyingKey::from_bytes(&bytes).ok()?;
    let point = key.to_edwards();
    (point.compress().to_bytes() == bytes && !key.is_weak() && point.is_torsion_free())
        .then_some(key)
}

pub(crate) fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
    let mut output = [0; N];
    if value.len() != N * 2 {
        return None;
    }
    let nibble = |byte| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    for (output, pair) in output.iter_mut().zip(value.as_bytes().chunks_exact(2)) {
        *output = nibble(pair[0])? * 16 + nibble(pair[1])?;
    }
    Some(output)
}

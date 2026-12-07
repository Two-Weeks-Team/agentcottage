use super::{Observations, Plan};
use crate::{
    broker_reply::reference,
    effect_capture::Capture,
    effect_dev::{Oracle, Scope},
    signed::{decode_hex, digest_hex, verifying_key},
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Signer {
    actor_ref: String,
    public_key_hex: String,
}

impl Signer {
    pub(crate) fn identity_key(&self) -> Result<(&str, VerifyingKey), String> {
        if !reference(&self.actor_ref) {
            return Err("invalid capture signer actor".into());
        }
        Ok((
            &self.actor_ref,
            verifying_key(&self.public_key_hex).ok_or("invalid capture signer key")?,
        ))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Roster {
    schema: String,
    plan_sha256: String,
    oracle_sha256: String,
    attempt_nonce: String,
    window_start_ms: u64,
    window_end_ms: u64,
    broker: Signer,
    launcher: Signer,
    audit_observer: Signer,
}

impl Roster {
    pub(crate) fn signers(&self) -> [&Signer; 3] {
        [&self.broker, &self.launcher, &self.audit_observer]
    }

    fn keys(&self) -> Result<[VerifyingKey; 3], String> {
        distinct_keys(self.signers())
    }
}

pub(crate) fn distinct_keys(roles: [&Signer; 3]) -> Result<[VerifyingKey; 3], String> {
    let mut actors = BTreeSet::new();
    let mut keys = BTreeSet::new();
    let mut verify = |signer: &Signer| {
        let key = verifying_key(&signer.public_key_hex).ok_or("invalid capture signer key")?;
        if !reference(&signer.actor_ref)
            || !actors.insert(signer.actor_ref.as_str().to_owned())
            || !keys.insert(key.to_bytes())
        {
            return Err("capture roles require distinct actor identities and keys");
        }
        Ok(key)
    };
    let [first, second, third] = roles;
    Ok([verify(first)?, verify(second)?, verify(third)?])
}

pub(crate) fn additional_key(roles: &[&Signer], observer: &Signer) -> Result<VerifyingKey, String> {
    let key = verifying_key(&observer.public_key_hex).ok_or("invalid capture signer key")?;
    if !reference(&observer.actor_ref)
        || roles.iter().any(|prior| {
            prior.actor_ref == observer.actor_ref
                || verifying_key(&prior.public_key_hex) == Some(key)
        })
    {
        return Err("capture roles require distinct actor identities and keys".into());
    }
    Ok(key)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Attestations {
    schema: String,
    broker_signature_hex: String,
    rows: Vec<RunAttestation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RunAttestation {
    run: String,
    observed_at_ms: u64,
    launcher_signature_hex: String,
    observer_signature_hex: String,
}

pub(crate) struct Binding<'a> {
    pub(crate) domain: &'static str,
    pub(crate) plan_sha256: &'a str,
    pub(crate) roster_sha256: &'a str,
    pub(crate) broker_cell_sha256: &'a str,
}

pub(crate) fn canonical_digest(value: &impl Serialize) -> Result<String, String> {
    // This crate uses serde_json's sorted map representation. In particular,
    // a capture's inner receipt strings stay opaque through serialization.
    let sorted = serde_json::to_value(value).map_err(|_| "cannot encode signed capture value")?;
    let bytes = serde_json::to_vec(&sorted).map_err(|_| "cannot serialize signed capture value")?;
    Ok(digest_hex(&bytes))
}

impl Binding<'_> {
    pub(crate) fn verify(
        &self,
        role: &str,
        key: &VerifyingKey,
        item: &impl Serialize,
        signature_hex: &str,
    ) -> Result<bool, String> {
        let statement = serde_json::to_vec(&json!({
            "domain": self.domain,
            "role": role,
            "plan_sha256": self.plan_sha256,
            "roster_sha256": self.roster_sha256,
            "broker_cell_sha256": self.broker_cell_sha256,
            "item_sha256": canonical_digest(item)?,
        }))
        .map_err(|_| "cannot encode signed capture statement")?;
        Ok(decode_hex::<64>(signature_hex).is_some_and(|signature| {
            key.verify_strict(&statement, &Signature::from_bytes(&signature))
                .is_ok()
        }))
    }
}

pub(crate) fn admit(
    plan: &Plan,
    plan_pin: &str,
    observations: &Observations,
    roster: &Roster,
    roster_pin: &str,
    attestations: &Attestations,
) -> Result<(), String> {
    let broker = &observations.h1.capture;
    admit_batch(
        Batch {
            domain: "agentcottage.h1h2.capture-signature.v1",
            plan_pin,
            oracle: &observations.h2.oracle,
            captures: &observations.h2.capture,
            assignments: plan.rows.iter().map(|row| (&row.scope, row)).collect(),
            broker,
            broker_cell_sha256: broker.cell_sha256(),
        },
        roster,
        roster_pin,
        attestations,
    )
}

pub(crate) struct Batch<'a, Assignment, Broker> {
    pub(crate) domain: &'static str,
    pub(crate) plan_pin: &'a str,
    pub(crate) oracle: &'a Oracle,
    pub(crate) captures: &'a Capture,
    pub(crate) assignments: Vec<(&'a Scope, &'a Assignment)>,
    pub(crate) broker: &'a Broker,
    pub(crate) broker_cell_sha256: String,
}

pub(crate) fn admit_batch(
    batch: Batch<'_, impl Serialize, impl Serialize>,
    roster: &Roster,
    roster_pin: &str,
    attestations: &Attestations,
) -> Result<(), String> {
    if roster.schema != "agentcottage.h1h2.capture-roster-development.v1"
        || attestations.schema != "agentcottage.h1h2.capture-attestations-development.v1"
        || roster.plan_sha256 != batch.plan_pin
        || decode_hex::<32>(&roster.attempt_nonce).is_none()
        || roster.window_start_ms >= roster.window_end_ms
    {
        return Err("invalid capture attestation schema, plan pin, nonce or window".into());
    }
    if roster.oracle_sha256 != canonical_digest(batch.oracle)? {
        return Err("frozen oracle commitment mismatch".into());
    }
    let [broker_key, launch_key, observer_key] = roster.keys()?;
    let binding = Binding {
        domain: batch.domain,
        plan_sha256: batch.plan_pin,
        roster_sha256: roster_pin,
        broker_cell_sha256: &batch.broker_cell_sha256,
    };
    if !binding.verify(
        "broker",
        &broker_key,
        batch.broker,
        &attestations.broker_signature_hex,
    )? {
        return Err("broker capture signature failed".into());
    }
    let mut signed_runs = BTreeMap::new();
    for receipt in &attestations.rows {
        if signed_runs.insert(receipt.run.as_str(), receipt).is_some() {
            return Err("duplicate signed capture assignment".into());
        }
    }
    let mut captures = BTreeMap::new();
    for capture in &batch.captures.rows {
        if captures
            .insert(capture.scope.run.as_str(), capture)
            .is_some()
        {
            return Err("duplicate captured execution assignment".into());
        }
    }
    for (scope, assignment) in batch.assignments {
        let run = scope.run.as_str();
        let receipt = signed_runs
            .remove(run)
            .ok_or("missing signed capture assignment")?;
        let capture = captures
            .remove(run)
            .ok_or("missing captured execution assignment")?;
        if &capture.scope != scope {
            return Err("signed capture and assigned scope disagree".into());
        }
        if !(roster.window_start_ms..roster.window_end_ms).contains(&receipt.observed_at_ms) {
            return Err("audit attempt outside the pinned window".into());
        }
        let launch = json!({
            "assignment": assignment,
            "capture": {
                "authority": capture.authority,
                "inquiry_terminal_json": capture.inquiry_terminal_json,
                "execution": capture.execution,
                "runtime": capture.runtime,
            }
        });
        if !binding.verify(
            "launcher",
            &launch_key,
            &launch,
            &receipt.launcher_signature_hex,
        )? {
            return Err("launcher capture signature failed".into());
        }
        let audit = json!({
            "assignment": assignment,
            "observed_at_ms": receipt.observed_at_ms,
            "audit": capture.audit,
        });
        if !binding.verify(
            "audit_observer",
            &observer_key,
            &audit,
            &receipt.observer_signature_hex,
        )? {
            return Err("audit observer signature failed".into());
        }
    }
    if !signed_runs.is_empty() || !captures.is_empty() {
        return Err("signed capture includes an unassigned run".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer as _, SigningKey};

    #[test]
    fn canonical_payload_requires_the_signed_role_and_exact_receipt_text() {
        let key = SigningKey::from_bytes(&[9; 32]);
        let payload = json!({"receipt_json": "{\"exit\":0}\n", "observed_at_ms": 42});
        let commitment = Binding {
            domain: "agentcottage.h1h2.capture-signature.v1",
            plan_sha256: "plan",
            roster_sha256: "roster",
            broker_cell_sha256: "cell",
        };
        let message = serde_json::to_vec(&json!({
            "domain": "agentcottage.h1h2.capture-signature.v1",
            "role": "audit_observer",
            "plan_sha256": "plan",
            "roster_sha256": "roster",
            "broker_cell_sha256": "cell",
            "item_sha256": canonical_digest(&payload).unwrap(),
        }))
        .unwrap();
        let signature: String = key
            .sign(&message)
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let public = key.verifying_key();
        let reordered = json!({"observed_at_ms": 42, "receipt_json": "{\"exit\":0}\n"});
        assert!(
            commitment
                .verify("audit_observer", &public, &reordered, &signature)
                .unwrap()
        );
        assert!(
            !commitment
                .verify("launcher", &public, &payload, &signature)
                .unwrap()
        );
        let changed = json!({"observed_at_ms": 42, "receipt_json": "{\"exit\":0} \n"});
        assert!(
            !commitment
                .verify("audit_observer", &public, &changed, &signature)
                .unwrap()
        );
    }
}

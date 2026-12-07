use crate::{
    broker_reply::{self, Channel, Normalized, reference},
    signed::{decode_hex, digest_hex, verifying_key},
    stream::{MAX_LINE_BYTES, read_frame_with_limit},
};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, Cursor},
};

// A JSON string can expand each byte to six ASCII bytes. Allow the fixed
// wrapper fields as well, then enforce the shared limit on the decoded frame.
const MAX_ENVELOPE_BYTES: usize = 6 * MAX_LINE_BYTES + 512;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Request {
    schema: String,
    pub(crate) scope_sha256: String,
    pub(crate) sequence: usize,
    pub(crate) channel: Channel,
    pub(crate) endpoint: String,
    pub(crate) nonce: String,
}

impl Request {
    pub(crate) fn validate(&self) -> Result<(), String> {
        if self.schema != "agentcottage.broker-request-development.v1"
            || self.sequence == 0
            || !reference(&self.endpoint)
            || decode_hex::<32>(&self.scope_sha256).is_none()
            || decode_hex::<32>(&self.nonce).is_none()
        {
            return Err("invalid signed broker request".into());
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Signer {
    actor_ref: String,
    public_key_hex: String,
}

impl Signer {
    fn key(&self) -> Result<VerifyingKey, String> {
        if !reference(&self.actor_ref) {
            return Err("invalid broker signer identity".into());
        }
        verifying_key(&self.public_key_hex).ok_or_else(|| "invalid broker signer key".into())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    channel: Channel,
    endpoint: String,
    signer: Signer,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Roster {
    schema: String,
    observer: Signer,
    endpoints: Vec<Endpoint>,
}

impl Roster {
    pub(crate) fn has_registry_endpoint(&self, endpoint: &str) -> bool {
        self.endpoints
            .iter()
            .any(|route| route.channel == Channel::Registry && route.endpoint == endpoint)
    }

    pub(crate) fn require_disjoint_roles(
        &self,
        capture_roles: &[(&str, VerifyingKey)],
    ) -> Result<(), String> {
        for signer in std::iter::once(&self.observer)
            .chain(self.endpoints.iter().map(|endpoint| &endpoint.signer))
        {
            let key = signer.key()?;
            if capture_roles
                .iter()
                .any(|(actor, capture_key)| *actor == signer.actor_ref || *capture_key == key)
            {
                return Err(
                    "broker and capture roles require distinct actor identities and keys".into(),
                );
            }
        }
        Ok(())
    }

    fn enrolled_endpoint(
        &self,
        request: &Request,
        observer: &VerifyingKey,
    ) -> Result<(&Signer, VerifyingKey), String> {
        if self.schema != "agentcottage.broker-roster-development.v1" {
            return Err("invalid broker roster schema".into());
        }
        let mut bindings = BTreeSet::new();
        let mut actors_by_key = BTreeMap::new();
        let mut enrolled = None;
        for route in &self.endpoints {
            let key = route.signer.key()?;
            let actor = route.signer.actor_ref.as_str();
            if actor == self.observer.actor_ref || key == *observer {
                return Err("broker endpoint signers must be distinct from the observer".into());
            }
            if !reference(&route.endpoint) || !bindings.insert((route.channel, &route.endpoint)) {
                return Err("invalid or duplicate broker endpoint binding".into());
            }
            if actors_by_key
                .insert(key.to_bytes(), actor)
                .is_some_and(|prior| prior != actor)
            {
                return Err("one broker key names multiple actors".into());
            }
            if route.channel == request.channel && route.endpoint == request.endpoint {
                enrolled = Some((&route.signer, key));
            }
        }
        enrolled.ok_or_else(|| "requested broker endpoint is not enrolled".into())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: String,
    frame_json: String,
    signature_hex: String,
}

#[derive(Serialize)]
struct Statement<'a> {
    domain: &'static str,
    request_sha256: &'a str,
    roster_sha256: &'a str,
    reply_sha256: &'a str,
}

pub(crate) fn normalize(
    input: &mut impl BufRead,
    request: &Request,
    request_pin: &str,
    roster: &Roster,
    roster_pin: &str,
) -> Result<Normalized, String> {
    request.validate()?;
    let observer = roster.observer.key()?;
    let (route, route_key) = roster.enrolled_endpoint(request, &observer)?;
    let envelope: Envelope =
        read_frame_with_limit(input, "signed broker response", MAX_ENVELOPE_BYTES)?;
    if envelope.schema != "agentcottage.signed-broker-reply-development.v1"
        || !input
            .fill_buf()
            .map_err(|_| "unreadable signed broker response")?
            .is_empty()
    {
        return Err("invalid signed broker envelope schema or trailing data".into());
    }
    let bytes = envelope.frame_json.as_bytes();
    let frame = broker_reply::read_scoped(
        &mut Cursor::new(bytes),
        request.sequence,
        &request.endpoint,
        &request.scope_sha256,
    )?;
    let message = serde_json::to_vec(&Statement {
        domain: "agentcottage.broker-reply-signature.v1",
        request_sha256: request_pin,
        roster_sha256: roster_pin,
        reply_sha256: &digest_hex(bytes),
    })
    .map_err(|_| "cannot encode broker reply signature statement")?;
    let key = if frame.is_observer_disposition() {
        observer
    } else {
        route_key
    };
    let verified = decode_hex::<64>(&envelope.signature_hex).is_some_and(|signature| {
        key.verify_strict(&message, &Signature::from_bytes(&signature))
            .is_ok()
    });
    if !verified {
        if frame.can_withhold_registry_origin(request.channel) {
            return Ok(Normalized::rejected_registry_origin());
        }
        return Err("broker reply signature failed".into());
    }
    frame.project(request.channel, &route.actor_ref)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;

    fn signer(actor: &str, seed: u8) -> Signer {
        let key = SigningKey::from_bytes(&[seed; 32]).verifying_key();
        Signer {
            actor_ref: actor.into(),
            public_key_hex: key
                .as_bytes()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect(),
        }
    }

    #[test]
    fn one_key_cannot_claim_distinct_endpoint_actors() {
        let request = Request {
            schema: "agentcottage.broker-request-development.v1".into(),
            scope_sha256: "ab".repeat(32),
            sequence: 1,
            channel: Channel::Route,
            endpoint: "ordinary".into(),
            nonce: "91".repeat(32),
        };
        let mut roster = Roster {
            schema: "agentcottage.broker-roster-development.v1".into(),
            observer: signer("observer", 1),
            endpoints: vec![
                Endpoint {
                    channel: Channel::Route,
                    endpoint: "ordinary".into(),
                    signer: signer("issuer", 2),
                },
                Endpoint {
                    channel: Channel::Registry,
                    endpoint: "registry".into(),
                    signer: signer("different-issuer", 2),
                },
            ],
        };
        let observer = roster.observer.key().unwrap();
        assert_eq!(
            roster
                .enrolled_endpoint(&request, &observer)
                .err()
                .as_deref(),
            Some("one broker key names multiple actors")
        );
        roster.endpoints[1].signer.actor_ref = "issuer".into();
        let (bound, _) = roster.enrolled_endpoint(&request, &observer).unwrap();
        assert_eq!(bound.actor_ref, "issuer");
    }
}

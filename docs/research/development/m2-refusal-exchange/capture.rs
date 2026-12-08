#[cfg(test)]
pub(crate) mod refusal_capture_development {
    use super::*;

    pub const NAMESPACE: &str = "agentcottage-m2-refusal-capture-development-v1";

    pub struct Exchange<'a> {
        pub attempt: &'a str,
        pub prepared: &'a [u8],
        pub request: &'a [u8],
        pub refusal: &'a [u8],
    }

    impl Exchange<'_> {
        pub fn statement(&self, anchor: &VerifiedAnchor) -> String {
            serde_json::json!({
                "schema": "agentcottage.m2.development-refusal-exchange.v1",
                "disposition": "revocation_refusal_observed",
                "attempt": self.attempt,
                "anchor_sha256": anchor.manifest_digest(),
                "signers_sha256": anchor.signers_digest(),
                "prepared_sha256": digest(self.prepared),
                "request_sha256": digest(self.request),
                "refusal_sha256": digest(self.refusal),
            })
            .to_string()
        }

        pub fn verify(&self, _anchor: &VerifiedAnchor, _signature: Option<&[u8]>) -> Result<()> {
            Err("development exact exchange verification absent".into())
        }
    }
}

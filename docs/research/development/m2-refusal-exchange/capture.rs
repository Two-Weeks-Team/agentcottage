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

        pub fn verify(&self, anchor: &VerifiedAnchor, signature: Option<&[u8]>) -> Result<()> {
            let signature = signature.ok_or("missing observer exchange receipt")?;
            let snapshot = tempfile::tempdir()?;
            let signers_path = snapshot.path().join("allowed_signers");
            let signature_path = snapshot.path().join("exchange.sig");
            fs::write(&signers_path, &anchor.signers)?;
            fs::write(&signature_path, signature)?;
            if !anchor::signature_valid(
                NAMESPACE,
                "observer",
                &signers_path,
                &signature_path,
                self.statement(anchor).as_bytes(),
            )? {
                return Err("observer exchange signature differs".into());
            }

            let preparation: Envelope = serde_json::from_slice(self.prepared)?;
            let request: Envelope = serde_json::from_slice(self.request)?;
            let refusal: Envelope = serde_json::from_slice(self.refusal)?;
            let denial = verify_revocation_denial(anchor, &preparation, &refusal)?;
            verify_signature(anchor, &request, "executor")?;
            let prepared_fields: Receipt = serde_json::from_str(&preparation.payload)?;
            let requested_fields: StartRequest = serde_json::from_str(&request.payload)?;
            if requested_fields.prepared_digest != source_digest(&preparation)
                || requested_fields.issued_at < prepared_fields.issued_at
                || requested_fields.expires_at > anchor.expires_at
                || !(requested_fields.issued_at..requested_fields.expires_at)
                    .contains(&denial.denied_at)
                || requested_fields.expires_at - requested_fields.issued_at > START_SECONDS
            {
                return Err("refusal outside the bound request scope".into());
            }
            Ok(())
        }
    }
}

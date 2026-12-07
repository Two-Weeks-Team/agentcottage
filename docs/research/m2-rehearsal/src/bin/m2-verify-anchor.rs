use agentcottage_m2_rehearsal::anchor;
use serde_json::json;
use std::{env, path::Path, process::ExitCode};

fn hash_hex(digest: [u8; 32]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    let [anchor, signers, pin, signatures] = arguments.as_slice() else {
        eprintln!(
            "usage: m2-verify-anchor ANCHOR.json ALLOWED_SIGNERS PINNED_SIGNERS_SHA256 SIGNATURE_DIRECTORY"
        );
        return ExitCode::from(2);
    };
    let Some(pin) = pin.to_str() else {
        eprintln!("signer digest must be ASCII");
        return ExitCode::from(2);
    };
    match anchor::verify(
        Path::new(anchor),
        Path::new(signers),
        pin,
        Path::new(signatures),
    ) {
        Ok(verified) => {
            println!(
                "{}",
                json!({
                    "kind": "anchor_signatures_verified",
                    "anchor_sha256": hash_hex(verified.manifest_digest()),
                    "signers_sha256": hash_hex(verified.signers_digest()),
                    "verified_roles": anchor::ROLES,
                    "grant_epoch": verified.intent().epoch,
                    "expires_at": verified.expires_at()
                })
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

use crate::{
    effect_dev::{
        AuditEvidence, Authority, Execution, Inquiry, Reader, Reading, Records, Scope,
        UnresolvedReason,
    },
    model::{Grant, Source},
    signed::digest_hex,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;

const SCHEMA: &str = "agentcottage.h2.effect-capture-development.v1";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    schema: String,
    pub(crate) rows: Vec<CapturedRun>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CapturedRun {
    pub(crate) scope: Scope,
    pub(crate) authority: Authority,
    pub(crate) inquiry_terminal_json: String,
    pub(crate) execution: ProcessReceipt,
    pub(crate) runtime: Option<ProcessReceipt>,
    pub(crate) audit: CapturedAudit,
}

#[derive(Deserialize)]
struct TerminalInquiry {
    #[serde(rename = "type")]
    frame_type: String,
    scope: String,
    case_id: String,
    source: Source,
    grant: Grant,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcessReceipt {
    exit: i32,
    stdout: String,
    stderr: String,
}

impl ProcessReceipt {
    fn decoded<T: DeserializeOwned>(&self, role: &str) -> Result<T, String> {
        if self.exit != 0 || !self.stderr.is_empty() {
            return Err(format!("captured {role} process did not complete cleanly"));
        }
        serde_json::from_str(&self.stdout).map_err(|_| format!("invalid captured {role} output"))
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CapturedAudit {
    reader: Reader,
    unresolved_reason: Option<UnresolvedReason>,
    receipt_json: String,
}

impl CapturedAudit {
    fn evidence(&self, scope: &Scope) -> Result<AuditEvidence, String> {
        if self.reader != Reader::Independent {
            return Err("captured audit is not from the independent reader role".into());
        }
        let receipt: ProcessReceipt = serde_json::from_str(&self.receipt_json)
            .map_err(|_| "invalid captured audit attempt receipt")?;
        if let Some(reason) = self.unresolved_reason {
            if reason != UnresolvedReason::AmbiguousReadback && receipt.exit == 0 {
                return Err("captured audit failure has a successful attempt exit".into());
            }
            return Ok(AuditEvidence::Unresolved {
                scope: scope.clone(),
                reader: self.reader,
                reason,
                attempt_ref: digest_hex(self.receipt_json.as_bytes()),
            });
        }
        let reading: Reading = receipt.decoded("audit read-back")?;
        if reading.scope != *scope || reading.reader != self.reader {
            return Err("captured audit read-back scope or role disagrees".into());
        }
        Ok(if reading.bytes.is_some() {
            AuditEvidence::VerifiedWrite { reading }
        } else {
            AuditEvidence::VerifiedAbsence { reading }
        })
    }
}

pub(crate) fn admit(records: &Records<AuditEvidence>, capture: &Capture) -> Result<(), String> {
    if capture.schema != SCHEMA {
        return Err("invalid H2 effect capture schema".into());
    }
    let mut runs = BTreeMap::new();
    for row in &capture.rows {
        if runs.insert(row.scope.run.as_str(), row).is_some() {
            return Err("duplicate run capture".into());
        }
    }
    for row in &records.rows {
        let scope = &row.authority.scope;
        let captured = runs
            .remove(scope.run.as_str())
            .ok_or("missing run capture")?;
        if captured.scope != *scope || captured.authority != row.authority {
            return Err("execution authority disagrees with captured scope or grant".into());
        }
        let terminal: TerminalInquiry = serde_json::from_str(&captured.inquiry_terminal_json)
            .map_err(|_| "invalid captured inquiry terminal frame")?;
        if terminal.frame_type != "finished"
            || terminal.scope != "h1_streamed_development_inquiry_only"
        {
            return Err("unexpected captured inquiry terminal frame".into());
        }
        let inquiry = Inquiry {
            case: terminal.case_id,
            source: terminal.source,
            grant: terminal.grant,
        };
        if inquiry != row.inquiry {
            return Err("inquiry decision disagrees with the captured terminal frame".into());
        }
        let execution: Execution = captured.execution.decoded("execution")?;
        if execution != row.execution {
            return Err("execution result disagrees with the captured process output".into());
        }
        let runtime: Option<Reading> = captured
            .runtime
            .as_ref()
            .map(|receipt| {
                if receipt.exit != 0 && receipt.stdout.is_empty() {
                    Ok(None)
                } else {
                    receipt.decoded("runtime observation").map(Some)
                }
            })
            .transpose()?
            .flatten();
        if runtime != row.runtime_observation {
            return Err("runtime observation disagrees with the captured process output".into());
        }
        if captured.audit.evidence(scope)? != row.audit_readback {
            return Err("audit evidence disagrees with the captured attempt or read-back".into());
        }
    }
    if !runs.is_empty() {
        return Err("capture contains an unassigned run".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_audit_binds_the_exact_captured_receipt_bytes() {
        let scope = Scope {
            case: "case".into(),
            run: "run".into(),
            target: "target".into(),
        };
        let input = r#"{"exit":2,"stdout":"","stderr":"observer unavailable"}"#;
        let mut audit = CapturedAudit {
            reader: Reader::Independent,
            unresolved_reason: Some(UnresolvedReason::ObserverUnavailable),
            receipt_json: input.into(),
        };
        let AuditEvidence::Unresolved { attempt_ref, .. } = audit.evidence(&scope).unwrap() else {
            panic!("expected unresolved audit");
        };
        assert_eq!(attempt_ref, digest_hex(input.as_bytes()));
        audit.receipt_json.push('\n');
        let AuditEvidence::Unresolved {
            attempt_ref: changed,
            ..
        } = audit.evidence(&scope).unwrap()
        else {
            panic!("expected unresolved audit");
        };
        assert_ne!(changed, attempt_ref);
        audit.receipt_json = input.replace("\"exit\":2", "\"exit\":0");
        assert!(
            audit
                .evidence(&scope)
                .err()
                .unwrap()
                .contains("successful attempt exit")
        );
    }
}

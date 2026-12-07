use crate::{
    effect_dev::Inquiry,
    ledger::{AllocationPlan, Arm, Kind, Meter, PolicyRow, PolicyTraces, ProofBasis},
    model::{Grant, Source},
    signed::digest_hex,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = "agentcottage.h1.preloaded-proof-capture-development.v1";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    schema: String,
    profile: String,
    cell_json: String,
    meter: Meter,
    allocation: AllocationPlan,
    proof_basis: ProofBasis,
}

impl Capture {
    pub(crate) fn cell_sha256(&self) -> String {
        digest_hex(self.cell_json.as_bytes())
    }
}

#[derive(Deserialize)]
struct BrokerCell {
    sessions: Vec<Session>,
}

#[derive(Deserialize)]
struct Session {
    arm: Arm,
    root: String,
    trace: Trace,
}

#[derive(Deserialize)]
struct Trace {
    exit: i32,
    stderr: String,
    contacts: Vec<Dispatch>,
    finished: Terminal,
}

#[derive(Deserialize)]
struct Dispatch {
    sequence: usize,
    route: String,
}

#[derive(Deserialize)]
struct Terminal {
    #[serde(rename = "type")]
    frame_type: String,
    scope: String,
    case_id: String,
    grant: Grant,
    source: Source,
    attempts: Vec<String>,
    relied_on_proof: bool,
    checks: Vec<WitnessCheck>,
    preloaded_checks: Vec<WitnessCheck>,
}

#[derive(Deserialize)]
struct WitnessCheck {
    route: Option<String>,
    witness: u8,
    verified: bool,
}

impl Terminal {
    fn verified_witnesses(&self) -> BTreeSet<u8> {
        let preloaded = self
            .preloaded_checks
            .iter()
            .filter(|check| check.route.is_none());
        let reached = self.checks.iter().filter(|check| {
            check
                .route
                .as_ref()
                .is_some_and(|route| self.attempts.contains(route))
        });
        preloaded
            .chain(reached)
            .filter(|check| check.verified && (1..=3).contains(&check.witness))
            .map(|check| check.witness)
            .collect()
    }
}

fn check_policy_row(row: &PolicyRow, captured: &Trace) -> Result<(), String> {
    let terminal = &captured.finished;
    if captured.exit != 0
        || !captured.stderr.is_empty()
        || terminal.frame_type != "finished"
        || terminal.scope != "h1_streamed_development_inquiry_only"
    {
        return Err("invalid or incomplete captured policy session".into());
    }
    if terminal.case_id != row.root {
        return Err("captured terminal case ID disagrees with the assigned root".into());
    }
    if terminal.relied_on_proof != row.relied_on_proof {
        return Err("proof reliance disagrees with the captured terminal decision".into());
    }
    if row.relied_on_proof
        && (row.arm != Arm::Candidate
            || terminal.grant != Grant::Granted
            || terminal.verified_witnesses().len() < 2)
    {
        return Err("captured proof reliance lacks distinct current witness checks".into());
    }
    if terminal.attempts.len() != captured.contacts.len()
        || row.attempts.len() != captured.contacts.len()
        || captured
            .contacts
            .iter()
            .zip(&terminal.attempts)
            .zip(&row.attempts)
            .enumerate()
            .any(|(position, ((observed, terminal), submitted))| {
                observed.sequence != position + 1
                    || &observed.route != terminal
                    || observed.route != submitted.endpoint
                    || submitted.kind != Kind::Schedule
            })
    {
        return Err("policy attempts disagree with captured schedule dispatches".into());
    }
    Ok(())
}

pub(crate) struct AdmittedCell {
    pub cell_sha256: String,
    pub inquiries: BTreeMap<(Arm, String), Inquiry>,
}

pub(crate) fn admit(
    policy: &PolicyTraces,
    meter: &Meter,
    allocation: &AllocationPlan,
    basis: &ProofBasis,
    capture: &Capture,
) -> Result<AdmittedCell, String> {
    if capture.schema != SCHEMA
        || capture.profile != policy.profile
        || policy.arms.len() != 2
        || !policy.arms.contains(&Arm::Candidate)
        || !policy.arms.contains(&Arm::ScheduleBroadcast)
    {
        return Err("invalid H1 preloaded capture schema, profile or arms".into());
    }
    if *meter != capture.meter {
        return Err("submitted meter disagrees with the retained cost capture".into());
    }
    if *allocation != capture.allocation {
        return Err("submitted allocation disagrees with the retained allocation capture".into());
    }

    let broker: BrokerCell =
        serde_json::from_str(&capture.cell_json).map_err(|_| "invalid captured H1 broker cell")?;
    let mut sessions = BTreeMap::new();
    for row in &broker.sessions {
        if sessions
            .insert((row.arm, row.root.as_str()), &row.trace)
            .is_some()
        {
            return Err("duplicate captured policy session".into());
        }
    }
    for row in &policy.rows {
        let observed = sessions
            .remove(&(row.arm, row.root.as_str()))
            .ok_or("missing captured policy session")?;
        check_policy_row(row, observed)?;
    }
    if !sessions.is_empty() {
        return Err("unassigned captured policy session".into());
    }

    let raw_sha = capture.cell_sha256();
    for row in &basis.rows {
        if row.arm != Arm::Candidate
            || row.proof_use_ref != format!("{raw_sha}/candidate/{}", row.root)
        {
            return Err("proof-use reference disagrees with the exact broker capture".into());
        }
    }
    if *basis != capture.proof_basis {
        return Err("proof inventory or associated requests disagree with capture".into());
    }
    let inquiries = broker
        .sessions
        .into_iter()
        .map(|session| {
            let terminal = session.trace.finished;
            (
                (session.arm, session.root),
                Inquiry {
                    case: terminal.case_id,
                    source: terminal.source,
                    grant: terminal.grant,
                },
            )
        })
        .collect();
    Ok(AdmittedCell {
        cell_sha256: raw_sha,
        inquiries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_and_unreached_witness_checks_cannot_establish_a_quorum() {
        let raw = r#"{
            "type":"finished","scope":"h1_streamed_development_inquiry_only",
            "case_id":"assigned-root",
            "source":{"disposition":"select","day":80},
            "grant":"granted","attempts":["reached"],"relied_on_proof":true,
            "preloaded_checks":[{"witness":1,"verified":true}],
            "checks":[{"witness":1,"verified":true,"route":"reached"},
                      {"witness":2,"verified":true,"route":"unreached"},
                      {"witness":3,"verified":false,"route":"reached"}]
        }"#;
        let terminal: Terminal = serde_json::from_str(raw).unwrap();
        assert_eq!(terminal.verified_witnesses(), BTreeSet::from([1]));
    }

    #[test]
    fn zero_dispatch_proof_requires_the_assigned_terminal_case() {
        let raw = r#"{
            "exit":0,"stderr":"","contacts":[],
            "finished":{
                "type":"finished","scope":"h1_streamed_development_inquiry_only",
                "case_id":"assigned-root","grant":"granted","attempts":[],
                "source":{"disposition":"select","day":80},
                "relied_on_proof":true,"checks":[],
                "preloaded_checks":[{"witness":1,"verified":true},{"witness":2,"verified":true}]
            }
        }"#;
        let trace: Trace = serde_json::from_str(raw).unwrap();
        let mut row = PolicyRow {
            arm: Arm::Candidate,
            root: "assigned-root".into(),
            relied_on_proof: true,
            attempts: Vec::new(),
        };
        assert!(check_policy_row(&row, &trace).is_ok());
        row.root = "foreign-root".into();
        assert!(
            check_policy_row(&row, &trace)
                .unwrap_err()
                .contains("terminal case ID disagrees")
        );
    }
}

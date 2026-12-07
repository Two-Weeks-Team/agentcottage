use crate::ledger::*;

#[derive(Clone)]
struct Inputs {
    policy: PolicyTraces,
    meter: Meter,
    plan: AllocationPlan,
}

impl Inputs {
    fn audit(&self) -> Result<Audit, String> {
        reconcile(&self.policy, &self.meter, &self.plan)
    }

    fn proof(&mut self, kind: Kind, beneficiaries: Vec<Arm>) {
        let id = format!("proof-{}", self.meter.requests.len());
        self.meter.requests.push(MeterEvent {
            id: id.clone(),
            kind,
            endpoint: "proof-service".into(),
            payer: Arm::Candidate,
            root: None,
            operation: "prepare-snapshot".into(),
            attempt: 1,
            phase: Phase::BeforeEpisode,
            outcome: Outcome::Timeout,
            authorization: Authorization::Current,
        });
        self.plan.rows.push(Allocation {
            request_id: id,
            beneficiaries,
        });
    }
}

fn inputs() -> Inputs {
    let mut test = Inputs {
        policy: PolicyTraces {
            schema: POLICY_SCHEMA.into(),
            profile: "covered-budget-development".into(),
            arms: vec![Arm::Candidate, Arm::ScheduleBroadcast],
            roots: Vec::new(),
            rows: Vec::new(),
        },
        meter: Meter {
            schema: METER_SCHEMA.into(),
            profile: "covered-budget-development".into(),
            evidence: Evidence::DevelopmentFixture,
            capture_ref: "fixture-meter-before-and-during".into(),
            requests: Vec::new(),
        },
        plan: AllocationPlan {
            schema: ALLOCATION_SCHEMA.into(),
            profile: "covered-budget-development".into(),
            rows: Vec::new(),
            zero_incremental_proof: Vec::new(),
        },
    };
    for (index, width) in [1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4].into_iter().enumerate() {
        let root = format!("paired-root-{index}");
        test.policy.roots.push(root.clone());
        for arm in [Arm::Candidate, Arm::ScheduleBroadcast] {
            let carried = arm == Arm::Candidate && index >= 8;
            let mut attempts = Vec::new();
            for route in 0..if carried { 1 } else { width } {
                let id = format!("request-{}", test.meter.requests.len());
                let endpoint = format!("schedule-{route}");
                attempts.push(Contact {
                    id: id.clone(),
                    kind: Kind::Schedule,
                    endpoint: endpoint.clone(),
                });
                test.meter.requests.push(MeterEvent {
                    id: id.clone(),
                    kind: Kind::Schedule,
                    endpoint,
                    payer: arm,
                    root: Some(root.clone()),
                    operation: "ordinary-inquiry".into(),
                    attempt: 1,
                    phase: Phase::DuringEpisode,
                    outcome: Outcome::Delivered,
                    authorization: Authorization::Current,
                });
                test.plan.rows.push(Allocation {
                    request_id: id,
                    beneficiaries: vec![arm],
                });
            }
            test.policy.rows.push(PolicyRow {
                arm,
                root: root.clone(),
                relied_on_proof: carried,
                attempts,
            });
        }
    }
    test
}

#[test]
fn budget_uses_individually_metered_preparation_and_failed_attempts() {
    let mut test = inputs();
    test.proof(Kind::Issue, vec![Arm::Candidate, Arm::ScheduleBroadcast]);
    test.proof(Kind::Refresh, vec![Arm::Candidate]);
    let audit = test.audit().unwrap();
    assert_eq!(audit.physical_contacts, 44);
    let candidate = &audit.arms[&Arm::Candidate];
    assert_eq!(candidate.physical_payer_contacts, 18);
    assert_eq!(candidate.standalone_contacts, 18);
    assert_eq!(candidate.standalone_by_kind[&Kind::Issue], 1);
    assert_eq!(candidate.standalone_by_kind[&Kind::Refresh], 1);
    assert_eq!(
        audit.arms[&Arm::ScheduleBroadcast].physical_payer_contacts,
        26
    );
    assert_eq!(audit.arms[&Arm::ScheduleBroadcast].standalone_contacts, 27);
    assert_eq!(
        audit.candidate_contact_margin_met, None,
        "broadcast must stay the frozen 26-contact comparator"
    );

    let mut ordinary_comparison = test.clone();
    ordinary_comparison.plan.rows[42].beneficiaries.pop();
    assert_eq!(
        ordinary_comparison
            .audit()
            .unwrap()
            .candidate_contact_margin_met,
        Some(true)
    );
    ordinary_comparison.proof(Kind::Relay, vec![Arm::Candidate]);
    let audit = ordinary_comparison.audit().unwrap();
    assert_eq!(audit.arms[&Arm::Candidate].standalone_contacts, 19);
    assert_eq!(audit.candidate_contact_margin_met, Some(false));
    println!("H1_LEDGER\t18\t26\ttrue");
    println!("H1_LEDGER\t19\t26\tfalse");
}

#[test]
fn proof_use_with_no_upstream_capture_needs_a_specific_equal_access_inventory() {
    let mut test = inputs();
    assert!(test.audit().unwrap_err().contains("zero incremental proof"));
    test.plan.zero_incremental_proof.push(ProofInventory {
        arm: Arm::Candidate,
        inventory_ref: "fixture-existing-snapshot".into(),
        equivalent_access_ref: "fixture-shared-permissions".into(),
    });
    assert_eq!(
        test.audit().unwrap().candidate_contact_margin_met,
        Some(true)
    );
    test.plan.zero_incremental_proof[0]
        .equivalent_access_ref
        .clear();
    assert!(test.audit().unwrap_err().contains("inventory"));
}

#[test]
fn retains_retries_and_batch_members_and_counts_denied_attempts() {
    let mut test = inputs();
    test.proof(Kind::Issue, vec![Arm::Candidate]);
    let mut retry = test.meter.requests[42].clone();
    retry.id = "one-retry".into();
    retry.attempt = 2;
    retry.outcome = Outcome::Refused;
    retry.authorization = Authorization::Denied;
    let mut batch = retry.clone();
    batch.id = "other-batch-recipient".into();
    batch.endpoint = "second-proof-service".into();
    batch.attempt = 1;
    batch.authorization = Authorization::Current;
    for row in [retry, batch] {
        test.plan.rows.push(Allocation {
            request_id: row.id.clone(),
            beneficiaries: vec![Arm::Candidate],
        });
        test.meter.requests.push(row);
    }
    let audit = test.audit().unwrap();
    assert_eq!(audit.physical_contacts, 45);
    assert_eq!(
        audit.arms[&Arm::Candidate].standalone_by_kind[&Kind::Issue],
        3
    );
    assert_eq!(audit.arms[&Arm::Candidate].unauthorized_payer_contacts, 1);
    assert_eq!(audit.candidate_contact_margin_met, Some(false));
}

#[test]
fn rejects_fabrication_omission_and_duplicate_accounting() {
    let mut original = inputs();
    original.proof(Kind::Issue, vec![Arm::Candidate]);
    assert!(original.audit().is_ok());

    let mut bad = original.clone();
    bad.meter.requests.push(bad.meter.requests[0].clone());
    assert!(bad.audit().unwrap_err().contains("duplicate request ID"));

    let mut bad = original.clone();
    bad.plan.rows.pop();
    assert!(bad.audit().unwrap_err().contains("missing allocation"));

    let mut bad = original.clone();
    bad.plan.rows.push(bad.plan.rows[0].clone());
    assert!(bad.audit().unwrap_err().contains("duplicate allocation"));

    let mut bad = original.clone();
    bad.plan.rows[42].beneficiaries.push(Arm::Candidate);
    assert!(bad.audit().unwrap_err().contains("duplicate beneficiary"));

    let mut bad = original.clone();
    let mut shadow = bad.meter.requests[42].clone();
    shadow.id = "shadow-after-timeout".into();
    bad.plan.rows.push(Allocation {
        request_id: shadow.id.clone(),
        beneficiaries: vec![Arm::Candidate],
    });
    bad.meter.requests.push(shadow);
    assert!(bad.audit().unwrap_err().contains("attempt ordinal"));

    let mut bad = original.clone();
    let multi = bad
        .policy
        .rows
        .iter_mut()
        .find(|row| row.attempts.len() > 1)
        .unwrap();
    multi.attempts.reverse();
    assert!(bad.audit().unwrap_err().contains("ordered policy attempts"));

    let mut bad = original.clone();
    let mut phantom = bad.policy.rows[0].attempts[0].clone();
    phantom.id = "never-seen".into();
    bad.policy.rows[0].attempts.push(phantom);
    assert!(bad.audit().unwrap_err().contains("ordered policy attempts"));

    let mut bad = original.clone();
    bad.plan.rows[0].beneficiaries.push(Arm::ScheduleBroadcast);
    assert!(bad.audit().unwrap_err().contains("ordinary policy lookup"));

    let mut bad = original;
    bad.policy.rows.pop();
    assert!(
        bad.audit()
            .unwrap_err()
            .contains("complete root and arm matrix")
    );
}

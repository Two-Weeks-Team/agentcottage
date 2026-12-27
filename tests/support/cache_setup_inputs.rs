use agent_collaboration_baseline::*;

pub const UNIX: i64 = 1_899_993_600;
pub const OWNER: &str = "setup-owner";
pub const PUBLISHER: &str = "setup-publisher";
pub const RESEARCHER: &str = "setup-researcher";
pub const REVIEWER: &str = "setup-reviewer";
pub const DEVICE: &str = "setup-mac";
pub const PHYSICAL: &str = "setup-workspace";
pub const OWNER_GRANT: &str = "setup-owner-grant";
pub const RESEARCH_GRANT: &str = "setup-research-grant";
pub const REVIEW_GRANT: &str = "setup-review-grant";

pub fn caller(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

pub fn window(from: i64, until: i64) -> Window {
    Window {
        from: UNIX + from,
        until: UNIX + until,
    }
}

pub fn project() -> ProjectScope {
    ProjectScope {
        project_id: "setup-team".into(),
        room_id: "setup-investigation".into(),
        wiki: WikiScope {
            owner: PUBLISHER.into(),
            document: "setup-cache-observation".into(),
            case_id: "setup-first-cache-case".into(),
            purpose: "plan".into(),
        },
    }
}

pub fn case() -> CaseSpec {
    CaseSpec {
        scope: project().wiki,
        window: window(0, 600),
        target: "schedule.md".into(),
        max_source_age: 550,
    }
}

pub fn plan() -> CacheCandidatePlan {
    CacheCandidatePlan {
        registration: format!("setup-reg.1.1.{}", UNIX + 5),
        mac: DEVICE.into(),
        volume: "setup-sample-volume".into(),
        task: "setup-first-cache-task".into(),
        target: "schedule.md".into(),
        fingerprint: "setup-candidate".into(),
        event: "setup-proposal-event".into(),
        revision: 1,
        basis: "setup-original-observation".into(),
        seq: 40,
    }
}

pub fn observation() -> SourceObservation {
    SourceObservation {
        document: project().wiki.document,
        revision: 1,
        observed_at: UNIX + 8,
        effective: window(8, 600),
        body: r#"{"synthetic":true,"candidate":"setup-candidate","utc":"2030-03-17T16:00:08Z"}"#
            .into(),
    }
}

/// Pre-enrolled synthetic team and separately issued grant inputs; no investigation case exists yet.
pub fn enroll(db: &mut Ledger, issue_owner_grant: bool) -> [AppointmentAuthority; 2] {
    let owner = caller(OWNER);
    let publisher = caller(PUBLISHER);
    db.create_execution_budget(
        &owner,
        &ExecutionBudget {
            id: "setup-budget".into(),
            accountant: "fixture-bookkeeper".into(),
            limit: 1,
        },
    )
    .unwrap();
    for (id, principal) in [
        (OWNER_GRANT, OWNER),
        (RESEARCH_GRANT, RESEARCHER),
        (REVIEW_GRANT, REVIEWER),
    ] {
        if id == OWNER_GRANT && !issue_owner_grant {
            continue;
        }
        db.grant_wiki_access(
            &publisher,
            &WikiGrant {
                id: id.into(),
                principal: principal.into(),
                scope: project().wiki,
                operation: WikiOperation::Read,
                window: window(2, 600),
            },
        )
        .unwrap();
    }
    [
        ("researcher", RESEARCHER, "setup-research-appointment"),
        ("reviewer", REVIEWER, "setup-review-appointment"),
    ]
    .map(|(role, principal, id)| {
        db.create_role(
            &owner,
            &RoleSpec {
                id: role.into(),
                purpose: "plan".into(),
                target_id: "schedule.md".into(),
                device: DEVICE.into(),
                physical_id: PHYSICAL.into(),
                budget_id: "setup-budget".into(),
            },
        )
        .unwrap();
        db.appoint_team(
            &owner,
            &AppointmentSpec {
                id: id.into(),
                role_id: role.into(),
                principal: principal.into(),
                connector: "setup-test-link".into(),
                window: window(1, 600),
            },
            &VerifiedConnection::from_trusted_adapter(
                caller(principal),
                caller("setup-test-link"),
                DEVICE,
                UNIX + 600,
                &["read", "propose"],
            ),
            0,
            UNIX + 1,
        )
        .unwrap()
    })
}

use super::*;
use crate::{
    AppointmentSpec, CaseSpec, ExecutionBudget, MemoryKind, ProjectScope, RoleSpec,
    SourceObservation, VerifiedConnection, WikiGrant, WikiOperation, WikiScope, Window,
};
use std::cell::Cell;

const TEXT: &str = "Synthetic review attachment";

fn attached_turn(scope: &ConnectionScope) -> AcpTurns {
    AcpTurns {
        scope: scope.clone(),
        policy: ReadOnlySession {
            capabilities: CapabilitySet {
                provider: "codex".into(),
                version: "2.18.0".into(),
                read: true,
                tool_read: false,
                propose: true,
                cancel: false,
            },
            adapter: Some(Adapter::Codex),
            session_id: Some("synthetic".into()),
            reported_model: None,
            mode: Some("read-only".into()),
            attach: true,
            target: scope.path.join("schedule.md"),
            retired: false,
            granted: false,
            requests: HashSet::new(),
            calls: HashSet::new(),
        },
        turn: Turn::Running(json!(22)),
        reads: ReadMode::NeedsRegistration,
        prompts: HashSet::new(),
        pending: HashMap::new(),
        attached: Some(sha256(TEXT.as_bytes())),
    }
}

fn document_from_memory(read: impl FnOnce() -> std::io::Result<String>) -> Option<Value> {
    Some(json!({
        "type": "resource",
        "resource": {
            "uri": "file:///synthetic/attachment.md",
            "text": read().ok()?
        }
    }))
}

fn enroll_fixture(ledger: &mut Ledger, viewer: &FixtureCaller) -> i64 {
    let publisher = FixtureCaller::from_trusted_adapter("source");
    let connector = FixtureCaller::from_trusted_adapter("link");
    let window = Window { from: 1, until: 50 };
    let project = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: WikiScope {
            owner: "source".into(),
            document: "deadline".into(),
            case_id: "due-01".into(),
            purpose: "plan".into(),
        },
    };
    ledger
        .create_case(
            viewer,
            &CaseSpec {
                scope: project.wiki.clone(),
                window,
                target: "schedule.md".into(),
                max_source_age: 50,
            },
        )
        .unwrap();
    ledger
        .grant_wiki_access(
            &publisher,
            &WikiGrant {
                id: "g".into(),
                principal: "viewer".into(),
                scope: project.wiki.clone(),
                operation: WikiOperation::Read,
                window,
            },
        )
        .unwrap();
    ledger.bind_project_case(viewer, &project, 6).unwrap();
    let source = SourceObservation {
        document: "deadline".into(),
        revision: 1,
        observed_at: 7,
        effective: window,
        body: "2026-12-27".into(),
    };
    ledger.record_source(&publisher, &source).unwrap();
    ledger
        .share_project_source(&publisher, &project, MemoryKind::Shared, &source, 8)
        .unwrap();
    ledger
        .create_execution_budget(
            viewer,
            &ExecutionBudget {
                id: "period".into(),
                accountant: "accounts".into(),
                limit: 1,
            },
        )
        .unwrap();
    ledger
        .create_role(
            viewer,
            &RoleSpec {
                id: "researcher".into(),
                purpose: "plan".into(),
                target_id: "schedule.md".into(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                budget_id: "period".into(),
            },
        )
        .unwrap();
    let connection = VerifiedConnection::from_trusted_adapter(
        FixtureCaller::from_trusted_adapter("viewer"),
        connector,
        "mac-a",
        50,
        &["read", "propose"],
    );
    ledger
        .appoint_team(
            viewer,
            &AppointmentSpec {
                id: "assign-researcher".into(),
                role_id: "researcher".into(),
                principal: "viewer".into(),
                connector: "link".into(),
                window: Window {
                    from: 10,
                    until: 50,
                },
            },
            &connection,
            0,
            10,
        )
        .unwrap()
        .assignment_epoch()
        .unwrap()
}

#[test]
fn unchanged_attachment_continues_and_read_error_stops_registration() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().canonicalize().unwrap();
    let path = root.join("team.sqlite3");
    fs::write(root.join("schedule.md"), TEXT).unwrap();
    let mut ledger = Ledger::open(&path).unwrap();
    let viewer = FixtureCaller::from_trusted_adapter("viewer");
    let assignment_epoch = enroll_fixture(&mut ledger, &viewer);
    let binding = ConnectionScope {
        provider: "codex".into(),
        model: "synthetic".into(),
        path: root,
    };
    let scope = |work_id| ReviewScope {
        work_id,
        case_id: "due-01",
        viewer: &viewer,
        appointment: "assign-researcher",
        assignment_epoch,
        machine: "mac-a",
        physical_id: "workspace",
        grant_id: "g",
        generation: "a1",
        valid_until: 50,
    };
    let before = fs::read(&path).unwrap();
    let clock_called = Cell::new(false);
    let mut unreadable = attached_turn(&binding);
    let result = unreadable.register_review_with_document(
        &mut ledger,
        &scope("attachment-read-error"),
        &binding,
        || {
            clock_called.set(true);
            12
        },
        |_| {
            assert!(clock_called.get());
            document_from_memory(|| Err(std::io::Error::other("synthetic read error")))
        },
    );
    assert!(matches!(result, Err(Error::SourceChanged)), "{result:?}");
    assert!(matches!(unreadable.turn, Turn::Disconnected));
    assert!(!unreadable.capabilities().read);
    assert_eq!(fs::read(&path).unwrap(), before);
    assert!(!ledger.connection.table_exists(None, "acp_reviews").unwrap());
    assert!(
        ledger
            .resume_acp(&viewer, "due-01", "attachment-read-error", 12)
            .is_err()
    );
    assert!(
        unreadable
            .register_review(
                &mut ledger,
                &scope("attachment-read-error"),
                &binding,
                || 13
            )
            .is_err()
    );

    let mut unchanged = attached_turn(&binding);
    let result = unchanged.register_review_with_document(
        &mut ledger,
        &scope("attachment-unchanged"),
        &binding,
        || 13,
        |_| document_from_memory(|| Ok(TEXT.to_owned())),
    );
    assert_eq!(result.unwrap().as_deref(), Some("2026-12-27"));
    assert!(matches!(unchanged.turn, Turn::Running(_)));
    assert!(unchanged.capabilities().read);
    drop(ledger);
    let reopened = Ledger::open_existing(&path).unwrap();
    let resumed = reopened
        .resume_acp(&viewer, "due-01", "attachment-unchanged", 14)
        .unwrap();
    assert_eq!(resumed.first_event, None);
    assert_eq!(resumed.terminal, None);
    assert!(
        reopened
            .resume_acp(&viewer, "due-01", "attachment-read-error", 14)
            .is_err()
    );
}

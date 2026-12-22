use agent_collaboration_baseline::*;
use std::fs;

fn role(id: &str) -> RoleSpec {
    RoleSpec {
        id: id.into(),
        purpose: "deadline".into(),
        target_id: "schedule.md".into(),
        device: "mac-a".into(),
        physical_id: "workspace".into(),
        budget_id: "period".into(),
    }
}

#[test]
fn role_policy() {
    let matrix = [
        ("researcher", [true, true, false, false, false]),
        ("reviewer", [true, true, false, false, false]),
        ("executor", [false, false, true, false, false]),
        ("observer", [false, false, false, true, false]),
    ];
    let actions = ["read", "propose", "save", "readback", "approve"];
    for (id, expected) in matrix {
        let policy = RolePolicy::new(role(id)).expect("registered team role");
        assert_eq!(policy.spec(), &role(id));
        for (action, allowed) in actions.into_iter().zip(expected) {
            assert_eq!(policy.permits(action), allowed, "{id}/{action}");
        }
        for action in ["shell", "", "Save", "approve ", "save/other"] {
            assert!(!policy.permits(action));
        }
    }
    assert!(RolePolicy::new(role("administrator")).is_none());

    let fixture: serde_json::Value =
        serde_json::from_slice(&fs::read("fixtures/roles-v1.json").unwrap()).unwrap();
    assert_eq!(fixture["actions"], serde_json::json!(actions));
    assert_eq!(fixture["roles"].as_object().unwrap().len(), matrix.len());
    for (id, expected) in matrix {
        assert_eq!(fixture["roles"][id], serde_json::json!(expected));
    }
}

fn actor(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn setup(path: &std::path::Path, limit: i64) -> Ledger {
    let ledger = Ledger::open(path).unwrap();
    let owner = actor("owner");
    ledger
        .create_execution_budget(
            &owner,
            &ExecutionBudget {
                id: "period".into(),
                accountant: "accounts".into(),
                limit,
            },
        )
        .unwrap();
    for id in ["researcher", "reviewer", "executor", "observer"] {
        ledger.create_role(&owner, &role(id)).unwrap();
    }
    ledger
}

fn request(id: &str, role: &str, principal: &str) -> AppointmentSpec {
    AppointmentSpec {
        id: id.into(),
        role_id: role.into(),
        principal: principal.into(),
        connector: "link".into(),
        window: Window {
            from: 10,
            until: 50,
        },
    }
}

fn connection(principal: &str) -> VerifiedConnection {
    VerifiedConnection::from_trusted_adapter(
        actor(principal),
        actor("link"),
        "mac-a",
        50,
        &["read", "propose", "save", "readback"],
    )
}

fn counts(path: &std::path::Path) -> [i64; 4] {
    use rusqlite::{Connection, OpenFlags};
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    db.query_row(
        "SELECT (SELECT COUNT(*) FROM appointments),
        (SELECT COUNT(*) FROM claims), (SELECT COUNT(*) FROM execution_outbox),
        (SELECT COUNT(*) FROM cost_receipts)",
        [],
        |r| Ok([r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?]),
    )
    .unwrap()
}

#[test]
fn assignment_eligibility() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("eligibility.sqlite3");
    let mut ledger = setup(&path, 4);
    let owner = actor("owner");
    let req = request("a", "executor", "worker");
    let assign = |ledger: &mut Ledger, device, until, capabilities: &[&str], units| {
        let verified = VerifiedConnection::from_trusted_adapter(
            actor("worker"),
            actor("link"),
            device,
            until,
            capabilities,
        );
        ledger.appoint_team(&owner, &req, &verified, units, 10)
    };
    assert!(matches!(
        assign(&mut ledger, "mac-a", 10, &["save"], 1),
        Err(AssignmentError::ConnectionExpired)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-b", 50, &["save"], 1),
        Err(AssignmentError::WrongDevice)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 50, &["save"], 5),
        Err(AssignmentError::Ledger(Error::BudgetExceeded))
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 49, &["save"], 1),
        Err(AssignmentError::ConnectionExpired)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 50, &["read"], 1),
        Err(AssignmentError::MissingCapability)
    ));
    assert!(matches!(
        assign(&mut ledger, "mac-a", 50, &["save"], -1),
        Err(AssignmentError::InvalidCost)
    ));
    assert!(matches!(
        ledger.appoint_team(&owner, &req, &connection("other"), 1, 10),
        Err(AssignmentError::IdentityMismatch)
    ));
    let wrong_connector = VerifiedConnection::from_trusted_adapter(
        actor("worker"),
        actor("other"),
        "mac-a",
        50,
        &["save"],
    );
    assert!(matches!(
        ledger.appoint_team(&owner, &req, &wrong_connector, 1, 10),
        Err(AssignmentError::IdentityMismatch)
    ));
    assert!(ledger.appoint(&owner, &req, 10).is_err());
    assert_eq!(counts(&path), [0; 4]);
    let accepted = assign(&mut ledger, "mac-a", 50, &["save"], 4).unwrap();
    assert_eq!(
        ledger.appointment_status(&owner, "a").unwrap().authority,
        accepted
    );
    assert_eq!(counts(&path), [1, 0, 0, 0]);
}

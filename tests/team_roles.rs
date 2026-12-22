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

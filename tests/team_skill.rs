#![cfg(unix)]
use agent_collaboration_baseline::{team_bridge::TeamExtensions, *};
const CHECKLIST: &[u8] = include_bytes!("../fixtures/skill-checklist-v1.json");
fn actor(name: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(name)
}
fn destination(name: &str) -> Destination {
    Destination {
        device: "mac".into(),
        profile: name.into(),
    }
}

fn setup(path: &std::path::Path) -> (Ledger, SkillPlan) {
    let owner = actor("owner");
    let mut db = Ledger::open(path).unwrap();
    db.create_execution_budget(
        &owner,
        &ExecutionBudget {
            id: "budget".into(),
            accountant: "accounts".into(),
            limit: 0,
        },
    )
    .unwrap();
    db.create_role(
        &owner,
        &RoleSpec {
            id: "reviewer".into(),
            purpose: "release".into(),
            target_id: "notes".into(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            budget_id: "budget".into(),
        },
    )
    .unwrap();
    let window = Window {
        from: 1,
        until: 100,
    };
    let assignment = db
        .appoint_team(
            &owner,
            &AppointmentSpec {
                id: "review".into(),
                role_id: "reviewer".into(),
                principal: "A".into(),
                connector: "link".into(),
                window,
            },
            &VerifiedConnection::from_trusted_adapter(
                actor("A"),
                actor("link"),
                "mac",
                100,
                &["read", "propose"],
            ),
            0,
            1,
        )
        .unwrap();
    for profile in ["A", "B"] {
        let destination = destination(profile);
        let bytes = format!("existing-{profile}");
        let artifact = ArtifactSpec {
            item: format!("notes-{profile}"),
            version: 3,
            digest: sha256(bytes.as_bytes()),
            destination: destination.clone(),
        };
        db.set_artifact_epoch(&destination, 1).unwrap();
        db.prepare_artifact(&artifact, bytes.as_bytes()).unwrap();
        db.approve_artifact(&Approval {
            id: profile.into(),
            artifact: artifact.clone(),
            window,
            epoch: 1,
        })
        .unwrap();
        db.apply_artifact(profile, &artifact, bytes.as_bytes(), 2)
            .unwrap();
    }
    (
        db,
        SkillPlan {
            id: "first".into(),
            assignment,
            destination: destination("A"),
            digest: sha256(CHECKLIST),
            version: 1,
            expires_at: 30,
            added_permissions: vec![],
        },
    )
}
fn profiles(db: &Ledger, now: i64) -> [[u8; 32]; 2] {
    ["A", "B"].map(|name| {
        let dest = destination(name);
        let notes = db
            .installed_payload(&format!("notes-{name}"), 3, &dest)
            .unwrap()
            .unwrap();
        let checklist = db.read_skill(&actor(name), &dest, now).unwrap();
        sha256(&serde_json::to_vec(&(notes, checklist)).unwrap())
    })
}

#[test]
fn skill_boundary() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("db");
    let (mut db, plan) = setup(&path);
    let names = ["import_skill"];
    let caps = TeamExtensions::from_trusted_adapter(&names, &names);
    let disabled = TeamExtensions::from_trusted_adapter(&[], &names);
    let owner = actor("owner");
    let a = actor("A");
    let b = actor("B");
    let original = profiles(&db, 3);
    let spec: serde_json::Value = serde_json::from_slice(CHECKLIST).unwrap();
    assert_eq!(spec["role"], "reviewer");
    assert_eq!(spec["version"], 1);
    assert_eq!(spec["permissions"], serde_json::json!([]));
    assert_eq!(spec.as_object().unwrap().len(), 5);
    let changed = br#"{"version":1,"instructions":["unreviewed"]}"#;
    let mut forged = plan.clone();
    forged.digest = sha256(changed);
    assert!(matches!(
        db.preview_skill(&caps, &owner, &forged, changed, 4),
        Err(Error::DigestMismatch)
    ));
    assert!(
        db.preview_skill(&disabled, &owner, &plan, CHECKLIST, 4)
            .is_err()
    );
    assert!(db.approve_skill(&caps, &owner, &plan, 4).is_err());
    assert_eq!(
        db.preview_skill(&caps, &owner, &plan, CHECKLIST, 5)
            .unwrap(),
        CHECKLIST
    );
    assert!(db.approve_skill(&caps, &a, &plan, 6).is_err());
    assert!(db.import_skill(&caps, &a, &plan, CHECKLIST, 6).is_err());
    db.approve_skill(&caps, &owner, &plan, 7).unwrap();
    assert!(db.import_skill(&caps, &a, &plan, CHECKLIST, 6).is_err());
    assert!(db.import_skill(&caps, &a, &plan, changed, 8).is_err());
    assert!(db.import_skill(&disabled, &a, &plan, CHECKLIST, 8).is_err());
    assert!(db.import_skill(&caps, &b, &plan, CHECKLIST, 8).is_err());
    for field in [
        "profile",
        "device",
        "version",
        "expiry",
        "epoch",
        "permissions",
        "digest",
    ] {
        let mut other = plan.clone();
        match field {
            "profile" => other.destination = destination("B"),
            "device" => other.destination.device = "other".into(),
            "version" => other.version = 2,
            "expiry" => other.expires_at += 1,
            "epoch" => other.assignment.epoch += 1,
            "permissions" => other.added_permissions.push("execute".into()),
            _ => other.digest = sha256(changed),
        }
        assert!(
            db.import_skill(&caps, &a, &other, CHECKLIST, 8).is_err(),
            "{field}"
        );
    }
    assert_eq!(profiles(&db, 8), original);
    let receipt = db.import_skill(&caps, &a, &plan, CHECKLIST, 9).unwrap();
    assert_eq!(receipt.imported_at, 9);
    assert_eq!(receipt.plan, plan);
    drop(db);
    let mut db = Ledger::open_existing(&path).unwrap();
    assert_eq!(
        db.import_skill(&caps, &a, &plan, CHECKLIST, 10).unwrap(),
        receipt
    );
    assert!(db.read_skill(&b, &destination("A"), 10).is_err());
    assert_eq!(
        db.read_skill(&a, &destination("A"), 10).unwrap(),
        Some(CHECKLIST)
    );
    let installed = profiles(&db, 10);
    assert_ne!(installed[0], original[0]);
    assert_eq!(installed[1], original[1]);
    let mut other = plan.clone();
    other.id = "second".into();
    db.preview_skill(&caps, &owner, &other, CHECKLIST, 11)
        .unwrap();
    db.approve_skill(&caps, &owner, &other, 12).unwrap();
    assert!(db.import_skill(&caps, &a, &other, CHECKLIST, 13).is_err());
    assert!(db.cancel_skill(&b, &plan, 14).is_err());
    assert_eq!(profiles(&db, 14), installed);
    db.cancel_skill(&owner, &plan, 15).unwrap();
    db.cancel_skill(&owner, &other, 15).unwrap();
    for revoked in [&plan, &other] {
        assert!(db.import_skill(&caps, &a, revoked, CHECKLIST, 16).is_err());
        assert!(db.approve_skill(&caps, &owner, revoked, 16).is_err());
    }
    assert_eq!(profiles(&db, 16), original);
    other.id = "expired".into();
    db.preview_skill(&caps, &owner, &other, CHECKLIST, 17)
        .unwrap();
    db.approve_skill(&caps, &owner, &other, 18).unwrap();
    assert!(db.import_skill(&caps, &a, &other, CHECKLIST, 30).is_err());
    assert_eq!(profiles(&db, 30), original);
    assert_eq!(db.artifact_effect_count().unwrap(), 2);
}

#[test]
fn cutoff_hides_overlay_without_preventing_owner_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, plan) = setup(&dir.path().join("ledger"));
    let names = ["import_skill"];
    let caps = TeamExtensions::from_trusted_adapter(&names, &names);
    let owner = actor("owner");
    let before = profiles(&db, 3);
    db.preview_skill(&caps, &owner, &plan, CHECKLIST, 4)
        .unwrap();
    db.approve_skill(&caps, &owner, &plan, 5).unwrap();
    db.import_skill(&caps, &actor("A"), &plan, CHECKLIST, 6)
        .unwrap();
    db.fence_appointment(&owner, "review", AppointmentFence::Offboard, 7)
        .unwrap();
    assert_eq!(profiles(&db, 8), before);
    assert!(
        db.import_skill(&caps, &actor("A"), &plan, CHECKLIST, 8)
            .is_err()
    );
    db.cancel_skill(&owner, &plan, 31).unwrap();
    assert_eq!(profiles(&db, 32), before);
}

#[test]
fn other_role_cannot_preview_and_installed_content_expires() {
    let dir = tempfile::tempdir().unwrap();
    let (mut db, mut plan) = setup(&dir.path().join("ledger"));
    let names = ["import_skill"];
    let caps = TeamExtensions::from_trusted_adapter(&names, &names);
    let owner = actor("owner");
    let before = profiles(&db, 3);
    db.create_role(
        &owner,
        &RoleSpec {
            id: "researcher".into(),
            purpose: "release".into(),
            target_id: "notes".into(),
            device: "mac".into(),
            physical_id: "workspace".into(),
            budget_id: "budget".into(),
        },
    )
    .unwrap();
    let researcher = db
        .appoint_team(
            &owner,
            &AppointmentSpec {
                id: "research".into(),
                role_id: "researcher".into(),
                principal: "A".into(),
                connector: "link".into(),
                window: Window {
                    from: 1,
                    until: 100,
                },
            },
            &VerifiedConnection::from_trusted_adapter(
                actor("A"),
                actor("link"),
                "mac",
                100,
                &["read", "propose"],
            ),
            0,
            4,
        )
        .unwrap();
    let other = SkillPlan {
        assignment: researcher,
        ..plan.clone()
    };
    assert!(matches!(
        db.preview_skill(&caps, &owner, &other, CHECKLIST, 5),
        Err(Error::AppointmentScopeMismatch)
    ));
    plan.expires_at = 10;
    db.preview_skill(&caps, &owner, &plan, CHECKLIST, 6)
        .unwrap();
    db.approve_skill(&caps, &owner, &plan, 7).unwrap();
    db.import_skill(&caps, &actor("A"), &plan, CHECKLIST, 8)
        .unwrap();
    assert_ne!(profiles(&db, 9)[0], before[0]);
    assert_eq!(profiles(&db, 10), before);
    assert!(
        db.import_skill(&caps, &actor("A"), &plan, CHECKLIST, 10)
            .is_err()
    );
}

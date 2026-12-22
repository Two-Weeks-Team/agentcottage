use agent_collaboration_baseline::*;

const TERM: Window = Window {
    from: 1,
    until: 100,
};
fn actor(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}

fn observation(revision: i64, date: &str, observed_at: i64) -> SourceObservation {
    SourceObservation {
        document: "deadline".into(),
        revision,
        observed_at,
        effective: TERM,
        body: date.into(),
    }
}

fn scope(id: &str, purpose: &str) -> WikiScope {
    WikiScope {
        owner: "source".into(),
        document: "deadline".into(),
        case_id: id.into(),
        purpose: purpose.into(),
    }
}

fn grant(db: &Ledger, wiki: &WikiScope, id: &str, until: i64) {
    db.grant_wiki_access(
        &actor("source"),
        &WikiGrant {
            id: id.into(),
            principal: "viewer".into(),
            scope: wiki.clone(),
            operation: WikiOperation::Read,
            window: Window { until, ..TERM },
        },
    )
    .unwrap();
}

fn setup(db: &Ledger, wiki: &WikiScope, until: i64) {
    db.create_case(
        &actor("viewer"),
        &CaseSpec {
            scope: wiki.clone(),
            target: "schedule.md".into(),
            window: TERM,
            max_source_age: 50,
        },
    )
    .unwrap();
    grant(db, wiki, &wiki.case_id, until);
}

#[test]
fn scope_memory() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().canonicalize().unwrap().join("ledger");
    let mut db = Ledger::open(&path).unwrap();
    let cases = [
        ("shared", "team", "design", "plan", 80),
        ("other-room", "team", "ops", "plan", 80),
        ("other-project", "other", "design", "plan", 80),
        ("other-purpose", "team", "design", "billing", 80),
        ("private", "team", "design", "plan", 80),
        ("proposal", "team", "design", "plan", 80),
        ("expired", "team", "design", "plan", 15),
    ];
    let event = observation(1, "2026-12-22", 10);
    for (case, project, room, purpose, until) in cases {
        let location = ProjectScope {
            project_id: project.into(),
            room_id: room.into(),
            wiki: scope(case, purpose),
        };
        setup(&db, &location.wiki, until);
        db.bind_project_case(&actor("viewer"), &location, 9)
            .unwrap();
        let kind = match case {
            "private" => MemoryKind::Personal,
            "proposal" => MemoryKind::Proposal,
            _ => MemoryKind::Shared,
        };
        let result = db.share_project_source(&actor("source"), &location, kind, &event, 11);
        if kind == MemoryKind::Shared {
            result.unwrap()
        } else {
            assert!(matches!(result, Err(Error::WikiDenied)))
        }
    }
    drop(db);
    let db = Ledger::open_existing(&path).unwrap();
    let read = |user: &str, now| {
        db.project_memory(&actor(user), "team", "design", "plan", now)
            .unwrap()
    };
    let refs = read("viewer", 15);
    let visible: Vec<_> = refs.iter().map(|e| e.case_id.as_str()).collect();
    assert_eq!(visible, ["shared"]);
    assert_eq!(refs[0].expires_at, 61);
    assert_eq!(refs[0].digest, sha256(b"2026-12-22"));
    assert_eq!(refs[0].source_id, "deadline");
    assert_eq!(refs[0].revision, 1);
    assert!(read("viewer", 61).is_empty());
    assert!(read("other", 15).is_empty());
    assert!(read("viewer", 10).is_empty());
    assert_eq!(read("viewer", 14).len(), 2);
    assert_eq!(
        db.project_memory(&actor("viewer"), "team", "ops", "plan", 15)
            .unwrap()[0]
            .case_id,
        "other-room"
    );
    db.revoke_wiki_access_at(&actor("source"), "shared", 16)
        .unwrap();
    grant(&db, &scope("shared", "plan"), "replacement", 99);
    assert!(read("viewer", 17).is_empty());
}

#[test]
fn only_authenticated_parties_can_publish_to_the_bound_room() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Ledger::open(dir.path().join("ledger")).unwrap();
    let mut location = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: scope("case", "plan"),
    };
    setup(&db, &location.wiki, 50);
    assert!(db.bind_project_case(&actor("other"), &location, 2).is_err());
    db.bind_project_case(&actor("viewer"), &location, 2)
        .unwrap();
    let obs = observation(1, "private sample", 3);
    assert!(
        db.share_project_source(&actor("other"), &location, MemoryKind::Shared, &obs, 4)
            .is_err()
    );
    assert!(
        db.share_project_source(&actor("source"), &location, MemoryKind::Shared, &obs, 2)
            .is_err()
    );
    location.room_id = "other".into();
    assert!(
        db.bind_project_case(&actor("viewer"), &location, 4)
            .is_err()
    );
    assert!(
        db.share_project_source(&actor("source"), &location, MemoryKind::Shared, &obs, 4)
            .is_err()
    );
    assert!(
        db.project_memory(&actor("viewer"), "team", "design", "plan", 4)
            .unwrap()
            .is_empty()
    );
}

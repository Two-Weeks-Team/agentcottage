use super::*;
use std::path::Path;

fn source_context() -> Value {
    let roster = json!({"actors":[["worker",31],["audit",32]],"cases":[["due-01",17]]});
    json!({
        "registration":{
            "id":"catalog-registration","owner":"viewer","reader_device":"phone",
            "source_device":"mac-a","physical_id":"workspace","window":{"from":20,"until":100},
            "generation":1,"roster":roster
        },
        "current":roster,
        "consent":{"registration_id":"catalog-registration","window":{"from":24,"until":100}}
    })
}

fn recorded_document() -> Client {
    let c = published();
    let (request, mut frame) = readback_frame(&c, true);
    frame["observer"]["measurement"] = json!({
        "device_id":"mac-a","measured_at":"2030-01-01T00:00:01Z","retain_until":90
    });
    assert_eq!(send(&c, &request, &frame)["status"], "verified");
    assert_eq!(c.count("document_readback_events"), 1);
    c
}

fn phone(c: &Client) -> Value {
    let mut session = c.session.clone();
    session["device_id"] = json!("phone");
    session["session_id"] = json!("catalog-host");
    session
}

fn query(dir: &Path, session: &Value, requests: &[(i64, &Value, Option<u64>)]) -> Vec<Value> {
    let expected = json!({"protocol":"cottage.document-readback.v1"});
    let frames: Vec<_> = requests
        .iter()
        .enumerate()
        .map(|(index, (now, context, accepted))| {
            json!({
                "sequence":index + 1, "session_id":session["session_id"], "expected":expected,
                "now":now,"context":context,"accepted_reply":accepted,
            })
        })
        .collect();
    run_at(dir, session, &frames, &vec![expected; frames.len()])
}

#[test]
fn local_catalog_hides_history_after_independent_observer_is_offboarded() {
    let c = recorded_document();
    let phone = phone(&c);
    let context = source_context();
    let output = query(
        c.dir.path(),
        &phone,
        &[(25, &context, None), (25, &context, Some(1))],
    );
    assert_eq!(output[0]["status"], "full");
    assert_eq!(output[1]["status"], "delta");
    assert_eq!(output[1]["events"], json!([]));
    let full = output[0].clone();

    let Client { dir, db, session } = c;
    drop(db);
    let path = dir.path().canonicalize().unwrap().join("team.sqlite3");
    let mut db = Ledger::open_existing(&path).unwrap();
    // These synthetic adapter descriptions have the same display label.
    // Only the verified principal and approved number travel in FD 3.
    let entries = |model| {
        [
            ("worker", 31, "Same label", model),
            ("audit", 32, "Same label", model),
        ]
    };
    let before = entries("first-model");
    let after = entries("replacement-model");
    assert_eq!(before[0].2, before[1].2);
    assert_ne!(before[0].3, after[0].3);
    let mut reopened = context.clone();
    reopened["current"]["actors"] = json!(
        after
            .iter()
            .rev()
            .map(|(key, id, ..)| (key, id))
            .collect::<Vec<_>>()
    );
    let bytes = fs::read(&path).unwrap();
    assert_eq!(
        query(dir.path(), &phone, &[(25, &reopened, None)]),
        std::slice::from_ref(&full)
    );
    assert_eq!(full["events"][0]["executor_id"], "actor-31");
    assert_eq!(full["events"][0]["observer_id"], "actor-32");
    assert_eq!(fs::read(&path).unwrap(), bytes);

    let owner = caller("viewer");
    let cutoff = db
        .fence_appointment(&owner, "assign-observer", AppointmentFence::Offboard, 26)
        .unwrap();
    let offline = json!({"status":"unavailable"});
    let stored = fs::read(&path).unwrap();
    let after_offboard = query(dir.path(), &phone, &[(26, &reopened, None)]);
    println!(
        "unchanged FD3 roster after observer offboarding: {}",
        after_offboard[0]["status"]
    );
    assert_eq!(
        after_offboard,
        std::slice::from_ref(&offline),
        "cached claims on FD3 must not keep a former observer visible"
    );
    assert_eq!(
        query(dir.path(), &phone, &[(90, &reopened, None)]),
        std::slice::from_ref(&offline),
        "a retired observer cannot keep the all-expired watermark visible"
    );
    assert_eq!(fs::read(&path).unwrap(), stored);

    // Same display label, different verified principal and appointment.
    let replacement = ("audit-successor", "Same label");
    assert_eq!(replacement.1, before[1].2);
    let replacement_authority = db
        .appoint_team(
            &owner,
            &AppointmentSpec {
                id: "new-catalog-observer".into(),
                role_id: "observer".into(),
                principal: replacement.0.into(),
                connector: "link".into(),
                window: Window {
                    from: 27,
                    until: 100,
                },
            },
            &VerifiedConnection::from_trusted_adapter(
                caller(replacement.0),
                caller("link"),
                "mac-a",
                100,
                &["readback"],
            ),
            0,
            27,
        )
        .unwrap();
    assert_eq!(replacement_authority.epoch, cutoff.epoch);
    assert_eq!(
        query(dir.path(), &phone, &[(28, &reopened, None)]),
        std::slice::from_ref(&offline)
    );
    let mut inherited = reopened;
    inherited["current"]["actors"] = json!([["worker", 31], [replacement.0, 32]]);
    assert_eq!(
        query(dir.path(), &phone, &[(28, &inherited, None)]),
        [offline]
    );
    let c = Client { dir, db, session };
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(c.count("document_readback_events"), 1);
    println!(
        "same principal survives model-label change; same label cannot transfer the former observer's public ID"
    );
}

#[test]
fn local_catalog_hides_history_after_executor_is_fenced() {
    let mut c = recorded_document();
    let phone = phone(&c);
    let context = source_context();
    assert_eq!(
        query(c.dir.path(), &phone, &[(25, &context, None)])[0]["status"],
        "full"
    );
    let owner = caller("viewer");
    let scope = DocumentReadbackScope {
        registration_id: "catalog-registration",
        reader_device: "phone",
        source_device: "mac-a",
    };
    let consent = DocumentReadbackConsent::from_trusted_adapter(
        &owner,
        scope,
        Window {
            from: 24,
            until: 100,
        },
    );
    let public_id = |number| std::num::NonZeroU64::new(number).unwrap();
    let actors = [("worker", public_id(31)), ("audit", public_id(32))];
    let cases = [("due-01", public_id(17))];
    let binding = DocumentReadbackHostRosterBinding::from_trusted_registration(
        &owner,
        scope,
        public_id(1),
        &actors,
        &cases,
    )
    .unwrap();
    let roster =
        DocumentReadbackHostRoster::from_trusted_adapter(&owner, scope, binding, &actors, &cases)
            .unwrap();
    let first = c.db.document_readback_host_response(
        &owner,
        scope,
        Some(&consent),
        Some(&roster),
        None,
        25,
    );
    let cursor = first.resume_cursor().unwrap();
    c.db.fence_appointment(
        &caller("viewer"),
        "assign-executor",
        AppointmentFence::Suspend,
        26,
    )
    .unwrap();
    let result = query(c.dir.path(), &phone, &[(26, &context, None)]);
    println!(
        "unchanged FD3 roster after writer suspension: {}",
        result[0]["status"]
    );
    assert_eq!(result, [json!({"status":"unavailable"})]);
    let delta = c.db.document_readback_host_response(
        &owner,
        scope,
        Some(&consent),
        Some(&roster),
        Some(cursor),
        26,
    );
    assert!(matches!(delta, DocumentReadbackHostResponse::Unavailable));
    // The original execution and observation remain on the owner audit path.
    assert!(
        c.db.document_readback(&owner, scope, Some(&consent), "team:op-1", 26)
            .unwrap()
            .is_some()
    );
    assert_eq!(c.count("effect_receipts"), 1);
}

#[test]
fn local_catalog_preserves_registration_consent_case_and_source_boundaries() {
    let mut c = recorded_document();
    let phone = phone(&c);
    let context = source_context();
    let dir = c.dir.path();
    let mut expired = context.clone();
    expired["consent"]["window"]["until"] = json!(26);
    let mut wrong_case = context.clone();
    wrong_case["current"]["cases"] = json!([["replacement-case", 17]]);
    let mut registration = context.clone();
    registration["registration"]["id"] = json!("catalog-new-registration");
    registration["registration"]["generation"] = json!(2);
    registration["registration"]["window"]["from"] = json!(26);
    let mut reauthorized = registration.clone();
    reauthorized["consent"]["registration_id"] = json!("catalog-new-registration");
    reauthorized["consent"]["window"]["from"] = json!(26);
    let offline = json!({"status":"unavailable"});
    let entries = query(
        dir,
        &phone,
        &[
            (25, &context, None),
            (26, &expired, Some(1)),
            (26, &wrong_case, None),
            (26, &registration, None),
            (26, &reauthorized, None),
        ],
    );
    assert_eq!(entries[0]["status"], "full");
    assert!(entries[1..].iter().all(|row| *row == offline));
    let old_project = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: WikiScope {
            owner: "source".into(),
            document: "deadline".into(),
            case_id: "due-01".into(),
            purpose: "plan".into(),
        },
    };
    c.db.forget_project_memory(&caller("source"), &old_project, 27)
        .unwrap();
    assert_eq!(
        query(c.dir.path(), &phone, &[(28, &context, None)]),
        [offline]
    );
    assert_eq!(c.count("document_readback_events"), 1);
    println!(
        "expired consent, changed case, renewed registration and removed source expose no old history"
    );
}

#[test]
fn local_catalog_accepts_only_the_bound_replacement_observer_and_new_alias() {
    let mut c = published();
    let owner = caller("viewer");
    c.db.fence_appointment(&owner, "assign-observer", AppointmentFence::Offboard, 24)
        .unwrap();
    let successor =
        c.db.appoint_team(
            &owner,
            &AppointmentSpec {
                id: "catalog-replacement".into(),
                role_id: "observer".into(),
                principal: "audit-new".into(),
                connector: "link".into(),
                window: Window {
                    from: 25,
                    until: 100,
                },
            },
            &VerifiedConnection::from_trusted_adapter(
                caller("audit-new"),
                caller("link"),
                "mac-a",
                100,
                &["readback"],
            ),
            0,
            25,
        )
        .unwrap();
    let (request, mut frame) = readback_frame(&c, true);
    frame["now"] = json!(26);
    frame["utc"] = json!("2026-12-22T00:00:13Z");
    frame["observer"]["actor_id"] = json!("audit-new");
    frame["observer"]["session_id"] = json!("new-independent-reader");
    frame["observer"]["appointment_id"] = json!(successor.appointment_id);
    frame["observer"]["assignment_epoch"] = json!(successor.assignment_epoch().unwrap());
    frame["observer"]["measurement"] = json!({
        "device_id":"mac-a","measured_at":"2030-01-01T00:00:02Z","retain_until":90
    });
    assert_eq!(send(&c, &request, &frame)["status"], "denied");
    c.db.authorize_execution_readback(&owner, "team:op-1", &successor, 26)
        .unwrap();
    assert_eq!(send(&c, &request, &frame)["status"], "verified");
    let mut registration = source_context();
    let stale = registration.clone();
    let roster = json!({"actors":[["worker",31],["audit-new",33]],"cases":[["due-01",17]]});
    registration["registration"]["id"] = json!("catalog-replacement-registration");
    registration["registration"]["generation"] = json!(2);
    registration["registration"]["window"]["from"] = json!(25);
    registration["registration"]["roster"] = roster.clone();
    registration["current"] = roster;
    registration["consent"]["registration_id"] = json!("catalog-replacement-registration");
    registration["consent"]["window"]["from"] = json!(26);
    let responses = query(
        c.dir.path(),
        &phone(&c),
        &[(27, &stale, None), (27, &registration, None)],
    );
    assert_eq!(responses[0], json!({"status":"unavailable"}));
    assert_eq!(responses[1]["status"], "full");
    assert_eq!(responses[1]["events"][0]["observer_id"], "actor-33");
    assert_eq!(responses[1]["events"][0]["executor_id"], "actor-31");
    assert_eq!(responses[1]["events"].as_array().unwrap().len(), 1);
    let current_writer =
        c.db.appointment_status(&owner, "assign-executor")
            .unwrap()
            .authority;
    let evidence = with_assignments(
        registration,
        json!([
            {"actor":"worker","appointment":current_writer,"alias":71},
            {"actor":"audit-new","appointment":successor,"alias":73},
        ]),
    );
    let result = query(c.dir.path(), &phone(&c), &[(27, &evidence, None)]);
    assert_eq!(
        result[0]["agents"][1],
        json!({
            "agent_id":"actor-33","assignment_id":"assignment-73","roles":["observer"],
            "evidence":[{"stream":"document","device_id":"mac-a","seq":1}]
        })
    );
    println!("agent document-replaced {}", result[0]);
}

fn with_assignments(mut context: Value, assignments: Value) -> Value {
    context["registration"]["roster"]["assignments"] = assignments.clone();
    context["current"]["assignments"] = assignments;
    context
}

#[test]
fn document_agent_evidence_uses_the_receipts_exact_current_parties() {
    let mut c = recorded_document();
    let session = phone(&c);
    let owner = caller("viewer");
    let writer =
        c.db.appointment_status(&owner, "assign-executor")
            .unwrap()
            .authority;
    let observer =
        c.db.appointment_status(&owner, "assign-observer")
            .unwrap()
            .authority;
    let ordinary = source_context();
    let ctx = with_assignments(
        ordinary.clone(),
        json!([
            {"actor":"worker","appointment":writer,"alias":71},
            {"actor":"audit","appointment":observer,"alias":72},
        ]),
    );
    let path = c.dir.path().join("team.sqlite3");
    let before = fs::read(&path).unwrap();
    let outputs = query(
        c.dir.path(),
        &session,
        &[(25, &ctx, None), (25, &ctx, Some(1)), (25, &ordinary, None)],
    );
    assert_eq!(
        outputs[0]["agents"],
        json!([
            {"agent_id":"actor-31","assignment_id":"assignment-71","roles":["executor"],"evidence":[
                {"stream":"document","device_id":"mac-a","seq":1}]},
            {"agent_id":"actor-32","assignment_id":"assignment-72","roles":["observer"],"evidence":[
                {"stream":"document","device_id":"mac-a","seq":1}]},
        ])
    );
    assert_eq!(outputs[1]["agents"], outputs[0]["agents"]);
    assert_eq!(outputs[1]["events"], json!([]));
    assert_eq!(outputs[2]["events"], outputs[0]["events"]);
    assert!(outputs[2].get("agents").is_none());
    assert!(!outputs[0].to_string().contains("assign-observer"));

    let mut unbound = ctx.clone();
    unbound["registration"]["roster"]["assignments"][1]["appointment"]["epoch"] =
        json!(observer.epoch + 1);
    unbound["current"]["assignments"] = unbound["registration"]["roster"]["assignments"].clone();
    let missing = query(c.dir.path(), &session, &[(25, &unbound, None)]);
    assert_eq!(missing[0]["events"], outputs[0]["events"]);
    assert_eq!(missing[0]["agents"].as_array().unwrap().len(), 1);
    let expired = query(c.dir.path(), &session, &[(90, &ctx, None)]);
    assert_eq!(expired[0]["retained_after"], 1);
    assert_eq!(expired[0]["events"], json!([]));
    assert_eq!(expired[0]["agents"], json!([]));
    assert_eq!(fs::read(&path).unwrap(), before);

    c.db.forget_project_memory(
        &caller("source"),
        &ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki: WikiScope {
                owner: "source".into(),
                document: "deadline".into(),
                case_id: "due-01".into(),
                purpose: "plan".into(),
            },
        },
        91,
    )
    .unwrap();
    let withdrawn = fs::read(&path).unwrap();
    assert_eq!(
        query(c.dir.path(), &session, &[(91, &ctx, None)]),
        [json!({"status":"unavailable"})]
    );
    assert_eq!(fs::read(&path).unwrap(), withdrawn);
    assert_eq!(c.count("effect_receipts"), 1);
    assert_eq!(c.count("document_readback_events"), 1);
    println!("agent document {}", outputs[0]);
    println!("agent document-retired {}", expired[0]);
}

#[test]
fn ledger_roster_document_projects_only_current_registered_receipt_parties() {
    let mut c = recorded_document();
    let phone = phone(&c);
    let owner = caller("viewer");
    let writer =
        c.db.appointment_status(&owner, "assign-executor")
            .unwrap()
            .authority;
    let observer =
        c.db.appointment_status(&owner, "assign-observer")
            .unwrap()
            .authority;
    let mut registered = with_assignments(
        source_context(),
        json!([
            {"actor":"worker","appointment":writer,"alias":71},
            {"actor":"audit","appointment":observer,"alias":72},
        ]),
    );
    registered.as_object_mut().unwrap().remove("current");
    registered["consent"]["window"]["from"] = json!(23);
    let path = c.dir.path().join("team.sqlite3");
    let original = fs::read(&path).unwrap();

    let replies = query(
        c.dir.path(),
        &phone,
        &[(25, &registered, None), (25, &registered, Some(1))],
    );
    assert_eq!(
        replies.len(),
        2,
        "document roster request returned {replies:?}"
    );
    let full = &replies[0];
    assert_eq!(full["status"], "full");
    assert_eq!(full["agents"].as_array().unwrap().len(), 2);
    assert_eq!(full["events"][0]["measured_at"], "2030-01-01T00:00:01Z");
    assert_eq!(replies[1]["status"], "delta");
    assert_eq!(replies[1]["agents"], full["agents"]);
    assert_eq!(replies[1]["events"], json!([]));

    let mut renewed = registered.clone();
    renewed["registration"]["generation"] = json!(2);
    renewed["registration"]["window"]["from"] = json!(24);
    renewed["consent"]["window"]["from"] = json!(24);
    let unavailable = json!({"status":"unavailable"});
    assert_eq!(
        query(
            c.dir.path(),
            &phone,
            &[
                (25, &registered, None),
                (25, &renewed, Some(1)),
                (25, &renewed, None)
            ]
        ),
        [full.clone(), unavailable.clone(), unavailable.clone()]
    );
    let mut unknown = registered.clone();
    unknown["registration"]["roster"]["assignments"][1]["appointment"]["epoch"] =
        json!(observer.epoch + 1);
    assert_eq!(
        query(c.dir.path(), &phone, &[(25, &unknown, None)]),
        std::slice::from_ref(&unavailable)
    );
    assert_eq!(fs::read(&path).unwrap(), original);

    c.db.fence_appointment(&owner, "assign-observer", AppointmentFence::Offboard, 26)
        .unwrap();
    let retired = fs::read(&path).unwrap();
    let after = query(c.dir.path(), &phone, &[(26, &registered, None)]);
    assert_eq!(after, [unavailable]);
    assert_eq!(fs::read(&path).unwrap(), retired);
    assert_eq!(c.count("effect_receipts"), 1);
    println!("ledger roster document full {full}");
    println!("ledger roster document delta {}", replies[1]);
    println!("ledger roster document revoked {}", after[0]);
}

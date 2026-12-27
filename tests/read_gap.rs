#![cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use serde_json::{Value, json};
use team_client::{Client, run_at};

const VOLUME_A: &str = "fa98161f-a4eb-4a1b-aa9b-b04d622868c0";
const PROTOCOL: &str = "cottage.read-gap-authority.v1";

fn wire_context() -> Value {
    json!({
        "scope": {
            "device":"mac-a","physical_id":"workspace","registration":"phone-a",
            "generation":"registration-a1","volume":VOLUME_A
        },
        "window":{"from":20,"until":100}
    })
}

fn query_on(c: &Client, parent: &Value, at: i64, context: Value) -> Vec<Value> {
    let request = json!({"protocol":PROTOCOL});
    let frame = json!({
        "sequence":1,"session_id":parent["session_id"],"now":at,
        "expected":request,"context":context
    });
    let path = c.dir.path().join("team.sqlite3");
    let bytes = std::fs::read(&path).unwrap();
    let result = run_at(c.dir.path(), parent, &[frame], &[request]);
    assert_eq!(std::fs::read(path).unwrap(), bytes);
    result
}

#[test]
fn an_existing_team_role_does_not_supply_a_read_gap_assignment() {
    let c = Client::new();
    let query = query_on(&c, &c.session, 22, wire_context());
    assert_eq!(query, [json!({"status":"unavailable"})]);
    c.no_effect();
}

use agent_collaboration_baseline::{
    AppointmentFence, AppointmentSpec, CaseStartGrant, Ledger, ReadGapScope, VerifiedConnection,
    Window,
};
use team_client::caller;

fn owner() -> agent_collaboration_baseline::FixtureCaller {
    caller("viewer")
}

fn scope() -> ReadGapScope {
    serde_json::from_value(wire_context()["scope"].clone()).unwrap()
}

fn term(from: i64, until: i64) -> Window {
    Window { from, until }
}

fn unavailable() -> Vec<Value> {
    vec![json!({"status":"unavailable"})]
}

fn query(c: &Client, now: i64, context: Value) -> Value {
    query_on(c, &c.session, now, context).remove(0)
}

fn assign(c: &mut Client, id: &str, window: Window, now: i64) -> i64 {
    let authority =
        c.db.appointment_status(&owner(), "assign-researcher")
            .unwrap()
            .authority;
    c.db.assign_read_gap(&owner(), id, &authority, &scope(), window, now)
        .unwrap()
}

fn restart(c: Client) -> Client {
    let Client { dir, db, session } = c;
    let path = dir.path().canonicalize().unwrap().join("team.sqlite3");
    drop(db);
    Client {
        dir,
        db: Ledger::open_existing(path).unwrap(),
        session,
    }
}

#[test]
fn the_live_owner_gets_one_volume_bound_assignment_and_an_intersected_window() {
    let mut c = Client::new();
    let epoch = assign(&mut c, "gap-assignment", term(22, 50), 20);
    let mut context = wire_context();
    context["expected_epoch"] = json!(epoch);
    context["window"] = json!({"from":23,"until":35});
    assert_eq!(query_on(&c, &c.session, 22, context.clone()), unavailable());
    let result = query(&c, 24, context.clone());
    assert_eq!(result["status"], "ok");
    assert_eq!(result["signal"], "free_read_gap");
    assert_eq!(result["scope"], context["scope"]);
    assert_eq!(result["session_id"], c.session["session_id"]);
    assert_eq!(result["sequence"], 1);
    assert_eq!(result["checked_at"], 24);
    assert_eq!(result["can_read"], true);
    assert_eq!(result["can_propose"], true);
    assert_eq!(
        result["assignment"],
        json!({
            "epoch":epoch,"actor":"viewer","appointment":{"appointment_id":"assign-researcher","epoch":0},
            "window":{"from":23,"until":35}
        })
    );
    println!("read gap proof local-current {result}");
    assert_eq!(query_on(&c, &c.session, 35, context), unavailable());
    assert_eq!(query_on(&c, &c.session, 50, wire_context()), unavailable());

    let mut short_parent = c.session.clone();
    short_parent["valid_until"] = json!(30);
    assert_eq!(
        query_on(&c, &short_parent, 29, wire_context())[0]["assignment"]["window"]["until"],
        30
    );
    assert_eq!(
        query_on(&c, &short_parent, 30, wire_context()),
        unavailable()
    );
    c.no_effect();
}

#[test]
fn a_replaced_mac_registration_or_volume_cannot_reuse_the_scope() {
    let mut c = Client::new();
    let epoch = assign(&mut c, "gap-assignment", term(20, 50), 20);
    let other = Client::on_device("mac-b", "workspace-b");
    let mut context = wire_context();
    context["expected_epoch"] = json!(epoch);
    assert_eq!(
        query_on(&other, &other.session, 24, context.clone()),
        unavailable()
    );
    let mut foreign = other.session.clone();
    foreign["device_id"] = json!("mac-a");
    assert_eq!(
        query_on(&other, &foreign, 24, context.clone()),
        unavailable()
    );
    let mut stranger = c.session.clone();
    stranger["actor_id"] = json!("unrelated-owner");
    let mut writer = c.session.clone();
    writer["role_id"] = json!("researcher");
    assert_eq!(query_on(&c, &stranger, 24, context.clone()), unavailable());
    assert_eq!(query_on(&c, &writer, 24, context.clone()), unavailable());
    assert_eq!(query_on(&c, &c.session, 24, Value::Null), unavailable());
    for (field, replacement) in [
        ("device", "mac-b"),
        ("physical_id", "workspace-b"),
        ("registration", "phone-b"),
        ("generation", "registration-a2"),
        ("volume", "28bb9bc0-eb65-4082-a0d1-f160655c73c8"),
    ] {
        let mut mismatch = context.clone();
        mismatch["scope"][field] = json!(replacement);
        assert_eq!(
            query_on(&c, &c.session, 24, mismatch),
            unavailable(),
            "{field}"
        );
    }
    assert_eq!(c.count("read_gap_assignments"), 1);
    c.no_effect();
    other.no_effect();
}

#[test]
fn revocation_and_reappointment_survive_restart_and_fence_an_earlier_reply() {
    let mut c = Client::new();
    let first = assign(&mut c, "first-gap", term(20, 60), 20);
    let original =
        c.db.appointment_status(&owner(), "assign-researcher")
            .unwrap()
            .authority;
    assert!(
        c.db.assign_read_gap(&owner(), "overlap", &original, &scope(), term(21, 60), 21)
            .is_err()
    );
    let mut delayed = wire_context();
    delayed["expected_epoch"] = json!(first);
    c = restart(c);
    assert_eq!(query(&c, 22, delayed.clone())["assignment"]["epoch"], first);
    assert!(
        c.db.revoke_read_gap(&caller("other"), "first-gap", 24)
            .is_err()
    );
    c.db.revoke_read_gap(&owner(), "first-gap", 24).unwrap();
    c.db.revoke_read_gap(&owner(), "first-gap", 25).unwrap();
    c = restart(c);
    assert_eq!(query_on(&c, &c.session, 25, delayed.clone()), unavailable());
    assert_eq!(query_on(&c, &c.session, 22, delayed.clone()), unavailable());
    assert!(
        c.db.assign_read_gap(&owner(), "first-gap", &original, &scope(), term(25, 60), 25)
            .is_err()
    );
    assert!(
        c.db.check_team_action(&owner(), &original, "read", 25)
            .is_ok()
    );

    let second = assign(&mut c, "second-gap", term(25, 60), 25);
    assert!(second > first);
    assert_eq!(query_on(&c, &c.session, 26, delayed), unavailable());
    let mut expected = wire_context();
    expected["expected_epoch"] = json!(second);
    let cut =
        c.db.fence_appointment(
            &owner(),
            "assign-researcher",
            AppointmentFence::Offboard,
            27,
        )
        .unwrap();
    c.db.acknowledge_appointment_connector(&caller("link"), &cut, 27)
        .unwrap();
    assert_eq!(
        query_on(&c, &c.session, 27, expected.clone()),
        unavailable()
    );

    let replacement =
        c.db.appoint_team(
            &owner(),
            &AppointmentSpec {
                id: "next-researcher".into(),
                role_id: "researcher".into(),
                principal: "viewer".into(),
                connector: "link".into(),
                window: term(28, 100),
            },
            &VerifiedConnection::from_trusted_adapter(
                owner(),
                caller("link"),
                "mac-a",
                120,
                &["read", "propose"],
            ),
            0,
            28,
        )
        .unwrap();
    assert_ne!(replacement.epoch, original.epoch);
    assert_eq!(query_on(&c, &c.session, 28, wire_context()), unavailable());
    c.db.revoke_read_gap(&owner(), "second-gap", 28).unwrap();
    let third =
        c.db.assign_read_gap(
            &owner(),
            "third-gap",
            &replacement,
            &scope(),
            term(28, 55),
            28,
        )
        .unwrap();
    assert!(third > second);
    c = restart(c);
    let result = query(&c, 29, wire_context());
    assert_eq!(result["assignment"]["appointment"], json!(replacement));
    assert_eq!(result["assignment"]["epoch"], third);
    println!("read gap proof local-reappointed {result}");
    assert_eq!(query_on(&c, &c.session, 29, expected), unavailable());
    c.no_effect();
}

#[test]
fn only_an_explicit_owner_assignment_for_verified_read_and_propose_is_eligible() {
    let mut c = Client::new();
    let member =
        c.db.appointment_status(&owner(), "assign-researcher")
            .unwrap()
            .authority;
    let executor =
        c.db.appointment_status(&owner(), "assign-executor")
            .unwrap()
            .authority;
    let observer =
        c.db.appointment_status(&owner(), "assign-observer")
            .unwrap()
            .authority;
    let mut wrong_device = scope();
    wrong_device.device = "mac-b".into();
    let mut zero_volume = scope();
    zero_volume.volume = "00000000-0000-0000-0000-000000000000".into();
    let attempts = [
        (caller("other"), &member, scope(), term(20, 60)),
        (owner(), &executor, scope(), term(20, 60)),
        (owner(), &observer, scope(), term(20, 60)),
        (owner(), &member, wrong_device, term(20, 60)),
        (owner(), &member, zero_volume, term(20, 60)),
        (owner(), &member, scope(), term(19, 60)),
        (owner(), &member, scope(), term(20, 301)),
    ];
    for (owner, appointment, scope, window) in attempts {
        assert!(
            c.db.assign_read_gap(&owner, "outside-scope", appointment, &scope, window, 20)
                .is_err()
        );
    }
    assert_eq!(query_on(&c, &c.session, 21, wire_context()), unavailable());
    assert!(
        c.db.check_team_action(&owner(), &member, "read", 20)
            .is_ok()
    );
    assert!(
        c.db.check_team_action(&owner(), &member, "propose", 20)
            .is_ok()
    );
    assign(&mut c, "explicit-gap", term(20, 60), 20);
    for action in ["write", "save", "move", "delete", "stop", "approve"] {
        assert!(
            c.db.check_team_action(&owner(), &member, action, 21)
                .is_err(),
            "{action}"
        );
    }
    assert!(
        c.db.grant_appointment_start(
            &owner(),
            "assign-researcher",
            &CaseStartGrant {
                id: "forbidden-start".into(),
                case_id: "due-01".into(),
                principal: "viewer".into(),
                window: term(21, 40),
            },
            21
        )
        .is_err()
    );
    c.no_effect();
}

#[test]
fn old_ticks_and_extra_actions_are_not_a_second_authorization_path() {
    let mut c = Client::new();
    let epoch = assign(&mut c, "active-gap", term(20, 60), 20);
    let marker = json!({"protocol":PROTOCOL});
    let mut context = wire_context();
    context["expected_epoch"] = json!(epoch);
    let frames = [
        json!({"sequence":1,"session_id":c.session["session_id"],"expected":marker,"now":25,"context":context}),
        json!({"sequence":2,"session_id":c.session["session_id"],"expected":marker,"now":24,"context":context}),
    ];
    let before = std::fs::read(c.dir.path().join("team.sqlite3")).unwrap();
    let replies = run_at(
        c.dir.path(),
        &c.session,
        &frames,
        &[marker.clone(), marker.clone()],
    );
    assert_eq!(replies[0]["status"], "ok");
    assert_eq!(replies[1], unavailable()[0]);

    let mut unexpected = marker;
    unexpected["action"] = json!("accept");
    assert_eq!(
        run_at(c.dir.path(), &c.session, &frames[..1], &[unexpected]),
        unavailable()
    );
    assert_eq!(
        std::fs::read(c.dir.path().join("team.sqlite3")).unwrap(),
        before
    );
    c.no_effect();
}

#[test]
fn assigning_c6b_has_no_public_cafe_output() {
    fn public(c: &Client, protocol: &str) -> Value {
        let mut parent = c.session.clone();
        parent["device_id"] = json!("fixture-phone");
        let markers = json!({"protocol":protocol});
        let roster = json!({
            "actors":[["viewer",11]],"cases":[["due-01",21]],
            "assignments":[{"actor":"viewer","appointment":{"appointment_id":"assign-researcher","epoch":0},"alias":51}],
        });
        let mut ctx = json!({
            "registration":{"id":"fixture-cafe","owner":"viewer","reader_device":"fixture-phone",
                "source_device":"mac-a","physical_id":"workspace","window":{"from":10,"until":100},"generation":1,"roster":roster},
            "consent":{"registration_id":"fixture-cafe","window":{"from":12,"until":90}},
        });
        if protocol == "cottage.cache-readback.v1" {
            ctx["cache_scope"] = json!({
                "id":"fixture-cache","generation":1,"registration_window":{"from":10,"until":100},
                "consent_generation":1,"window":{"from":12,"until":90},
            });
        }
        let frame = json!({
            "sequence":1,"session_id":parent["session_id"],"expected":markers,"now":24,"context":ctx,
        });
        run_at(c.dir.path(), &parent, &[frame], &[markers]).remove(0)
    }
    let mut c = Client::new();
    let before_document = public(&c, "cottage.document-readback.v1");
    let before_cache = public(&c, "cottage.cache-readback.v1");
    assign(&mut c, "private-gap", term(20, 60), 20);
    assert_eq!(query(&c, 24, wire_context())["status"], "ok");
    assert_eq!(public(&c, "cottage.document-readback.v1"), before_document);
    assert_eq!(public(&c, "cottage.cache-readback.v1"), before_cache);
    assert_eq!(before_document, json!({"status":"unavailable"}));
    assert_eq!(
        before_cache,
        json!({"status":"unavailable","missing":"cache_work_source"})
    );
    println!("read gap proof public-document {before_document}");
    println!("read gap proof public-cache {before_cache}");
    c.no_effect();
}

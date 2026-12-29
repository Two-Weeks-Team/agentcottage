#![cfg(unix)]

#[allow(dead_code)]
#[path = "support/cache_setup_inputs.rs"]
mod inputs;
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use agent_collaboration_baseline::{Ledger, MemoryKind};
use inputs::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use tempfile::TempDir;

struct Fixture {
    dir: TempDir,
    preparation: Value,
    target: Value,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut ledger = Ledger::open(dir.path().join("team.sqlite3")).unwrap();
        let [researcher, reviewer] = enroll(&mut ledger, true);
        let project = project();
        let source = observation();
        let registration = plan().registration;
        let target = json!({"plan":plan(),"project":{
             "project_id":project.project_id,"room_id":project.room_id,"wiki":{
                "owner":project.wiki.owner,"document":project.wiki.document,
                "case_id":project.wiki.case_id,"purpose":project.wiki.purpose
            }
        }});
        let preparation = json!({
            "consent":{"registration":registration,"project":target["project"],
                       "target":"schedule.md","window":window(5,600),"max_source_age":550},
            "source":{"publisher":PUBLISHER,"session_id":"source-session","window":window(5,600),
                      "document":source.document,"revision":source.revision,
                      "observed_at":source.observed_at,"effective":source.effective,
                      "digest":Sha256::digest(source.body.as_bytes()).as_slice(),"body":source.body},
            "owner_read_grant":OWNER_GRANT,
            "researcher":{"actor":RESEARCHER,"appointment":researcher,"read_grant":RESEARCH_GRANT},
            "reviewer":{"actor":REVIEWER,"appointment":reviewer,"read_grant":REVIEW_GRANT}
        });
        Self {
            dir,
            preparation,
            target,
        }
    }

    fn bytes(&self) -> Vec<u8> {
        fs::read(self.dir.path().join("team.sqlite3")).unwrap()
    }

    fn counts(&self, tables: &[&str]) -> Vec<i64> {
        let db = rusqlite::Connection::open_with_flags(
            self.dir.path().join("team.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        tables
            .iter()
            .copied()
            .map(|table| {
                if db.table_exists(None, table).unwrap() {
                    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                        row.get(0)
                    })
                    .unwrap()
                } else {
                    0
                }
            })
            .collect()
    }

    fn parent(session: &str) -> Value {
        json!({"protocol":"team.parent.c5.v1","session_id":session,
               "actor_id":OWNER,"device_id":DEVICE,"role_id":"owner","appointment_id":"setup-owner-binding",
               "machine":DEVICE,"physical_id":PHYSICAL,"paired":true,"valid_until":UNIX+600})
    }

    fn context() -> Value {
        json!({"phase":"planning",
            "registration":{"id":"setup-reg","owner":OWNER,"device":DEVICE,"physical_id":PHYSICAL,
                            "generation":1,"window":window(0,600)},
            "consent":{"registration_id":"setup-reg","registration_generation":1,"generation":1,
                       "window":window(5,600)}
        })
    }

    fn call(
        &self,
        parent: &Value,
        context: &Value,
        offset: i64,
        verb: &str,
        call: Value,
    ) -> Vec<Value> {
        let request = json!({"protocol":"cottage.cache-candidate.v1","action":verb});
        let frame = json!({"sequence":1,"session_id":parent["session_id"],"now":UNIX+offset,
                           "expected":request,"context":context,"call":call});
        team_client::run_at(self.dir.path(), parent, &[frame], &[request])
    }

    fn prepare(&self, parent: &Value, context: &Value, offset: i64, input: Value) -> Vec<Value> {
        self.call(
            parent,
            context,
            offset,
            "prepare_source",
            json!({"action":"prepare_source","plan":self.target["plan"],"preparation":input}),
        )
    }

    fn source(&self, parent: &Value, offset: i64) -> Vec<Value> {
        self.call(
            parent,
            &Self::context(),
            offset,
            "source",
            json!({"action":"source","target":self.target}),
        )
    }

    fn roster(&self, parent: &Value, offset: i64) -> Vec<Value> {
        self.call(
            parent,
            &Self::context(),
            offset,
            "roster",
            json!({"action":"roster","project":self.target["project"],"target_id":"schedule.md"}),
        )
    }
}

const MUTABLE: &[&str] = &[
    "decision_cases",
    "project_cases",
    "source_observations",
    "project_evidence",
    "cache_candidate_setups",
    "case_approvals",
    "execution_outbox",
    "effect_receipts",
];
const AUTHORITIES: &[&str] = &["roles", "appointments", "wiki_grants"];

#[test]
fn paired_owner_prepares_once_and_connection_loss_resumes_the_same_publication() {
    let f = Fixture::new();
    let first = Fixture::parent("first-owner");
    let context = Fixture::context();
    let unavailable = [json!({"status":"unavailable"})];
    let before = f.bytes();
    let authorities = f.counts(AUTHORITIES);
    assert_eq!(f.source(&first, 11), unavailable);
    assert_eq!(f.roster(&first, 11), unavailable);
    assert_eq!(f.bytes(), before);
    assert_eq!(f.counts(MUTABLE), [0; 8]);

    let publication = json!({"evidence_id":1,"version":{"revision":1,"digest":f.preparation["source"]["digest"]}});
    let expected = [json!({"status":"ok","publication":publication})];
    // The transport captures the child's response for the assertion. A fresh
    // child below has no knowledge of the response when it repeats the intent.
    assert_eq!(
        f.prepare(&first, &context, 12, f.preparation.clone()),
        expected
    );
    assert_eq!(f.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);
    let after = f.bytes();
    let next = Fixture::parent("next-owner");
    let mut input = f.preparation.clone();
    input["source"]["session_id"] = json!("reauthenticated-source");
    assert_eq!(f.prepare(&next, &context, 13, input), expected);
    assert_eq!(f.source(&next, 13), expected);
    let roster = f.roster(&next, 13);
    assert_eq!(roster[0]["publication"], publication);
    assert_eq!(roster[0]["members"].as_array().unwrap().len(), 2);
    assert_eq!(f.counts(AUTHORITIES), authorities);
    assert_eq!(f.bytes(), after);
}

#[test]
fn scope_publisher_and_private_frame_are_required_before_any_write() {
    let f = Fixture::new();
    let parent = Fixture::parent("only-trusted-parent");
    let context = Fixture::context();
    let denied = [json!({"status":"unavailable"})];
    let before = f.bytes();
    for (section, key, value) in [
        ("consent", "registration", json!("setup-reg.2.2.1899993605")),
        ("consent", "target", json!("different.md")),
        ("consent", "window", json!(window(5, 12))),
        ("consent", "window", json!(window(5, 601))),
        ("source", "publisher", json!("another-publisher")),
        ("source", "session_id", json!("only-trusted-parent")),
        ("source", "window", json!(window(5, 12))),
        ("source", "body", json!("changed-after-attestation")),
        ("source", "observed_at", json!(UNIX + 13)),
        ("researcher", "read_grant", json!(REVIEW_GRANT)),
    ] {
        let mut input = f.preparation.clone();
        input[section][key] = value;
        assert_eq!(
            f.prepare(&parent, &context, 12, input),
            denied,
            "{section}.{key}"
        );
        assert_eq!(f.bytes(), before);
    }
    let mut wrong_purpose = f.preparation.clone();
    wrong_purpose["consent"]["project"]["wiki"]["purpose"] = json!("other-purpose");
    assert_eq!(f.prepare(&parent, &context, 12, wrong_purpose), denied);
    let mut reader = parent.clone();
    reader["role_id"] = json!("researcher");
    reader["actor_id"] = json!(RESEARCHER);
    assert_eq!(
        f.prepare(&reader, &context, 12, f.preparation.clone()),
        denied
    );
    let mut wrong_context = context.clone();
    wrong_context["phase"] = json!("closing");
    assert_eq!(
        f.prepare(&parent, &wrong_context, 12, f.preparation.clone()),
        denied
    );
    let mut without_purpose = f.preparation.clone();
    without_purpose.as_object_mut().unwrap().remove("consent");
    assert!(f.prepare(&parent, &context, 12, without_purpose).is_empty());

    let request = json!({"protocol":"cottage.cache-candidate.v1","action":"prepare_source"});
    let frame = json!({"sequence":1,"session_id":parent["session_id"],"now":UNIX+12,
                       "expected":request,"context":context,
                       "call":{"action":"prepare_source","plan":f.target["plan"],"preparation":f.preparation}});
    let mut injected = request.clone();
    injected["preparation"] = f.preparation.clone();
    assert_eq!(
        team_client::run_at(f.dir.path(), &parent, &[frame], &[injected]),
        denied
    );
    assert_eq!(f.bytes(), before);
    assert_eq!(f.counts(MUTABLE), [0; 8]);
}

#[test]
fn revoked_right_and_replaced_publication_do_not_reopen_preparation() {
    for revoke in [true, false] {
        let f = Fixture::new();
        let parent = Fixture::parent("prior-owner");
        let original = f.prepare(&parent, &Fixture::context(), 12, f.preparation.clone());
        assert_eq!(original[0]["status"], "ok");
        let mut ledger = Ledger::open_existing(f.dir.path().join("team.sqlite3")).unwrap();
        if revoke {
            ledger
                .revoke_wiki_access_at(&caller(PUBLISHER), REVIEW_GRANT, UNIX + 13)
                .unwrap();
        } else {
            ledger
                .share_project_source(
                    &caller(PUBLISHER),
                    &project(),
                    MemoryKind::Shared,
                    &observation(),
                    UNIX + 13,
                )
                .unwrap();
        }
        drop(ledger);
        let before = f.bytes();
        assert_eq!(
            f.prepare(
                &Fixture::parent("later-owner"),
                &Fixture::context(),
                14,
                f.preparation.clone()
            ),
            [json!({"status":"unavailable"})]
        );
        assert_eq!(f.bytes(), before);
        assert_eq!(
            f.counts(MUTABLE),
            [1, 1, 1, if revoke { 1 } else { 2 }, 1, 0, 0, 0]
        );
    }
}

#[test]
fn source_and_roster_do_not_install_missing_schema() {
    let f = Fixture::new();
    // Leave out an unrelated table that writable Ledger::open_existing
    // would create. Neither query needs the table.
    let db = rusqlite::Connection::open(f.dir.path().join("team.sqlite3")).unwrap();
    db.execute_batch("DROP TABLE team_writes").unwrap();
    drop(db);
    let before = f.bytes();
    let owner = Fixture::parent("read-only-owner");
    let unavailable = [json!({"status":"unavailable"})];
    assert_eq!(f.source(&owner, 11), unavailable);
    assert_eq!(f.roster(&owner, 11), unavailable);
    assert_eq!(f.bytes(), before);
    assert_eq!(f.counts(&["team_writes"]), [0]);
}

fn check_inputs(
    fixture: &Fixture,
    parent: &Value,
    context: &Value,
    offset: i64,
    plan: &Value,
    preparation: &Value,
) -> Vec<Value> {
    fixture.call(
        parent,
        context,
        offset,
        "check_inputs",
        json!({"action":"check_inputs","plan":plan,"preparation":preparation}),
    )
}

#[test]
fn first_publication_input_check_is_read_only_and_requires_current_named_grants() {
    let f = Fixture::new();
    let parent = Fixture::parent("check-owner");
    let context = Fixture::context();
    let plan = &f.target["plan"];
    let before = f.bytes();
    let authorities = f.counts(AUTHORITIES);
    let denied = [json!({"status":"unavailable"})];
    assert_eq!(
        check_inputs(&f, &parent, &context, 11, plan, &f.preparation),
        [json!({"status":"ok"})]
    );
    assert_eq!(f.bytes(), before);
    assert_eq!(f.counts(MUTABLE), [0; 8]);

    // The parent cannot supply the original issuance, so it sends no call.
    assert_eq!(
        f.call(&parent, &context, 11, "check_inputs", Value::Null),
        denied
    );
    let mut changed = f.preparation.clone();
    changed["reviewer"]["read_grant"] = json!(RESEARCH_GRANT);
    assert_eq!(
        check_inputs(&f, &parent, &context, 11, plan, &changed),
        denied
    );

    let mut different_plan = plan.clone();
    different_plan["target"] = json!("different.md");
    changed = f.preparation.clone();
    changed["consent"]["target"] = different_plan["target"].clone();
    assert_eq!(
        check_inputs(&f, &parent, &context, 11, &different_plan, &changed),
        denied
    );
    assert_eq!(f.bytes(), before);

    let ledger = Ledger::open_existing(f.dir.path().join("team.sqlite3")).unwrap();
    ledger
        .revoke_wiki_access_at(&caller(PUBLISHER), REVIEW_GRANT, UNIX + 12)
        .unwrap();
    drop(ledger);
    let revoked = f.bytes();
    assert_eq!(
        check_inputs(&f, &parent, &context, 13, plan, &f.preparation),
        denied
    );
    assert_eq!(f.bytes(), revoked);
    assert_eq!(f.counts(AUTHORITIES), authorities);
    assert_eq!(f.counts(MUTABLE), [0; 8]);
}

fn prepare_without_reading_reply(fixture: &Fixture, parent: &Value, context: &Value) {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    let request = json!({"protocol":"cottage.cache-candidate.v1","action":"prepare_source"});
    let frame = json!({"sequence":1,"session_id":parent["session_id"],"now":UNIX+12,
        "expected":request,"context":context,
        "call":{"action":"prepare_source","plan":fixture.target["plan"],
                "preparation":fixture.preparation}});
    let mut child = Command::new("/bin/sh")
        .current_dir(fixture.dir.path())
        .args([
            "-c",
            r#"exec 3<&0; printf '%s\n' "$2" | "$1" bridge --stdio"#,
            "test",
            env!("CARGO_BIN_EXE_agent-collaboration-baseline"),
            &request.to_string(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    writeln!(child.stdin.take().unwrap(), "{parent}\n{frame}").unwrap();
    // Keep the output pipe open so the child can send its reply, then drop it
    // unread. Recovery must learn the result from a fresh paired connection.
    assert!(child.wait().unwrap().success());
    drop(child.stdout.take());
}

#[test]
fn first_publication_check_and_unread_reply_recovery_are_distinct() {
    let f = Fixture::new();
    let first = Fixture::parent("lost-reply-owner");
    let next = Fixture::parent("recover-owner");
    let context = Fixture::context();
    let plan = &f.target["plan"];
    let denied = [json!({"status":"unavailable"})];
    let before = f.bytes();
    assert_eq!(
        check_inputs(&f, &first, &context, 11, plan, &f.preparation),
        [json!({"status":"ok"})]
    );
    assert_eq!(f.bytes(), before);

    prepare_without_reading_reply(&f, &first, &context);
    assert_eq!(f.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);
    let published = f.bytes();
    let mut reauthenticated = f.preparation.clone();
    reauthenticated["source"]["session_id"] = json!("source-after-reconnect");
    assert_eq!(
        check_inputs(&f, &next, &context, 13, plan, &reauthenticated),
        denied
    );
    let exact = [json!({"status":"ok","publication":{"evidence_id":1,
        "version":{"revision":1,"digest":f.preparation["source"]["digest"]}}})];
    assert_eq!(f.source(&next, 13), exact);
    assert_eq!(
        f.prepare(&next, &context, 13, reauthenticated.clone()),
        exact
    );
    assert_eq!(f.bytes(), published);

    let mut different = reauthenticated.clone();
    let changed_body = "source changed after first preparation";
    different["source"]["body"] = json!(changed_body);
    different["source"]["digest"] = json!(Sha256::digest(changed_body.as_bytes()).as_slice());
    assert_eq!(f.prepare(&next, &context, 14, different), denied);
    let mut changed_term = context.clone();
    changed_term["consent"]["generation"] = json!(2);
    let mut changed_plan = plan.clone();
    let new_registration = format!("setup-reg.1.2.{}", UNIX + 5);
    changed_plan["registration"] = json!(new_registration);
    reauthenticated["consent"]["registration"] = changed_plan["registration"].clone();
    assert_eq!(
        f.call(
            &next,
            &changed_term,
            14,
            "prepare_source",
            json!({"action":"prepare_source","plan":changed_plan,"preparation":reauthenticated}),
        ),
        denied
    );
    assert_eq!(f.bytes(), published);
    assert_eq!(f.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);
}

fn prepare_receipt(
    f: &Fixture,
    parent: &Value,
    context: &Value,
    plan: &Value,
    preparation: &Value,
) -> Vec<Value> {
    f.call(
        parent,
        context,
        15,
        "prepare_receipt",
        json!({"action":"prepare_receipt","plan":plan,"preparation":preparation}),
    )
}

#[test]
fn prepare_receipt_recovers_a_reserved_request_only_after_recording() {
    let f = Fixture::new();
    let first = Fixture::parent("first-owner");
    let reopened = Fixture::parent("receipt-owner");
    let context = Fixture::context();
    let plan = &f.target["plan"];
    let unavailable = [json!({"status":"unavailable"})];
    let before = f.bytes();
    let authorities = f.counts(AUTHORITIES);

    // The parent has a reservation and has not sent the first request yet.
    assert_eq!(
        check_inputs(&f, &reopened, &context, 11, plan, &f.preparation),
        [json!({"status":"ok"})]
    );
    assert_eq!(
        prepare_receipt(&f, &reopened, &context, plan, &f.preparation),
        unavailable
    );
    assert_eq!(f.counts(MUTABLE), [0; 8]);
    assert_eq!(f.bytes(), before);

    // Let the fixture deliver a normal preparation but leave the simulated
    // parent's durable state at reserved. The new child has only its intent.
    let first_reply = f.prepare(&first, &context, 12, f.preparation.clone());
    assert_eq!(first_reply[0]["status"], "ok");
    let mut current_proof = f.preparation.clone();
    current_proof["source"]["session_id"] = json!("receipt-publisher");
    let recorded = [json!({"status":"recorded","publication":first_reply[0]["publication"]})];
    let published = f.bytes();

    // An idle writer can hold SQLite's write reservation while the receipt
    // reads the committed state. Re-running a write transaction cannot do this.
    let writer = rusqlite::Connection::open(f.dir.path().join("team.sqlite3")).unwrap();
    writer.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(
        prepare_receipt(&f, &reopened, &context, plan, &current_proof),
        recorded
    );
    writer.execute_batch("ROLLBACK").unwrap();

    assert_eq!(f.bytes(), published);
    assert_eq!(f.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);
    assert_eq!(f.counts(AUTHORITIES), authorities);
}

#[test]
fn prepare_receipt_holds_changed_intent_and_current_scope() {
    let f = Fixture::new();
    let owner = Fixture::parent("receipt-owner");
    let context = Fixture::context();
    let plan = &f.target["plan"];
    let denied = [json!({"status":"unavailable"})];
    assert_eq!(
        f.prepare(&owner, &context, 12, f.preparation.clone())[0]["status"],
        "ok"
    );
    let before = f.bytes();

    for altered in [
        ("max_source_age", json!(549)),
        ("target", json!("other.md")),
    ] {
        let mut scope = f.preparation.clone();
        scope["consent"][altered.0] = altered.1;
        assert_eq!(prepare_receipt(&f, &owner, &context, plan, &scope), denied);
    }

    let mut altered = f.preparation.clone();
    altered["source"]["publisher"] = json!("different-source");
    assert_eq!(
        prepare_receipt(&f, &owner, &context, plan, &altered),
        denied
    );
    let body = "different approved observation";
    altered = f.preparation.clone();
    altered["source"]["body"] = json!(body);
    altered["source"]["digest"] = json!(Sha256::digest(body.as_bytes()).as_slice());
    assert_eq!(
        prepare_receipt(&f, &owner, &context, plan, &altered),
        denied
    );

    let mut re_registered = context.clone();
    re_registered["registration"]["generation"] = json!(2);
    re_registered["consent"]["registration_generation"] = json!(2);
    let mut new_plan = plan.clone();
    new_plan["registration"] = json!(format!("setup-reg.2.1.{}", UNIX + 5));
    altered = f.preparation.clone();
    altered["consent"]["registration"] = new_plan["registration"].clone();
    assert_eq!(
        prepare_receipt(&f, &owner, &re_registered, &new_plan, &altered),
        denied
    );

    let mut expired = context.clone();
    expired["consent"]["window"]["until"] = json!(UNIX + 15);
    assert_eq!(
        prepare_receipt(&f, &owner, &expired, plan, &f.preparation),
        denied
    );
    let mut wrong_device = owner.clone();
    wrong_device["physical_id"] = json!("other-workspace");
    assert_eq!(
        prepare_receipt(&f, &wrong_device, &context, plan, &f.preparation),
        denied
    );
    let mut wrong_owner = owner.clone();
    wrong_owner["actor_id"] = json!("another-owner");
    assert_eq!(
        prepare_receipt(&f, &wrong_owner, &context, plan, &f.preparation),
        denied
    );
    assert_eq!(f.bytes(), before);
    assert_eq!(f.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);
}

#[test]
fn prepare_receipt_requires_the_original_live_grant_and_appointment() {
    use agent_collaboration_baseline::{AppointmentFence, AppointmentSpec, VerifiedConnection};

    let f = Fixture::new();
    let first = Fixture::parent("first-owner");
    let next = Fixture::parent("receipt-owner");
    let context = Fixture::context();
    let plan = &f.target["plan"];
    let denied = [json!({"status":"unavailable"})];
    let original = f.prepare(&first, &context, 12, f.preparation.clone());
    let mut ledger = Ledger::open_existing(f.dir.path().join("team.sqlite3")).unwrap();
    ledger
        .revoke_wiki_access_at(&caller(PUBLISHER), REVIEW_GRANT, UNIX + 13)
        .unwrap();
    let after_revocation = f.bytes();
    // Current-source lookup still resolves the original ID with the owner's
    // read grant, even though the originally named reviewer grant is revoked.
    assert_eq!(f.source(&next, 14), original);
    assert_eq!(
        prepare_receipt(&f, &next, &context, plan, &f.preparation),
        denied
    );
    assert_eq!(f.bytes(), after_revocation);

    let g = Fixture::new();
    assert_eq!(
        g.prepare(&first, &context, 12, g.preparation.clone())[0]["status"],
        "ok"
    );
    ledger = Ledger::open_existing(g.dir.path().join("team.sqlite3")).unwrap();
    let owner = caller(OWNER);
    let reviewer = g.preparation["reviewer"]["appointment"]["appointment_id"]
        .as_str()
        .unwrap();
    let cutoff = ledger
        .fence_appointment(&owner, reviewer, AppointmentFence::Offboard, UNIX + 13)
        .unwrap();
    ledger
        .acknowledge_appointment_connector(&caller("setup-test-link"), &cutoff, UNIX + 13)
        .unwrap();
    let successor = ledger
        .appoint_team(
            &owner,
            &AppointmentSpec {
                id: "replacement-reviewer".into(),
                role_id: "reviewer".into(),
                principal: REVIEWER.into(),
                connector: "setup-test-link".into(),
                window: window(14, 600),
            },
            &VerifiedConnection::from_trusted_adapter(
                caller(REVIEWER),
                caller("setup-test-link"),
                DEVICE,
                UNIX + 600,
                &["read", "propose"],
            ),
            0,
            UNIX + 14,
        )
        .unwrap();
    drop(ledger);
    let after_replacement = g.bytes();
    let mut amended = g.preparation.clone();
    amended["reviewer"]["appointment"] = json!(successor);
    for input in [&g.preparation, &amended] {
        assert_eq!(prepare_receipt(&g, &next, &context, plan, input), denied);
    }
    assert_eq!(g.bytes(), after_replacement);
    assert_eq!(g.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);
}

#[test]
fn prepare_receipt_does_not_adopt_the_current_republication_or_correction() {
    for corrected in [false, true] {
        let f = Fixture::new();
        let parent = Fixture::parent("first-owner");
        let next = Fixture::parent("receipt-owner");
        let context = Fixture::context();
        let plan = &f.target["plan"];
        let original = f.prepare(&parent, &context, 12, f.preparation.clone());
        assert_eq!(original[0]["publication"]["evidence_id"], 1);
        let mut ledger = Ledger::open_existing(f.dir.path().join("team.sqlite3")).unwrap();
        let publisher = caller(PUBLISHER);
        let mut current = observation();
        if corrected {
            current.revision = 2;
            current.observed_at = UNIX + 13;
            current.effective = window(13, 600);
            current.body = "corrected synthetic observation".into();
            ledger.record_source(&publisher, &current).unwrap();
            ledger
                .correct_project_source(&publisher, &project(), 1, &current, UNIX + 13)
                .unwrap();
        } else {
            ledger
                .share_project_source(
                    &publisher,
                    &project(),
                    MemoryKind::Shared,
                    &current,
                    UNIX + 13,
                )
                .unwrap();
        }
        drop(ledger);
        let before = f.bytes();
        let current = f.source(&next, 14);
        assert_eq!(current[0]["publication"]["evidence_id"], 2);
        if !corrected {
            assert_eq!(
                current[0]["publication"]["version"],
                original[0]["publication"]["version"]
            );
        }
        assert_eq!(
            prepare_receipt(&f, &next, &context, plan, &f.preparation),
            [json!({"status":"unavailable"})]
        );
        assert_eq!(f.bytes(), before);
        assert_eq!(
            f.counts(MUTABLE),
            [1, 1, 1 + i64::from(corrected), 2, 1, 0, 0, 0]
        );
    }
}

fn registered_fixture_with_no_c5(path: &std::path::Path) -> rusqlite::Connection {
    let db = rusqlite::Connection::open(path).unwrap();
    for schema in [
        include_str!("../src/schema.sql"),
        include_str!("../src/decisions.sql"),
        include_str!("../src/execution.sql"),
        include_str!("../src/attention.sql"),
        include_str!("../src/appointments.sql"),
        include_str!("../src/m2_origin.sql"),
        include_str!("../src/m2_origin_evidence.sql"),
        include_str!("../src/m2_handoff.sql"),
        include_str!("../src/m2_origin_enrollment.sql"),
        include_str!("../src/wiki_access.sql"),
    ] {
        db.execute_batch(schema).unwrap();
    }
    db.execute_batch(
        "PRAGMA user_version = 11;
         CREATE TABLE team_admissions(
             appointment_id TEXT PRIMARY KEY NOT NULL, epoch INTEGER NOT NULL,
             max_units INTEGER NOT NULL CHECK (max_units >= 0),
             FOREIGN KEY (appointment_id, epoch) REFERENCES appointments (id, issued_epoch)
         );
         CREATE TABLE team_plan_observers(
             approval_id TEXT PRIMARY KEY NOT NULL REFERENCES case_approvals (id),
             appointment_id TEXT NOT NULL REFERENCES team_admissions (appointment_id)
         );
         INSERT INTO wiki_pages VALUES ('legacy-fixture', 'original', 1, 2, 'retained body');",
    )
    .unwrap();
    db
}

#[test]
fn opening_a_legacy_registration_installs_c5_without_losing_history() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("team.sqlite3");
    drop(registered_fixture_with_no_c5(&path));

    drop(Ledger::open_existing(&path).unwrap());
    let opened = fs::read(&path).unwrap();
    drop(Ledger::open_existing(&path).unwrap());
    assert_eq!(fs::read(&path).unwrap(), opened);
    let db = rusqlite::Connection::open(&path).unwrap();
    let version: i64 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    let tables: i64 = db
        .query_row(
            "SELECT count(*) FROM sqlite_schema WHERE type='table' AND name GLOB 'cache_candidate_*'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let body: String = db
        .query_row(
            "SELECT body FROM wiki_pages WHERE owner='legacy-fixture'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!((version, tables, body.as_str()), (11, 5, "retained body"));
}

#[test]
fn partial_registered_schema_is_held_in_both_open_orders() {
    let proof = Fixture::new();
    let parent = Fixture::parent("partial-fixture-owner");
    let context = Fixture::context();
    let denied = [json!({"status":"unavailable"})];

    let complete = proof.bytes();
    assert_eq!(
        check_inputs(
            &proof,
            &parent,
            &context,
            11,
            &proof.target["plan"],
            &proof.preparation
        ),
        [json!({"status":"ok"})]
    );
    assert!(
        proof.bytes() == complete,
        "input check wrote to the complete ledger"
    );
    let prepared = proof.prepare(&parent, &context, 12, proof.preparation.clone());
    assert_eq!(
        prepared,
        [
            json!({"status":"ok","publication":{"evidence_id":1,"version":{
                "revision":1,"digest":proof.preparation["source"]["digest"]
            }}})
        ]
    );
    assert_eq!(proof.counts(MUTABLE), [1, 1, 1, 1, 1, 0, 0, 0]);

    // Both invalid ledgers retain the exact project schema, enrollment and
    // grants that allowed the same request to prepare on the complete copy.
    for (shape, change) in [
        (
            "missing core table",
            "DROP TABLE cache_candidate_consultations;",
        ),
        (
            "setup table alone",
            "DROP TABLE cache_candidate_close_links;
             DROP TABLE cache_candidate_close_seals;
             DROP TABLE cache_candidate_consultations;
             DROP TABLE cache_candidate_opinions;
             DROP TABLE cache_candidate_reads;
             CREATE TABLE cache_candidate_setups (
                 case_id TEXT PRIMARY KEY NOT NULL REFERENCES project_cases(case_id),
                 binding BLOB NOT NULL CHECK(length(binding)=32),
                 evidence_id INTEGER NOT NULL REFERENCES project_evidence(id)
             );",
        ),
    ] {
        for prepare_first in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("team.sqlite3");
            fs::write(&path, &complete).unwrap();
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch(change).unwrap();
            drop(db);
            let f = Fixture {
                dir,
                preparation: proof.preparation.clone(),
                target: proof.target.clone(),
            };
            let before = f.bytes();
            let open = || {
                let error = Ledger::open_existing(&path).err();
                assert!(
                    matches!(error, Some(agent_collaboration_baseline::Error::CaseDenied)),
                    "{shape}: ordinary open returned {error:?}",
                );
                assert!(f.bytes() == before, "{shape}: ordinary open wrote");
            };
            let prepare = || {
                assert_eq!(
                    f.prepare(&parent, &context, 12, f.preparation.clone()),
                    denied,
                    "{shape}: first preparation must be denied"
                );
                assert!(f.bytes() == before, "{shape}: first preparation wrote");
            };
            if prepare_first {
                prepare();
                open();
            } else {
                open();
                prepare();
            }
            assert_eq!(
                check_inputs(&f, &parent, &context, 11, &f.target["plan"], &f.preparation),
                denied,
                "{shape}: input check must be denied"
            );
            assert!(f.bytes() == before, "{shape}: input check wrote");
        }
    }
}

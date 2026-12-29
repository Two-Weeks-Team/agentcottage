#![cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use serde_json::json;
use team_client::{Client, run_at};

#[test]
fn a_c5_team_alone_has_no_c7_statement_evidence() {
    let c = Client::new();
    let request = json!({"protocol":"cottage.rule-trial-evidence.v1","action":"inspect"});
    let frame = json!({
        "sequence":1,"session_id":c.session["session_id"],"expected":request,"now":30,
    });
    let replies = run_at(c.dir.path(), &c.session, &[frame], &[request]);
    assert_eq!(replies, [json!({"status":"unavailable"})]);
    c.no_effect();
}

use agent_collaboration_baseline::{
    AppointmentFence, AppointmentSpec, CaseSpec, Ledger, MemoryKind, ProjectScope, RoleSpec,
    SourceObservation, VerifiedConnection, WikiGrant, WikiOperation, WikiScope, Window,
};
use serde_json::Value;
use team_client::caller;

const PROTOCOL: &str = "cottage.rule-trial-evidence.v1";

fn window(from: i64, until: i64) -> Window {
    Window { from, until }
}

struct TrialFixture {
    c: Client,
    project: ProjectScope,
    source: SourceObservation,
    context: Value,
}

impl TrialFixture {
    fn new() -> Self {
        let mut c = Client::new();
        let owner = caller("viewer");
        let source_owner = caller("fixture-observation-source");
        let project = ProjectScope {
            project_id: "team".into(),
            room_id: "investigation".into(),
            wiki: WikiScope {
                owner: "fixture-observation-source".into(),
                document: "prior-observation".into(),
                case_id: "c7-observation-case".into(),
                purpose: "plan".into(),
            },
        };
        c.db.create_case(
            &owner,
            &CaseSpec {
                scope: project.wiki.clone(),
                target: "schedule.md".into(),
                window: window(1, 100),
                max_source_age: 100,
            },
        )
        .unwrap();
        c.db.bind_project_case(&owner, &project, 20).unwrap();
        for (grant, principal) in [("c7-owner-read", "viewer"), ("c7-peer-read", "advisor")] {
            c.db.grant_wiki_access(
                &source_owner,
                &WikiGrant {
                    id: grant.into(),
                    principal: principal.into(),
                    scope: project.wiki.clone(),
                    operation: WikiOperation::Read,
                    window: window(20, 90),
                },
            )
            .unwrap();
        }
        c.db.create_role(
            &owner,
            &RoleSpec {
                id: "reviewer".into(),
                purpose: "plan".into(),
                target_id: "schedule.md".into(),
                device: "mac-a".into(),
                physical_id: "workspace".into(),
                budget_id: "period".into(),
            },
        )
        .unwrap();
        let proposer =
            c.db.appointment_status(&owner, "assign-researcher")
                .unwrap()
                .authority;
        let reviewer =
            c.db.appoint_team(
                &owner,
                &AppointmentSpec {
                    id: "assign-c7-reviewer".into(),
                    role_id: "reviewer".into(),
                    principal: "advisor".into(),
                    connector: "link".into(),
                    window: window(20, 95),
                },
                &VerifiedConnection::from_trusted_adapter(
                    caller("advisor"),
                    caller("link"),
                    "mac-a",
                    100,
                    &["read", "propose"],
                ),
                0,
                20,
            )
            .unwrap();
        let source = SourceObservation {
            document: project.wiki.document.clone(),
            revision: 1,
            observed_at: 20,
            effective: window(1, 100),
            body: json!({
                "kind":"c7.cache-observation.v1","case_id":"c7-observation-case","rule":"cache.min_idle_days",
                "device":"mac-a","physical_id":"workspace","registration":"phone-a","grant":"c7-sharing-1",
                "selection":9,"reference":"fixture-observation-40","receipt":"fixture-move-17",
                "sequence":40,"moved_at":12,"observed_at":19,"regenerated":true,
            }).to_string(),
        };
        c.db.record_source(&source_owner, &source).unwrap();
        c.db.share_project_source(&source_owner, &project, MemoryKind::Shared, &source, 21)
            .unwrap();

        let mut fixture = Self {
            c,
            project,
            source,
            context: Value::Null,
        };
        let pub_id = fixture.publication();
        fixture.context = json!({
            "scope":{"device":"mac-a","registration":"phone-a","grant":"c7-sharing-1","selection":9,
                     "proposal":"fixture-trial","evidence":"fixture-observation-40",
                     "proposer":"viewer","reviewer":"advisor"},
            "project":{"project_id":"team","room_id":"investigation","wiki":{
                "owner":"fixture-observation-source","document":"prior-observation",
                "case_id":"c7-observation-case","purpose":"plan"}},
            "publication":pub_id,"current_revision":1,"window":{"from":22,"until":80},
            "proposer":{"appointment":proposer,"read_grant":"c7-owner-read"},
            "reviewer":{"appointment":reviewer,"read_grant":"c7-peer-read"},
        });
        fixture
    }

    fn publication(&self) -> i64 {
        let path = self
            .c
            .dir
            .path()
            .canonicalize()
            .unwrap()
            .join("team.sqlite3");
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap()
            .query_row(
                "SELECT id FROM project_current WHERE case_id='c7-observation-case'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn bytes(&self) -> Vec<u8> {
        std::fs::read(self.c.dir.path().join("team.sqlite3")).unwrap()
    }

    fn call(
        &self,
        actor: Value,
        action: &str,
        now: i64,
        context: Value,
        statement: Value,
    ) -> Value {
        let marker = json!({"protocol":PROTOCOL,"action":action});
        let frame = json!({
            "sequence":1, "session_id":actor["session_id"], "expected":marker, "now":now,
            "context":context, "statement":statement,
        });
        let results = run_at(self.c.dir.path(), &actor, &[frame], &[marker]);
        assert_eq!(results.len(), 1, "{action} {now}");
        results.into_iter().next().unwrap()
    }

    fn actor(&self, role: &str) -> Value {
        let mut parent = self.c.session.clone();
        parent["role_id"] = json!(role);
        match role {
            "researcher" => {
                parent["appointment_id"] = json!("assign-researcher");
                parent["session_id"] = json!("proposal-session");
            }
            "reviewer" => {
                parent["actor_id"] = json!("advisor");
                parent["appointment_id"] = json!("assign-c7-reviewer");
                parent["session_id"] = json!("review-session");
            }
            _ => {}
        }
        parent
    }

    fn record(&self, action: &str, now: i64, statement: Value) -> Value {
        let role = if action == "propose" {
            "researcher"
        } else {
            "reviewer"
        };
        self.call(
            self.actor(role),
            action,
            now,
            self.context.clone(),
            statement,
        )
    }

    fn inspect_with(&self, now: i64, context: Value) -> Value {
        let before = self.bytes();
        let result = self.call(self.actor("owner"), "inspect", now, context, Value::Null);
        assert_eq!(self.bytes(), before);
        result
    }

    fn inspect(&self, now: i64) -> Value {
        self.inspect_with(now, self.context.clone())
    }

    fn propose(&self) {
        assert_eq!(self.record("propose", 24, proposal()), recorded());
    }

    fn accept(&self) {
        self.propose();
        assert_eq!(self.record("review", 25, review(true)), recorded());
    }
}

fn proposal() -> Value {
    json!({
        "source":"proposal-41", "session_id":"proposal-session", "revision":2, "sequence":41,
        "measured_at":"2030-01-01T00:00:24Z", "observed_at":24, "retain_until":60,
        "value":{"cache.min_idle_days":3},
    })
}

fn review(agree: bool) -> Value {
    json!({
        "source":"review-42", "session_id":"review-session", "revision":2, "sequence":42,
        "measured_at":"2030-01-01T00:00:25Z", "observed_at":25, "retain_until":65,
        "value":agree,
    })
}

fn held() -> Value {
    json!({"status":"unavailable"})
}
fn recorded() -> Value {
    json!({"status":"recorded"})
}

#[test]
fn owner_projection_preserves_the_two_original_statements_across_restart() {
    let mut f = TrialFixture::new();
    assert_eq!(f.inspect(23), held());
    assert_eq!(f.record("review", 25, review(true)), held());
    f.propose();
    assert_eq!(f.inspect(24), held());
    assert_eq!(f.record("review", 25, review(true)), recorded());
    let result = f.inspect(25);
    assert_eq!(result["status"], "ok");
    assert_eq!(
        result["proposal"],
        json!({
            "scope":f.context["scope"],"actor":"viewer","source":"proposal-41","revision":2,
            "value":"{\"cache.min_idle_days\":3}"
        })
    );
    assert_eq!(
        result["review"],
        json!({
            "scope":f.context["scope"],"actor":"advisor","source":"review-42","revision":2,"value":true,
        })
    );
    assert_eq!(
        result["provenance"]["observation"],
        "fixture-observation-40"
    );
    assert_eq!(
        result["provenance"]["publication"],
        f.context["publication"]
    );
    assert_eq!(result["provenance"]["proposal"]["sequence"], 41);
    assert_eq!(
        result["provenance"]["review"]["measured_at"],
        "2030-01-01T00:00:25Z"
    );
    println!("rule proof local-pair {result}");

    let Client { dir, db, session } = f.c;
    let path = dir.path().canonicalize().unwrap().join("team.sqlite3");
    drop(db);
    f.c = Client {
        dir,
        db: Ledger::open_existing(path).unwrap(),
        session,
    };
    let bytes = f.bytes();
    assert_eq!(f.record("propose", 28, proposal()), recorded());
    assert_eq!(f.record("review", 28, review(true)), recorded());
    assert_eq!(f.c.count("rule_trial_statements"), 2);
    assert_eq!(f.bytes(), bytes);
    assert_eq!(f.inspect(28), result);
    f.c.no_effect();
}

#[test]
fn an_explicit_objection_stays_distinct_from_an_absent_review() {
    let f = TrialFixture::new();
    f.propose();
    assert_eq!(f.inspect(24), held());
    assert_eq!(f.record("review", 25, review(false)), recorded());
    let opposed = f.inspect(25);
    assert_eq!(opposed["status"], "ok");
    assert_eq!(opposed["review"]["value"], false);
    assert_eq!(f.record("review", 26, review(true)), held());
    assert_eq!(f.inspect(26), opposed);
    println!("rule proof local-opposed {opposed}");
    f.c.no_effect();
}

#[test]
fn a_wrong_case_publication_or_intent_cannot_create_the_first_statement() {
    let f = TrialFixture::new();
    let mut wrong_case = f.context.clone();
    wrong_case["project"] = json!({"project_id":"team","room_id":"design","wiki":{
        "owner":"source","document":"deadline","case_id":"due-01","purpose":"plan"
    }});
    wrong_case["publication"] = json!(1);
    let mut wrong_revision = f.context.clone();
    wrong_revision["current_revision"] = json!(2);
    let mut wrong_device = f.context.clone();
    wrong_device["scope"]["device"] = json!("mac-b");
    let mut wrong_evidence = f.context.clone();
    wrong_evidence["scope"]["evidence"] = json!("not-observed");
    let mut self_review = f.context.clone();
    self_review["scope"]["reviewer"] = json!("viewer");
    let before = f.bytes();
    for context in [
        Value::Null,
        wrong_case,
        wrong_revision,
        wrong_device,
        wrong_evidence,
        self_review,
    ] {
        assert_eq!(
            f.call(f.actor("researcher"), "propose", 24, context, proposal()),
            held()
        );
    }
    for value in [
        json!({"cache.min_idle_days":7}),
        json!({"cache.min_idle_days":3,"delete":true}),
        json!({"cache.min_idle_days":3.0}),
        json!({"approve":true}),
    ] {
        let mut invalid = proposal();
        invalid["value"] = value;
        assert_eq!(f.record("propose", 24, invalid), held());
    }
    assert_eq!(f.bytes(), before);
    assert_eq!(f.inspect(24), held());
    f.c.no_effect();
}

#[test]
fn replayed_or_misattributed_reviews_cannot_supply_an_independent_statement() {
    let f = TrialFixture::new();
    f.propose();
    let before = f.bytes();
    assert_eq!(
        f.call(
            f.actor("researcher"),
            "review",
            25,
            f.context.clone(),
            review(true)
        ),
        held()
    );

    let mut reconnect = f.actor("reviewer");
    reconnect["session_id"] = json!("new-review-connection");
    assert_eq!(
        f.call(reconnect, "review", 25, f.context.clone(), review(true)),
        held()
    );

    let mut duplicate = review(true);
    duplicate["source"] = proposal()["source"].clone();
    assert_eq!(f.record("review", 25, duplicate), held());
    let mut out_of_order = review(true);
    out_of_order["sequence"] = proposal()["sequence"].clone();
    assert_eq!(f.record("review", 25, out_of_order), held());
    let mut unmeasured = review(true);
    unmeasured["measured_at"] = json!("");
    assert_eq!(f.record("review", 25, unmeasured), held());
    let mut other_epoch = f.context.clone();
    other_epoch["reviewer"]["appointment"]["epoch"] = json!(1);
    assert_eq!(
        f.call(f.actor("reviewer"), "review", 25, other_epoch, review(true)),
        held()
    );
    assert_eq!(f.bytes(), before);
    assert_eq!(f.inspect(25), held());
    assert_eq!(f.record("review", 25, review(true)), recorded());
    assert_eq!(f.inspect(25)["review"]["value"], true);
}

#[test]
fn one_changed_registration_grant_selection_or_mac_holds_the_pair() {
    let f = TrialFixture::new();
    f.accept();
    for (key, replacement) in [
        ("device", json!("mac-b")),
        ("registration", json!("phone-b")),
        ("grant", json!("c7-sharing-2")),
        ("selection", json!(10)),
        ("proposal", json!("another-trial")),
        ("evidence", json!("another-observation")),
    ] {
        let mut context = f.context.clone();
        context["scope"][key] = replacement;
        assert_eq!(f.inspect_with(27, context), held(), "{key}");
    }
    let mut parent = f.actor("owner");
    parent["device_id"] = json!("mac-b");
    parent["machine"] = json!("mac-b");
    assert_eq!(
        f.call(parent, "inspect", 27, f.context.clone(), Value::Null),
        held()
    );
    assert_eq!(f.inspect(27)["status"], "ok");
}

#[test]
fn revoked_roles_reads_and_replaced_publications_wholly_withhold_the_pair() {
    for invalidation in ["role", "grant", "publication"] {
        let mut f = TrialFixture::new();
        f.accept();
        match invalidation {
            "role" => {
                f.c.db
                    .fence_appointment(
                        &caller("viewer"),
                        "assign-c7-reviewer",
                        AppointmentFence::Offboard,
                        27,
                    )
                    .unwrap();
            }
            "grant" => {
                f.c.db
                    .revoke_wiki_access_at(
                        &caller("fixture-observation-source"),
                        "c7-peer-read",
                        27,
                    )
                    .unwrap();
            }
            _ => {
                f.c.db
                    .share_project_source(
                        &caller("fixture-observation-source"),
                        &f.project,
                        MemoryKind::Shared,
                        &f.source,
                        27,
                    )
                    .unwrap();
                let previous = f.context["publication"].as_i64().unwrap();
                assert_ne!(f.publication(), previous);
                let mut context = f.context.clone();
                context["publication"] = json!(f.publication());
                assert_eq!(f.inspect_with(29, context), held());
            }
        }
        assert_eq!(f.inspect(29), held(), "{invalidation}");
        assert_eq!(f.c.count("rule_trial_statements"), 2);
        f.c.no_effect();
    }
}

#[test]
fn an_expired_origin_blocks_even_an_unexpired_review() {
    let f = TrialFixture::new();
    f.accept();
    assert_eq!(f.inspect(59)["status"], "ok");
    assert_eq!(f.inspect(60), held());
    assert_eq!(f.record("review", 60, review(true)), held());
    assert_eq!(f.inspect(80), held());
    assert_eq!(f.c.count("rule_trial_statements"), 2);
}

#![cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use agent_collaboration_baseline::*;
use serde_json::{Value, json};
use std::fs;
use team_client::{Client, caller, run_at};

fn window(from: i64, until: i64) -> Window {
    Window { from, until }
}

fn context() -> Value {
    json!({
        "phase":"planning",
        "registration":{"id":"current-fixture","owner":"viewer","device":"mac-a","physical_id":"workspace",
                        "generation":1,"window":{"from":8,"until":190}},
        "consent":{"registration_id":"current-fixture","registration_generation":1,"generation":1,
                   "window":{"from":9,"until":175}}
    })
}

fn appoint_reviewer(c: &mut Client, id: &str, now: i64) -> AppointmentAuthority {
    c.db.appoint_team(
        &caller("viewer"),
        &AppointmentSpec {
            id: id.into(),
            role_id: "reviewer".into(),
            principal: "advisor".into(),
            connector: "link".into(),
            window: window(now, 170),
        },
        &VerifiedConnection::from_trusted_adapter(
            caller("advisor"),
            caller("link"),
            "mac-a",
            170,
            &["read", "propose"],
        ),
        0,
        now,
    )
    .unwrap()
}

struct Fixture {
    c: Client,
    plan: CacheCandidatePlan,
    project: ProjectScope,
    research: Value,
    review: Value,
}

impl Fixture {
    fn new() -> Self {
        let mut c = Client::new();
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
        c.db.create_role(
            &caller("viewer"),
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
        c.db.grant_wiki_access(
            &caller("source"),
            &WikiGrant {
                id: "review-source".into(),
                principal: "advisor".into(),
                scope: project.wiki.clone(),
                operation: WikiOperation::Read,
                window: window(9, 150),
            },
        )
        .unwrap();
        let a =
            c.db.appointment_status(&caller("viewer"), "assign-researcher")
                .unwrap()
                .authority;
        let b = appoint_reviewer(&mut c, "current-reviewer", 10);
        let writer = |actor: &str,
                      role: &str,
                      session: &str,
                      grant: &str,
                      appointment: AppointmentAuthority| {
            json!({
                "actor_id":actor,"role":role,"session_id":session,"grant_id":grant,"appointment":appointment,
                "device":"mac-a","physical_id":"workspace","window":{"from":10,"until":160}
            })
        };
        let plan = CacheCandidatePlan {
            registration: "current-fixture.1.1.9".into(),
            mac: "mac-a".into(),
            volume: "fixture-volume".into(),
            task: "fixture-current-input".into(),
            target: "schedule.md".into(),
            fingerprint: "fixture-fingerprint".into(),
            event: "fixture-use-current".into(),
            revision: 5,
            basis: "fixture-basis".into(),
            seq: 7,
        };
        Self {
            c,
            plan,
            project,
            research: writer("viewer", "researcher", "research-current", "g", a),
            review: writer("advisor", "reviewer", "review-current", "review-source", b),
        }
    }

    fn target(&self, source: Value) -> Value {
        let p = &self.project;
        json!({
            "plan":self.plan, "source":source,
            "project":{"project_id":p.project_id,"room_id":p.room_id,"wiki":{
                "owner":p.wiki.owner,"document":p.wiki.document,"case_id":p.wiki.case_id,"purpose":p.wiki.purpose
            }}
        })
    }

    fn snapshot(&self) -> Vec<u8> {
        fs::read(self.c.dir.path().join("team.sqlite3")).unwrap()
    }

    fn publication(&self, now: i64) -> team_bridge::CacheCandidateParentSource {
        let bytes = self.snapshot();
        let source = self
            .c
            .db
            .cache_candidate_parent_source(&caller("viewer"), &self.project, &self.plan, now)
            .unwrap();
        assert_eq!(self.snapshot(), bytes, "input lookup modified the ledger");
        source
    }

    fn parent(&self, writer: &Value) -> Value {
        let mut p = self.c.session.clone();
        p["protocol"] = json!("team.parent.c5.v1");
        p["actor_id"] = writer["actor_id"].clone();
        p["role_id"] = writer["role"].clone();
        p["session_id"] = writer["session_id"].clone();
        p["appointment_id"] = writer["appointment"]["appointment_id"].clone();
        p["valid_until"] = json!(160);
        p
    }

    fn call(
        &self,
        writer: &Value,
        action: &str,
        now: i64,
        context: Value,
        mut call: Value,
    ) -> Vec<Value> {
        let parent = self.parent(writer);
        let marker = json!({"protocol":"cottage.cache-candidate.v1","action":action});
        call["action"] = json!(action);
        let controls = json!({"sequence":1,"session_id":parent["session_id"],"now":now,"expected":marker,
                              "context":context,"call":call});
        run_at(self.c.dir.path(), &parent, &[controls], &[marker])
    }

    fn read(&self, writer: &Value, now: i64, publication: i64) -> Value {
        self.call(
            writer,
            "read",
            now,
            context(),
            json!({"target":self.target(json!({"evidence_id":publication})),"writer":writer}),
        )
        .remove(0)
    }

    fn deny_read(&self, writer: &Value, now: i64, publication: i64) {
        let bytes = self.snapshot();
        assert_eq!(
            self.read(writer, now, publication),
            json!({"status":"unavailable"})
        );
        assert_eq!(bytes, self.snapshot());
    }

    fn identical_republish(&mut self, now: i64) {
        let same = SourceObservation {
            document: "deadline".into(),
            revision: 2,
            observed_at: 7,
            effective: window(1, 500),
            body: "2026-12-27".into(),
        };
        self.c
            .db
            .share_project_source(
                &caller("source"),
                &self.project,
                MemoryKind::Shared,
                &same,
                now,
            )
            .unwrap();
    }
}

#[test]
fn current_projection_drives_existing_research_and_review_calls() {
    let f = Fixture::new();
    assert!(
        f.c.db
            .cache_candidate_parent_source(&caller("advisor"), &f.project, &f.plan, 11)
            .is_err()
    );
    let mut wrong_case = f.project.clone();
    wrong_case.room_id = "another-room-with-the-same-document".into();
    assert!(
        f.c.db
            .cache_candidate_parent_source(&caller("viewer"), &wrong_case, &f.plan, 11)
            .is_err()
    );
    let proof = f.publication(11);
    assert_eq!(proof.version.revision, 2);
    let a = f.read(&f.research, 11, proof.evidence_id);
    let b = f.read(&f.review, 11, proof.evidence_id);
    assert_eq!(a["status"], "ok");
    assert_eq!(b["status"], "ok");
    assert_eq!(a["receipt"]["role"], "researcher");
    assert_eq!(b["receipt"]["role"], "reviewer");
    assert_ne!(a["receipt"]["id"], b["receipt"]["id"]);
    assert_eq!(a["receipt"]["evidence_id"], proof.evidence_id);
    assert_eq!(b["receipt"]["evidence_id"], proof.evidence_id);
    assert_eq!(a["receipt"]["source_digest"], json!(proof.version.digest));
    let old=f.call(&f.research,"read",12,context(),json!({
        "target":f.target(json!({"revision":proof.version.revision,"digest":proof.version.digest})),"writer":f.research,
    }));
    assert_eq!(old, [a.clone()]);
    let mut mislabelled = f.review.clone();
    mislabelled["role"] = json!("researcher");
    f.deny_read(&mislabelled, 12, proof.evidence_id);
    let pair = json!({
        "researcher":f.research,"reviewer":f.review,"research_read_id":a["receipt"]["id"], "review_read_id":b["receipt"]["id"],
        "permission":{"generation":1,"window":{"from":10,"until":170}},"step":{"kind":"request"},
    });
    let target = f.target(json!({"evidence_id":proof.evidence_id}));
    let opinion = f.call(
        &f.research,
        "opinion",
        13,
        context(),
        json!({"target":target,"writer":f.research,
                     "read_id":a["receipt"]["id"],"value":{"forecastBytes":4096}}),
    );
    assert_eq!(opinion[0]["status"], "ok");
    let result = f.call(
        &f.research,
        "consult",
        14,
        context(),
        json!({"target":target,"input":pair}),
    );
    assert_eq!(result[0]["consultation"]["stage"], "requested");
    assert_eq!(f.c.count("cache_candidate_reads"), 2);
    assert_eq!(f.c.count("cache_candidate_opinions"), 1);
    f.c.no_effect();
    println!(
        "input proof {}",
        json!({"publication":proof.evidence_id,"source_revision":proof.version.revision,
                       "research_read":a["receipt"]["id"],"review_read":b["receipt"]["id"],
                       "consultation":result[0]["consultation"]["receipt"]["id"]})
    );
}

#[test]
fn current_scope_never_guesses_missing_grants_source_or_device() {
    let mut f = Fixture::new();
    let p = f.publication(11);
    let bytes = f.snapshot();
    assert_eq!(
        f.call(
            &f.review,
            "read",
            11,
            Value::Null,
            json!({"target":f.target(json!({"evidence_id":p.evidence_id})),"writer":f.review})
        ),
        [json!({"status":"unavailable"})]
    );
    let mut expired = context();
    expired["consent"]["window"]["until"] = json!(11);
    assert_eq!(
        f.call(
            &f.review,
            "read",
            11,
            expired,
            json!({"target":f.target(json!({"evidence_id":p.evidence_id})),"writer":f.review})
        ),
        [json!({"status":"unavailable"})]
    );
    let mut reissued = context();
    reissued["consent"]["generation"] = json!(2);
    assert_eq!(
        f.call(
            &f.review,
            "read",
            11,
            reissued,
            json!({"target":f.target(json!({"evidence_id":p.evidence_id})),"writer":f.review})
        ),
        [json!({"status":"unavailable"})]
    );
    assert_eq!(f.snapshot(), bytes);

    let mut other_device = f.review.clone();
    other_device["physical_id"] = json!("different-physical-mac");
    f.deny_read(&other_device, 12, p.evidence_id);
    f.deny_read(&f.review, 12, p.evidence_id + 10_000);

    f.c.db
        .grant_wiki_access(
            &caller("source"),
            &WikiGrant {
                id: "second-review-source".into(),
                principal: "advisor".into(),
                scope: f.project.wiki.clone(),
                operation: WikiOperation::Read,
                window: window(12, 150),
            },
        )
        .unwrap();
    let mut overbroad = f.review.clone();
    overbroad.as_object_mut().unwrap().remove("grant_id");
    let before = f.snapshot();
    assert!(
        f.call(
            &overbroad,
            "read",
            12,
            context(),
            json!({"target":f.target(json!({"evidence_id":p.evidence_id})),"writer":overbroad})
        )
        .is_empty()
    );
    assert_eq!(f.snapshot(), before);
    let competing = SourceObservation {
        document: "deadline".into(),
        revision: 2,
        observed_at: 13,
        effective: window(13, 150),
        body: "conflicting synthetic source".into(),
    };
    f.c.db.record_source(&caller("source"), &competing).unwrap();
    f.c.db
        .share_project_source(
            &caller("source"),
            &f.project,
            MemoryKind::Shared,
            &competing,
            13,
        )
        .unwrap();
    let before = f.snapshot();
    assert!(
        f.c.db
            .cache_candidate_parent_source(&caller("viewer"), &f.project, &f.plan, 13)
            .is_err()
    );
    assert_eq!(f.snapshot(), before);
    f.deny_read(&f.review, 13, p.evidence_id);
    assert_eq!(f.c.count("cache_candidate_reads"), 0);
    f.c.no_effect();
}

#[test]
fn resume_does_not_accept_identical_publication_or_same_actor_replacement() {
    let mut f = Fixture::new();
    let old = f.publication(11);
    let before = f.read(&f.review, 11, old.evidence_id);
    assert_eq!(before["status"], "ok");
    f.identical_republish(12);
    let next = f.publication(12);
    assert_eq!(old.version, next.version);
    assert_ne!(old.evidence_id, next.evidence_id);
    f.deny_read(&f.review, 12, old.evidence_id);
    f.c.db
        .revoke_wiki_access_at(&caller("source"), "review-source", 13)
        .unwrap();
    f.deny_read(&f.review, 13, next.evidence_id);
    f.c.db
        .grant_wiki_access(
            &caller("source"),
            &WikiGrant {
                id: "new-review-source".into(),
                principal: "advisor".into(),
                scope: f.project.wiki.clone(),
                operation: WikiOperation::Read,
                window: window(14, 150),
            },
        )
        .unwrap();
    let mut fresh = f.review.clone();
    fresh["grant_id"] = json!("new-review-source");
    f.deny_read(&f.review, 14, next.evidence_id);

    let cutoff =
        f.c.db
            .fence_appointment(
                &caller("viewer"),
                "current-reviewer",
                AppointmentFence::Offboard,
                15,
            )
            .unwrap();
    f.c.db
        .acknowledge_appointment_connector(&caller("link"), &cutoff, 15)
        .unwrap();
    let new_authority = appoint_reviewer(&mut f.c, "current-reviewer-replacement", 16);
    f.deny_read(&fresh, 16, next.evidence_id);
    fresh["appointment"] = json!(new_authority);
    fresh["session_id"] = json!("new-current-review-session");
    let accepted = f.read(&fresh, 16, next.evidence_id);
    assert_eq!(accepted["status"], "ok");
    assert_eq!(accepted["receipt"]["author"], before["receipt"]["author"]);
    assert_ne!(accepted["receipt"]["id"], before["receipt"]["id"]);
    assert_eq!(accepted["receipt"]["evidence_id"], next.evidence_id);
    let value=f.call(&fresh,"opinion",17,context(),json!({
        "target":f.target(json!({"evidence_id":next.evidence_id})),"writer":fresh,
        "read_id":before["receipt"]["id"],"value":{"vote":"disagree","reason":"Candidate is still in use"},
    }));
    assert_eq!(value, [json!({"status":"unavailable"})]);
    assert_eq!(f.c.count("cache_candidate_reads"), 2);
    assert_eq!(f.c.count("cache_candidate_opinions"), 0);
    f.c.no_effect();
    println!(
        "resume proof {}",
        json!({"old_source":old.evidence_id,"current_source":next.evidence_id,
                         "same_source_version":true,"old_read":before["receipt"]["id"],
                         "current_read":accepted["receipt"]["id"]})
    );
}

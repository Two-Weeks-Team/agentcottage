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

    fn owner(&self) -> Value {
        let mut p = self.c.session.clone();
        p["protocol"] = json!("team.parent.c5.v1");
        p["valid_until"] = json!(160);
        p
    }

    fn lookup(&self) -> Value {
        let mut target = self.target(Value::Null);
        target.as_object_mut().unwrap().remove("source");
        target
    }

    /// The planning parent's own source request. An empty result means the
    /// child ended the channel without answering.
    fn pin_as(&self, parent: &Value, now: i64, context: Value, target: Value) -> Vec<Value> {
        let marker = json!({"protocol":"cottage.cache-candidate.v1","action":"source"});
        let controls = json!({"sequence":1,"session_id":parent["session_id"],"now":now,"expected":marker,
                              "context":context,"call":{"action":"source","target":target}});
        let bytes = self.snapshot();
        let reply = run_at(self.c.dir.path(), parent, &[controls], &[marker]);
        assert_eq!(self.snapshot(), bytes, "a source request wrote the ledger");
        reply
    }

    fn pin(&self, now: i64) -> Value {
        self.pin_as(&self.owner(), now, context(), self.lookup())
            .remove(0)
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
    assert_eq!(old, std::slice::from_ref(&a));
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

// Split the existing parent's read-only preflight from the product write so
// the legitimate publisher can commit in between. No timing or daemon hook.
#[test]
fn product_write_must_not_read_a_republication_seen_after_preflight() {
    let mut f = Fixture::new();
    let before = f.publication(11);
    let actor = caller("viewer");
    let writer =
        f.c.db
            .appointment_status(&actor, "assign-researcher")
            .unwrap()
            .authority;
    let plan = f.plan.clone();
    let project = f.project.clone();
    let context = CacheCandidateReadContext {
        plan: &plan,
        project: &project,
        source: before.version,
        actor: &actor,
        appointment: &writer,
        grant_id: "g",
        device: "mac-a",
        physical_id: "workspace",
        session: "research-current",
        session_window: window(10, 160),
        now: 12,
    };
    f.identical_republish(12);
    let after = f.publication(12);
    assert_eq!(before.version, after.version);
    assert_ne!(before.evidence_id, after.evidence_id);
    let result =
        f.c.db
            .read_cache_candidate_for_publication(Some(&context), Some(before.evidence_id))
            .unwrap();
    println!(
        "republication before={} after={} read={:?}",
        before.evidence_id,
        after.evidence_id,
        result.as_ref().map(|r| r.receipt.evidence_id)
    );
    assert!(
        result.is_none(),
        "old pinned request wrote the new publication"
    );
    assert_eq!(f.c.count("cache_candidate_reads"), 0);
}

fn write_context<'a>(
    plan: &'a CacheCandidatePlan,
    project: &'a ProjectScope,
    source: SourceVersion,
    owner: &'a FixtureCaller,
    writer: &'a AppointmentAuthority,
    now: i64,
) -> CacheCandidateReadContext<'a> {
    CacheCandidateReadContext {
        plan,
        project,
        source,
        actor: owner,
        appointment: writer,
        grant_id: "g",
        device: "mac-a",
        physical_id: "workspace",
        session: "research-current",
        session_window: window(10, 160),
        now,
    }
}

fn prepare_payload(
    plan: &CacheCandidatePlan,
    read: &CacheCandidateReadReceipt,
) -> (CacheCandidateCloseBinding, CacheCandidateMlContribution) {
    (
        CacheCandidateCloseBinding {
            execution: "same-source-execution".into(),
            executor: "fixture-executor".into(),
            session_digest: [3; 32],
            phone_row: CacheCandidatePhoneRow {
                offer: "fixture-offer".into(),
                index: 0,
                selection: "a".repeat(64),
            },
        },
        CacheCandidateMlContribution {
            evidence_id: "synthetic-ml-forecast".into(),
            plan: plan.clone(),
            seen_basis: plan.basis.clone(),
            author: read.author.clone(),
            role: "owner".into(),
            session_digest: read.session_digest,
            value: CacheCandidateOpinion::Forecast {
                forecast_bytes: 4096,
            },
            at_ms: 100,
        },
    )
}

#[test]
fn opinion_and_prepare_compare_the_requested_publication_even_with_a_current_receipt() {
    let mut f = Fixture::new();
    let old = f.publication(11);
    let actor = caller("viewer");
    let authority =
        f.c.db
            .appointment_status(&actor, "assign-researcher")
            .unwrap()
            .authority;
    let plan = f.plan.clone();
    let project = f.project.clone();
    let ctx = write_context(&plan, &project, old.version, &actor, &authority, 12);
    f.identical_republish(12);
    let current = f.publication(12);
    assert_eq!(old.version, current.version);
    let receipt =
        f.c.db
            .read_cache_candidate_for_publication(Some(&ctx), Some(current.evidence_id))
            .unwrap()
            .unwrap()
            .receipt;
    let value = CacheCandidateOpinion::Forecast {
        forecast_bytes: 4096,
    };
    assert!(
        f.c.db
            .record_cache_candidate_opinion_for_publication(
                Some(&ctx),
                receipt.id,
                value,
                Some(old.evidence_id)
            )
            .unwrap()
            .is_none()
    );
    assert_eq!(f.c.count("cache_candidate_opinions"), 0);
    let opinion =
        f.c.db
            .record_cache_candidate_opinion_for_publication(
                Some(&ctx),
                receipt.id,
                value,
                Some(current.evidence_id),
            )
            .unwrap();
    assert!(opinion.is_some());
    assert_eq!(
        f.c.db
            .record_cache_candidate_opinion_for_publication(
                Some(&ctx),
                receipt.id,
                value,
                Some(current.evidence_id)
            )
            .unwrap(),
        opinion
    );
    assert_eq!(f.c.count("cache_candidate_opinions"), 1);

    let (binding, ml) = prepare_payload(&plan, &receipt);
    let picks = [CacheCandidateCloseSelection {
        context: &ctx,
        read_id: receipt.id,
        ml: &ml,
    }];
    let prepare = CacheCandidateClosePreparation {
        plan: &plan,
        binding: &binding,
        selections: &picks,
        now: 12,
    };
    assert!(
        !f.c.db
            .prepare_cache_candidate_close_for_publication(Some(&prepare), Some(old.evidence_id))
            .unwrap()
    );
    assert_eq!(f.c.count("cache_candidate_close_seals"), 0);
    assert!(
        f.c.db
            .prepare_cache_candidate_close_for_publication(
                Some(&prepare),
                Some(current.evidence_id)
            )
            .unwrap()
    );
    assert!(
        f.c.db
            .prepare_cache_candidate_close_for_publication(
                Some(&prepare),
                Some(current.evidence_id)
            )
            .unwrap()
    );
    assert_eq!(f.c.count("cache_candidate_close_seals"), 1);
    assert_eq!(f.c.count("cache_candidate_close_links"), 1);
    f.c.no_effect();
}

fn prepared_close_fixture() -> (
    Fixture,
    team_bridge::CacheCandidateParentSource,
    CacheCandidateCommittedClose,
) {
    let mut f = Fixture::new();
    let publication = f.publication(11);
    let actor = caller("viewer");
    let authority =
        f.c.db
            .appointment_status(&actor, "assign-researcher")
            .unwrap()
            .authority;
    let plan = f.plan.clone();
    let project = f.project.clone();
    let ctx = write_context(&plan, &project, publication.version, &actor, &authority, 12);
    let read =
        f.c.db
            .read_cache_candidate_for_publication(Some(&ctx), Some(publication.evidence_id))
            .unwrap()
            .unwrap()
            .receipt;
    let (binding, ml) = prepare_payload(&plan, &read);
    f.c.db
        .record_cache_candidate_opinion_for_publication(
            Some(&ctx),
            read.id,
            ml.value,
            Some(publication.evidence_id),
        )
        .unwrap()
        .unwrap();
    let picks = [CacheCandidateCloseSelection {
        context: &ctx,
        read_id: read.id,
        ml: &ml,
    }];
    assert!(
        f.c.db
            .prepare_cache_candidate_close_for_publication(
                Some(&CacheCandidateClosePreparation {
                    plan: &plan,
                    binding: &binding,
                    selections: &picks,
                    now: 12
                }),
                Some(publication.evidence_id)
            )
            .unwrap()
    );
    let close = CacheCandidateCommittedClose {
        id: "fixture-ac-close".into(),
        plan,
        binding,
        evidence_ids: vec![ml.evidence_id],
        closed_at_ms: 110,
    };
    (f, publication, close)
}

fn close_bridge(
    f: &Fixture,
    parent: &Value,
    action: &str,
    now: i64,
    mut current: Value,
    target: Value,
    close: &CacheCandidateCommittedClose,
) -> Vec<Value> {
    let marker = json!({"protocol":"cottage.cache-candidate.v1","action":action});
    current["phase"] = json!("closed");
    let control = json!({
        "sequence":1,"session_id":parent["session_id"],"now":now,"expected":marker,
        "context":current,"call":{"action":action,"target":target,"close":close}
    });
    run_at(f.c.dir.path(), parent, &[control], &[marker])
}

#[test]
fn both_close_claim_forms_bind_to_the_current_sealed_publication() {
    let (mut pending, first, close) = prepared_close_fixture();
    let version = json!({"revision":first.version.revision,"digest":first.version.digest});
    let pinned = json!({"evidence_id":first.evidence_id});
    let unavailable = [json!({"status":"unavailable"})];
    pending.identical_republish(14);
    let replacement = pending.publication(15);
    assert_eq!(first.version, replacement.version);
    assert_ne!(first.evidence_id, replacement.evidence_id);
    let before = pending.snapshot();
    for claim in [
        version.clone(),
        pinned.clone(),
        json!({"evidence_id":replacement.evidence_id}),
    ] {
        assert_eq!(
            close_bridge(
                &pending,
                &pending.owner(),
                "confirm_close",
                15,
                context(),
                pending.target(claim),
                &close
            ),
            unavailable
        );
    }
    assert!(
        !pending
            .c
            .db
            .confirm_cache_candidate_close(Some(&close))
            .unwrap()
    );
    assert_eq!(before, pending.snapshot());
    pending.c.no_effect();

    for claim in [version, pinned] {
        let (f, _, close) = prepared_close_fixture();
        let parent = f.owner();
        let target = f.target(claim);
        let call = |owner, current| {
            close_bridge(
                &f,
                owner,
                "confirm_close",
                13,
                current,
                target.clone(),
                &close,
            )
        };
        let before = f.snapshot();
        let mut wrong_physical = context();
        wrong_physical["registration"]["physical_id"] = json!("other-physical");
        let mut other_parent = parent.clone();
        other_parent["physical_id"] = json!("other-physical");
        assert_eq!(call(&other_parent, wrong_physical), unavailable);
        assert_eq!(before, f.snapshot());
        let ok = [json!({"status":"ok"})];
        assert_eq!(call(&parent, context()), ok);
        let confirmed = f.snapshot();
        assert_eq!(call(&parent, context()), ok);
        assert_eq!(confirmed, f.snapshot());
        f.c.no_effect();
    }
}

#[test]
fn close_receipt_reports_only_an_exact_stored_close_after_reconnect() {
    for committed in [false, true] {
        let (mut f, publication, close) = prepared_close_fixture();
        let original = json!({"evidence_id":publication.evidence_id});
        let target = f.target(original.clone());
        if committed {
            // A complete write, then the parent loses its response. The
            // next call below opens a new child on the same enrolled file.
            assert_eq!(
                close_bridge(
                    &f,
                    &f.owner(),
                    "confirm_close",
                    13,
                    context(),
                    target.clone(),
                    &close
                ),
                [json!({"status":"ok"})]
            );
        }
        f.identical_republish(14);
        let replacement = f.publication(15);
        let mut reconnected = f.owner();
        reconnected["session_id"] = json!("reconnected-owner");
        let before = f.snapshot();
        let unavailable = [json!({"status":"unavailable"})];
        assert_eq!(
            close_bridge(
                &f,
                &reconnected,
                "confirm_close",
                15,
                context(),
                target.clone(),
                &close
            ),
            unavailable
        );
        let stored = if committed { "recorded" } else { "unavailable" };
        for tick in [15, 16] {
            assert_eq!(
                close_bridge(
                    &f,
                    &reconnected,
                    "close_receipt",
                    tick,
                    context(),
                    target.clone(),
                    &close
                ),
                [json!({"status":stored})]
            );
        }
        for wrong_source in [
            json!({"evidence_id":replacement.evidence_id}),
            json!({"revision":publication.version.revision,"digest":publication.version.digest}),
            json!({"evidence_id":-1}),
        ] {
            assert_eq!(
                close_bridge(
                    &f,
                    &reconnected,
                    "close_receipt",
                    16,
                    context(),
                    f.target(wrong_source),
                    &close
                ),
                unavailable
            );
        }
        let mut wrong_target = target.clone();
        wrong_target["project"]["room_id"] = json!("other-room");
        assert_eq!(
            close_bridge(
                &f,
                &reconnected,
                "close_receipt",
                16,
                context(),
                wrong_target,
                &close
            ),
            unavailable
        );
        let mut wrong_close = close.clone();
        wrong_close.closed_at_ms += 1;
        for bad in [
            &wrong_close,
            &CacheCandidateCommittedClose {
                id: "other-close".into(),
                ..close.clone()
            },
        ] {
            assert_eq!(
                close_bridge(
                    &f,
                    &reconnected,
                    "close_receipt",
                    16,
                    context(),
                    target.clone(),
                    bad
                ),
                unavailable
            );
        }
        let mut renewed = context();
        renewed["registration"]["generation"] = json!(2);
        renewed["consent"]["registration_generation"] = json!(2);
        let mut consent = context();
        consent["consent"]["generation"] = json!(2);
        let mut expired = context();
        expired["consent"]["window"]["until"] = json!(16);
        let mut physical = context();
        physical["registration"]["physical_id"] = json!("other-physical");
        let mut owner_elsewhere = reconnected.clone();
        owner_elsewhere["physical_id"] = json!("other-physical");
        let mut outsider = reconnected.clone();
        outsider["actor_id"] = json!("someone-else");
        for (parent, current) in [
            (&reconnected, renewed),
            (&reconnected, consent),
            (&reconnected, expired),
            (&owner_elsewhere, physical),
            (&outsider, context()),
        ] {
            assert_eq!(
                close_bridge(
                    &f,
                    parent,
                    "close_receipt",
                    16,
                    current,
                    target.clone(),
                    &close
                ),
                unavailable
            );
        }
        assert_eq!(before, f.snapshot());
        f.c.no_effect();

        if committed {
            f.c.db
                .revoke_wiki_access_at(&caller("source"), "g", 17)
                .unwrap();
            f.c.db
                .grant_wiki_access(
                    &caller("source"),
                    &WikiGrant {
                        id: "replacement-owner-read".into(),
                        principal: "viewer".into(),
                        scope: f.project.wiki.clone(),
                        operation: WikiOperation::Read,
                        window: window(17, 150),
                    },
                )
                .unwrap();
            let revoked = f.snapshot();
            assert_eq!(
                close_bridge(
                    &f,
                    &reconnected,
                    "close_receipt",
                    18,
                    context(),
                    target,
                    &close
                ),
                unavailable
            );
            assert_eq!(revoked, f.snapshot());
            f.c.no_effect();
        }
    }
}

#[test]
fn close_receipt_is_held_after_the_original_publication_is_fenced() {
    let (mut f, first, close) = prepared_close_fixture();
    let parent = f.owner();
    let target = f.target(json!({"evidence_id":first.evidence_id}));
    assert_eq!(
        close_bridge(
            &f,
            &parent,
            "confirm_close",
            13,
            context(),
            target.clone(),
            &close
        ),
        [json!({"status":"ok"})]
    );
    assert_eq!(
        close_bridge(
            &f,
            &parent,
            "close_receipt",
            13,
            context(),
            target.clone(),
            &close
        ),
        [json!({"status":"recorded"})]
    );
    let source = SourceObservation {
        document: "deadline".into(),
        revision: first.version.revision + 1,
        observed_at: 14,
        effective: window(14, 150),
        body: "2026-12-28".into(),
    };
    f.c.db.record_source(&caller("source"), &source).unwrap();
    f.c.db
        .correct_project_source(
            &caller("source"),
            &f.project,
            first.version.revision,
            &source,
            14,
        )
        .unwrap();
    let cutoff = f.snapshot();
    assert_eq!(
        close_bridge(&f, &parent, "close_receipt", 15, context(), target, &close),
        [json!({"status":"unavailable"})]
    );
    assert_eq!(cutoff, f.snapshot());
}

#[test]
fn confirm_rejects_a_replaced_publication_and_a_seal_from_another_publication() {
    for renew_before_confirm in [false, true] {
        let mut f = Fixture::new();
        let original = f.publication(11);
        let actor = caller("viewer");
        let authority =
            f.c.db
                .appointment_status(&actor, "assign-researcher")
                .unwrap()
                .authority;
        let plan = f.plan.clone();
        let project = f.project.clone();
        let ctx = write_context(&plan, &project, original.version, &actor, &authority, 12);
        let read =
            f.c.db
                .read_cache_candidate_for_publication(Some(&ctx), Some(original.evidence_id))
                .unwrap()
                .unwrap()
                .receipt;
        let (binding, ml) = prepare_payload(&plan, &read);
        f.c.db
            .record_cache_candidate_opinion_for_publication(
                Some(&ctx),
                read.id,
                ml.value,
                Some(original.evidence_id),
            )
            .unwrap()
            .unwrap();
        let picks = [CacheCandidateCloseSelection {
            context: &ctx,
            read_id: read.id,
            ml: &ml,
        }];
        assert!(
            f.c.db
                .prepare_cache_candidate_close_for_publication(
                    Some(&CacheCandidateClosePreparation {
                        plan: &plan,
                        binding: &binding,
                        selections: &picks,
                        now: 12,
                    }),
                    Some(original.evidence_id)
                )
                .unwrap()
        );
        let close = CacheCandidateCommittedClose {
            id: "synthetic-commit".into(),
            plan,
            binding,
            evidence_ids: vec![ml.evidence_id],
            closed_at_ms: 110,
        };
        let scope = |id| {
            Some(CacheCandidateClosePublication {
                owner: &actor,
                project: &project,
                evidence_id: id,
                now: 14,
            })
        };
        if renew_before_confirm {
            f.identical_republish(13);
            let next = f.publication(14);
            assert_eq!(original.version, next.version);
            assert!(
                !f.c.db
                    .confirm_cache_candidate_close_for_publication(
                        Some(&close),
                        scope(original.evidence_id)
                    )
                    .unwrap()
            );
            assert!(
                !f.c.db
                    .confirm_cache_candidate_close_for_publication(
                        Some(&close),
                        scope(next.evidence_id)
                    )
                    .unwrap()
            );
        } else {
            assert!(
                f.c.db
                    .confirm_cache_candidate_close_for_publication(
                        Some(&close),
                        scope(original.evidence_id)
                    )
                    .unwrap()
            );
            assert!(
                f.c.db
                    .confirm_cache_candidate_close_for_publication(
                        Some(&close),
                        scope(original.evidence_id)
                    )
                    .unwrap()
            );
        }
        let db = rusqlite::Connection::open_with_flags(
            f.c.dir.path().join("team.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let stored: Option<String> = db
            .query_row(
                "SELECT close_id FROM cache_candidate_close_seals",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            stored.as_deref(),
            (!renew_before_confirm).then_some("synthetic-commit")
        );
        f.c.no_effect();
    }
}

#[test]
fn shared_source_withdrawal_and_registration_reissue_preserve_parent_boundaries() {
    let mut f = Fixture::new();
    let source = f.publication(11);
    let first = f.read(&f.research, 11, source.evidence_id);
    assert_eq!(first["status"], "ok");
    assert_eq!(f.read(&f.research, 12, source.evidence_id), first);

    let mut reregistered = context();
    reregistered["registration"]["generation"] = json!(2);
    reregistered["consent"]["registration_generation"] = json!(2);
    let old = f.target(json!({"evidence_id":source.evidence_id}));
    let bytes = f.snapshot();
    assert_eq!(
        f.call(
            &f.research,
            "read",
            13,
            reregistered.clone(),
            json!({"target":old,"writer":f.research})
        ),
        [json!({"status":"unavailable"})]
    );
    assert_eq!(f.snapshot(), bytes);

    let mut next = old;
    next["plan"]["registration"] = json!("current-fixture.2.1.9");
    next["plan"]["event"] = json!("fixture-new-registration");
    let mut writer = f.research.clone();
    writer["session_id"] = json!("research-reregistered");
    let accepted = f.call(
        &writer,
        "read",
        14,
        reregistered.clone(),
        json!({"target":next,"writer":writer}),
    );
    assert_eq!(accepted[0]["status"], "ok");
    assert_ne!(accepted[0]["receipt"]["id"], first["receipt"]["id"]);
    assert_eq!(accepted[0]["receipt"]["evidence_id"], source.evidence_id);

    f.c.db
        .forget_project_memory(&caller("source"), &f.project, 15)
        .unwrap();
    let bytes = f.snapshot();
    assert_eq!(
        f.call(
            &writer,
            "read",
            16,
            reregistered,
            json!({"target":next,"writer":writer})
        ),
        [json!({"status":"unavailable"})]
    );
    f.deny_read(&f.research, 16, source.evidence_id);
    assert_eq!(f.snapshot(), bytes);
    assert_eq!(f.c.count("cache_candidate_reads"), 2);
    f.c.no_effect();
}

#[test]
fn planning_parent_pins_the_current_publication_through_the_bridge() {
    let mut f = Fixture::new();
    let pin = f.pin(11);
    let direct = f.publication(11);
    assert_eq!(
        pin,
        json!({"status":"ok","publication":{"evidence_id":direct.evidence_id,
               "version":{"revision":direct.version.revision,"digest":direct.version.digest}}})
    );
    assert_eq!(f.pin(12), pin, "a repeated request must give the same pin");
    let id = pin["publication"]["evidence_id"].as_i64().unwrap();
    let read = f.read(&f.research, 12, id);
    assert_eq!(read["status"], "ok");
    assert_eq!(read["receipt"]["evidence_id"], id);
    assert_eq!(
        read["receipt"]["source_digest"],
        pin["publication"]["version"]["digest"]
    );

    let unavailable = [json!({"status":"unavailable"})];
    let owner = f.owner();
    let researcher = f.parent(&f.research);
    let reviewer = f.parent(&f.review);
    assert_eq!(
        f.pin_as(&researcher, 13, context(), f.lookup()),
        unavailable
    );
    assert_eq!(f.pin_as(&reviewer, 13, context(), f.lookup()), unavailable);
    let mut not_owner = owner.clone();
    not_owner["actor_id"] = json!("advisor");
    assert_eq!(f.pin_as(&not_owner, 13, context(), f.lookup()), unavailable);
    for phase in ["closing", "closed", "held", "cancelled"] {
        let mut later = context();
        later["phase"] = json!(phase);
        assert_eq!(
            f.pin_as(&owner, 13, later, f.lookup()),
            unavailable,
            "{phase}"
        );
    }
    assert_eq!(f.pin_as(&owner, 13, Value::Null, f.lookup()), unavailable);
    let mut device = context();
    device["registration"]["physical_id"] = json!("another-workspace");
    assert_eq!(f.pin_as(&owner, 13, device, f.lookup()), unavailable);
    let mut reissued = context();
    reissued["registration"]["generation"] = json!(2);
    reissued["consent"]["registration_generation"] = json!(2);
    assert_eq!(f.pin_as(&owner, 13, reissued, f.lookup()), unavailable);
    let mut other_plan = f.lookup();
    other_plan["plan"]["registration"] = json!("current-fixture.1.2.9");
    assert_eq!(f.pin_as(&owner, 13, context(), other_plan), unavailable);
    let mut other_mac = f.lookup();
    other_mac["plan"]["mac"] = json!("mac-b");
    assert_eq!(f.pin_as(&owner, 13, context(), other_mac), unavailable);
    let mut other_case = f.lookup();
    other_case["project"]["room_id"] = json!("another-room-with-the-same-document");
    assert_eq!(f.pin_as(&owner, 13, context(), other_case), unavailable);
    let mut other_target = f.lookup();
    other_target["plan"]["target"] = json!("another.md");
    assert_eq!(f.pin_as(&owner, 13, context(), other_target), unavailable);
    let mut blank = f.lookup();
    blank["plan"]["basis"] = json!(" ");
    assert_eq!(f.pin_as(&owner, 13, context(), blank), unavailable);
    // The request cannot propose its own source; such a frame ends the channel.
    let mut claimed = f.lookup();
    claimed["source"] = json!({"evidence_id":id});
    assert!(f.pin_as(&owner, 13, context(), claimed).is_empty());

    // An identical republication gets a new ID. The old pin now holds.
    f.identical_republish(14);
    let renewed = f.pin(15);
    let renewed_id = renewed["publication"]["evidence_id"].as_i64().unwrap();
    assert_ne!(renewed_id, id);
    assert_eq!(
        renewed["publication"]["version"],
        pin["publication"]["version"]
    );
    f.deny_read(&f.research, 15, id);
    f.deny_read(&f.review, 15, id);
    assert_eq!(f.read(&f.review, 16, renewed_id)["status"], "ok");

    // A withdrawn source gives no pin at all.
    f.c.db
        .forget_project_memory(&caller("source"), &f.project, 17)
        .unwrap();
    assert_eq!(f.pin_as(&owner, 18, context(), f.lookup()), unavailable);
    assert_eq!(f.c.count("cache_candidate_reads"), 2);
    f.c.no_effect();
}

#[test]
fn a_sealed_plan_is_never_pinned_again() {
    let mut f = Fixture::new();
    let pin = f.pin(11);
    let id = pin["publication"]["evidence_id"].as_i64().unwrap();
    let source = f.publication(11);
    let actor = caller("viewer");
    let authority =
        f.c.db
            .appointment_status(&actor, "assign-researcher")
            .unwrap()
            .authority;
    let plan = f.plan.clone();
    let project = f.project.clone();
    let ctx = write_context(&plan, &project, source.version, &actor, &authority, 12);
    let read =
        f.c.db
            .read_cache_candidate_for_publication(Some(&ctx), Some(id))
            .unwrap()
            .unwrap()
            .receipt;
    let (binding, ml) = prepare_payload(&plan, &read);
    f.c.db
        .record_cache_candidate_opinion_for_publication(Some(&ctx), read.id, ml.value, Some(id))
        .unwrap()
        .unwrap();
    let picks = [CacheCandidateCloseSelection {
        context: &ctx,
        read_id: read.id,
        ml: &ml,
    }];
    assert!(
        f.c.db
            .prepare_cache_candidate_close_for_publication(
                Some(&CacheCandidateClosePreparation {
                    plan: &plan,
                    binding: &binding,
                    selections: &picks,
                    now: 12,
                }),
                Some(id)
            )
            .unwrap()
    );
    let unavailable = [json!({"status":"unavailable"})];
    assert_eq!(f.pin_as(&f.owner(), 13, context(), f.lookup()), unavailable);
    // Not even after an identical republication, with a new task revision
    // under the same event, or for the same task under a new event.
    f.identical_republish(14);
    assert_eq!(f.pin_as(&f.owner(), 15, context(), f.lookup()), unavailable);
    let mut same_event = f.lookup();
    same_event["plan"]["revision"] = json!(6);
    assert_eq!(f.pin_as(&f.owner(), 15, context(), same_event), unavailable);
    let mut same_task = f.lookup();
    same_task["plan"]["event"] = json!("fixture-use-current-again");
    assert_eq!(f.pin_as(&f.owner(), 15, context(), same_task), unavailable);
    let mut next = f.lookup();
    next["plan"]["event"] = json!("fixture-next-plan");
    next["plan"]["task"] = json!("fixture-next-task");
    assert_eq!(f.pin_as(&f.owner(), 15, context(), next)[0]["status"], "ok");
    assert_eq!(f.c.count("cache_candidate_close_seals"), 1);
    f.c.no_effect();
}

#[test]
fn pinned_publications_do_not_leave_stale_c9_samples() {
    let mut f = Fixture::new();
    let old = f.publication(11);
    let measured = |fixture: &Fixture, id: i64, now: i64, at: &str| {
        let parent = fixture.parent(&fixture.research);
        let marker = json!({"protocol":"cottage.cache-candidate.v1","action":"read"});
        let frame = json!({"sequence":1,"session_id":parent["session_id"],"now":now,
            "expected":marker,"context":context(),
            "call":{"action":"read","target":fixture.target(json!({"evidence_id":id})),"writer":fixture.research},
            "measurement":{"device_id":"mac-a","measured_at":at,"retain_until":100}});
        run_at(fixture.c.dir.path(), &parent, &[frame], &[marker]).remove(0)
    };
    assert_eq!(
        measured(&f, old.evidence_id, 11, "2030-01-01T00:00:11Z")["status"],
        "ok"
    );
    let page = |fixture: &Fixture, now: i64| {
        let mut parent = fixture.c.session.clone();
        parent["device_id"] = json!("phone");
        parent["session_id"] = json!("c9-pinned-reader");
        let marker = json!({"protocol":"cottage.cache-readback.v1"});
        let roster = json!({"actors":[["viewer",11]],"cases":[["due-01",21]]});
        let frame = json!({"sequence":1,"session_id":parent["session_id"],"now":now,"expected":marker,
            "context":{"registration":{"id":"cafe-pinned","owner":"viewer","reader_device":"phone","source_device":"mac-a",
                       "physical_id":"workspace","window":{"from":8,"until":175},"generation":1,"roster":roster},
                       "current":roster,"consent":{"registration_id":"cafe-pinned","window":{"from":9,"until":175}},
                       "cache_scope":{"id":"current-fixture","generation":1,"registration_window":{"from":8,"until":190},
                                      "consent_generation":1,"window":{"from":9,"until":175}}}});
        let bytes = fixture.snapshot();
        let reply = run_at(fixture.c.dir.path(), &parent, &[frame], &[marker]).remove(0);
        assert_eq!(fixture.snapshot(), bytes);
        reply
    };
    assert_eq!(page(&f, 11)["events"][0]["seq"], 1);
    f.identical_republish(12);
    let current = f.publication(12);
    assert_eq!(current.version, old.version);
    assert_eq!(
        measured(&f, old.evidence_id, 12, "2030-01-01T00:00:12Z"),
        json!({"status":"unavailable"})
    );
    assert_eq!(f.c.count("cache_work_events"), 1);
    assert_eq!(page(&f, 12), json!({"status":"unavailable"}));
    let read = measured(&f, current.evidence_id, 12, "2030-01-01T00:00:12Z");
    assert_eq!(read["status"], "ok");
    assert_eq!(
        measured(&f, current.evidence_id, 13, "2030-01-01T00:00:13Z"),
        read
    );
    let full = page(&f, 13);
    assert_eq!(full["redacted"], json!([1]));
    assert_eq!(full["events"][0]["seq"], 2);
    assert_eq!(full["events"][0]["measured_at"], "2030-01-01T00:00:12Z");
    assert_eq!(f.c.count("cache_work_events"), 2);
    assert_eq!(f.c.count("document_readback_events"), 0);
    f.c.no_effect();
    println!("pinned C9 projection {}", full);
}

#[test]
fn ledger_roster_resolves_current_scoped_members_and_publication_for_the_local_owner() {
    let mut f = Fixture::new();
    let owner = f.owner();
    let scoped = f.lookup()["project"].clone();
    let read_roster = |fixture: &Fixture, parent: &Value, now, context, project, target_id| {
        let request = json!({"protocol":"cottage.cache-candidate.v1","action":"roster"});
        let frame = json!({
            "sequence":1, "session_id":parent["session_id"], "now":now, "expected":request,
            "context":context, "call":{"action":"roster", "project":project, "target_id":target_id},
        });
        let before = fixture.snapshot();
        let replies = run_at(fixture.c.dir.path(), parent, &[frame], &[request]);
        assert_eq!(fixture.snapshot(), before);
        replies
    };
    let now = 11;
    let baseline = f.publication(now);
    let first = read_roster(&f, &owner, now, context(), scoped.clone(), "schedule.md");
    assert_eq!(first.len(), 1, "owner roster request returned {first:?}");
    assert_eq!(first[0]["status"], "ok");
    assert_eq!(first[0]["device_id"], "mac-a");
    assert_eq!(first[0]["case_id"], "due-01");
    assert_eq!(first[0]["publication"]["evidence_id"], baseline.evidence_id);
    assert_eq!(
        first[0]["publication"]["version"]["revision"],
        baseline.version.revision
    );
    let reviewer = |reply: &Value| {
        reply["members"]
            .as_array()
            .unwrap()
            .iter()
            .find(|member| member["role"] == "reviewer")
            .cloned()
    };
    assert_eq!(
        reviewer(&first[0]).unwrap(),
        json!({"actor":"advisor","role":"reviewer","appointment":f.review["appointment"],
               "window":{"from":10,"until":170}})
    );
    assert!(!first[0].to_string().contains("fixture-fingerprint"));
    assert!(first[0]["publication"].get("body").is_none());

    let mut wrong_room = scoped.clone();
    wrong_room["room_id"] = json!("unbound-room");
    let mut wrong_device = owner.clone();
    wrong_device["device_id"] = json!("fixture-phone");
    let mut wrong_machine = owner.clone();
    wrong_machine["machine"] = json!("mac-b");
    let mut other_scope = context();
    other_scope["registration"]["device"] = json!("mac-b");
    let mut wrong_owner = owner.clone();
    wrong_owner["actor_id"] = json!("other-owner");
    let mut wrong_generation = context();
    wrong_generation["consent"]["registration_generation"] = json!(2);
    let mut wrong_physical = owner.clone();
    wrong_physical["physical_id"] = json!("different-workspace");
    let mut other_physical = context();
    other_physical["registration"]["physical_id"] = json!("different-workspace");
    for (parent, context, project, target) in [
        (&wrong_device, context(), scoped.clone(), "schedule.md"),
        (&wrong_machine, other_scope, scoped.clone(), "schedule.md"),
        (
            &wrong_physical,
            other_physical,
            scoped.clone(),
            "schedule.md",
        ),
        (&wrong_owner, context(), scoped.clone(), "schedule.md"),
        (&owner, wrong_generation, scoped.clone(), "schedule.md"),
        (&owner, context(), wrong_room, "schedule.md"),
        (&owner, context(), scoped.clone(), "different-target"),
        (&owner, Value::Null, scoped.clone(), "schedule.md"),
    ] {
        assert_eq!(
            read_roster(&f, parent, now, context, project, target),
            [json!({"status":"unavailable"})]
        );
    }

    let cutoff =
        f.c.db
            .fence_appointment(
                &caller("viewer"),
                "current-reviewer",
                AppointmentFence::Offboard,
                12,
            )
            .unwrap();
    let hidden = read_roster(&f, &owner, 12, context(), scoped.clone(), "schedule.md");
    assert!(reviewer(&hidden[0]).is_none());
    f.c.db
        .acknowledge_appointment_connector(&caller("link"), &cutoff, 12)
        .unwrap();
    let replacement = appoint_reviewer(&mut f.c, "replacement-reviewer", 13);
    let second = read_roster(&f, &owner, 13, context(), scoped.clone(), "schedule.md");
    assert_eq!(
        reviewer(&second[0]).unwrap()["appointment"],
        json!(replacement)
    );
    assert_ne!(reviewer(&first[0]), reviewer(&second[0]));
    assert_eq!(first[0]["publication"], second[0]["publication"]);
    f.c.db
        .revoke_wiki_access_at(&caller("source"), "review-source", 14)
        .unwrap();
    let revoked = read_roster(&f, &owner, 14, context(), scoped.clone(), "schedule.md");
    assert!(reviewer(&revoked[0]).is_none());
    let mut expired = context();
    expired["consent"]["window"]["until"] = json!(14);
    assert_eq!(
        read_roster(&f, &owner, 14, expired, scoped, "schedule.md"),
        [json!({"status":"unavailable"})]
    );
    println!("ledger roster enrolled {}", first[0]);
    println!("ledger roster replacement {}", second[0]);
    println!("ledger roster revoked {}", revoked[0]);
    f.c.no_effect();
}

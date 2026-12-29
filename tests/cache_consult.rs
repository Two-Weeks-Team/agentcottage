#![cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use serde_json::json;
use team_client::{Client, run_at};

#[test]
fn consultation_without_attested_scope_is_unavailable() {
    let c = Client::new();
    let mut session = c.session.clone();
    session["protocol"] = json!("team.parent.c5.v1");
    session["role_id"] = json!("researcher");
    let marker = json!({"protocol":"cottage.cache-candidate.v1","action":"consult"});
    let control = json!({
        "sequence":1,"session_id":session["session_id"],"now":12,"expected":marker,
    });
    assert_eq!(
        run_at(c.dir.path(), &session, &[control], &[marker]),
        [json!({"status":"unavailable"})],
    );
    c.no_effect();
}

use agent_collaboration_baseline::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use team_client::caller;

const FORECAST: i64 = 4_096;

fn review() -> Value {
    json!({"vote":"disagree","reason":"Candidate is still in use"})
}

fn unavailable() -> Value {
    json!({"status":"unavailable"})
}

fn window(from: i64, until: i64) -> Window {
    Window { from, until }
}

fn current(phase: &str) -> Value {
    json!({
        "phase":phase,
        "registration":{"id":"consult-reg","generation":1,"owner":"viewer","device":"mac-a",
                        "physical_id":"workspace","window":{"from":8,"until":100}},
        "consent":{"registration_id":"consult-reg","registration_generation":1,"generation":1,
                   "window":{"from":9,"until":90}}
    })
}

struct Fixture {
    c: Client,
    scope: WikiScope,
    curator: Value,
    researcher: Value,
    reviewer: Value,
    target: Value,
    source: SourceObservation,
    project: ProjectScope,
}

impl Fixture {
    fn new() -> Self {
        let mut c = Client::new();
        let owner = caller("viewer");
        let scope = WikiScope {
            owner: "cache-source".into(),
            document: "synthetic-cache-candidate".into(),
            case_id: "cache-consult".into(),
            purpose: "plan".into(),
        };
        let project = ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki: scope.clone(),
        };
        c.db.create_case(
            &owner,
            &CaseSpec {
                scope: scope.clone(),
                target: "schedule.md".into(),
                window: window(1, 100),
                max_source_age: 100,
            },
        )
        .unwrap();
        c.db.bind_project_case(&owner, &project, 6).unwrap();
        for (id, principal) in [("consult-viewer", "viewer"), ("consult-advisor", "advisor")] {
            c.db.grant_wiki_access(
                &caller("cache-source"),
                &WikiGrant {
                    id: id.into(),
                    principal: principal.into(),
                    scope: scope.clone(),
                    operation: WikiOperation::Read,
                    window: window(1, 100),
                },
            )
            .unwrap();
        }
        let source = SourceObservation {
            document: scope.document.clone(),
            revision: 2,
            observed_at: 7,
            effective: window(1, 100),
            body: r#"{"candidate":"synthetic-only","path":"private-fixture"}"#.into(),
        };
        c.db.record_source(&caller("cache-source"), &source)
            .unwrap();
        c.db.share_project_source(
            &caller("cache-source"),
            &project,
            MemoryKind::Shared,
            &source,
            8,
        )
        .unwrap();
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
        let research =
            c.db.appointment_status(&owner, "assign-researcher")
                .unwrap()
                .authority;
        let review = appoint_reviewer(&mut c, "assign-reviewer", 10);
        let writer = |actor: &str,
                      role: &str,
                      session: &str,
                      grant: &str,
                      authority: &AppointmentAuthority| {
            json!({
                "actor_id":actor, "role":role, "session_id":session, "grant_id":grant, "appointment":authority,
                "device":"mac-a", "physical_id":"workspace", "window":{"from":10,"until":90}
            })
        };
        let mut curator = c.session.clone();
        curator["protocol"] = json!("team.parent.c5.v1");
        let target = json!({
            "plan":{"registration":"consult-reg.1.1.9","mac":"mac-a","volume":"fixture-volume",
                    "task":"fixture-cache-task","target":"schedule.md","fingerprint":"candidate-fingerprint",
                    "event":"fixture-cache-event","revision":1,"basis":"fixture-basis","seq":7},
            "project":{"project_id":"team","room_id":"design","wiki":{
                       "owner":scope.owner,"document":scope.document,"case_id":scope.case_id,"purpose":scope.purpose}},
            "source":{"revision":2,"digest":<&[u8; 32]>::from(&Sha256::digest(source.body.as_bytes()))},
        });
        Self {
            c,
            scope,
            curator,
            target,
            source,
            project,
            researcher: writer(
                "viewer",
                "researcher",
                "consult-research",
                "consult-viewer",
                &research,
            ),
            reviewer: writer(
                "advisor",
                "reviewer",
                "consult-review",
                "consult-advisor",
                &review,
            ),
        }
    }

    fn session(&self, writer: &Value) -> Value {
        let mut header = self.curator.clone();
        header["actor_id"] = writer["actor_id"].clone();
        header["session_id"] = writer["session_id"].clone();
        header["role_id"] = writer["role"].clone();
        header["appointment_id"] = writer["appointment"]["appointment_id"].clone();
        header["valid_until"] = json!(90);
        header
    }

    fn send(
        &self,
        session: &Value,
        now: i64,
        context: Value,
        mut call: Value,
        action: &str,
    ) -> Value {
        call["action"] = json!(action);
        let marker = json!({"protocol":"cottage.cache-candidate.v1","action":action});
        let control = json!({
            "sequence":1, "session_id":session["session_id"], "now":now,
            "expected":marker, "context":context, "call":call,
        });
        let result = run_at(self.c.dir.path(), session, &[control], &[marker]);
        assert_eq!(result.len(), 1, "{action} {now}");
        result.into_iter().next().unwrap()
    }

    fn initial_reads(&self) -> (Value, Value) {
        let read = |writer| {
            self.send(
                &self.session(writer),
                11,
                current("planning"),
                json!({"target":self.target,"writer":writer}),
                "read",
            )
        };
        let a = read(&self.researcher);
        let b = read(&self.reviewer);
        assert_eq!(a["status"], "ok");
        assert_eq!(b["status"], "ok");
        assert_ne!(a["receipt"]["id"], b["receipt"]["id"]);
        (a["receipt"].clone(), b["receipt"].clone())
    }

    fn opinion(&self, writer: &Value, receipt: &Value, value: Value) -> Value {
        let result = self.send(
            &self.session(writer),
            12,
            current("planning"),
            json!({"target":self.target,"writer":writer,"read_id":receipt["id"],"value":value}),
            "opinion",
        );
        assert_eq!(result["status"], "ok");
        result
    }

    fn input(&self, a: &Value, b: &Value) -> Value {
        json!({
            "researcher":self.researcher,"reviewer":self.reviewer,
            "research_read_id":a["id"],"review_read_id":b["id"],
            "permission":{"generation":1,"window":{"from":10,"until":80}}
        })
    }

    fn step(&self, actor: &Value, now: i64, phase: &str, mut input: Value, step: Value) -> Value {
        input["step"] = step;
        self.send(
            &self.session(actor),
            now,
            current(phase),
            json!({"target":self.target,"input":input}),
            "consult",
        )
    }

    fn ask_and_read(&self, params: &Value) -> (Value, Value) {
        let ask = self.step(
            &self.researcher,
            13,
            "planning",
            params.clone(),
            json!({"kind":"request"}),
        );
        assert_eq!(ask["consultation"]["stage"], "requested");
        let read = self.step(
            &self.reviewer,
            14,
            "planning",
            params.clone(),
            json!({"kind":"read","consultation_id":ask["consultation"]["receipt"]["id"]}),
        );
        assert_eq!(read["consultation"]["stage"], "read");
        (ask, read)
    }

    fn reply_command(delivery: &Value) -> Value {
        json!({"kind":"reply","consultation_id":delivery["consultation"]["receipt"]["id"],
               "citation":delivery["consultation"]["citation"],"value":review()})
    }

    fn close(&self, a: &Value, tick: i64) -> Value {
        let pick = json!({
            "writer":self.researcher,"read_id":a["id"],
            "ml":{"evidence_id":"fixture-ml-opinion","plan":self.target["plan"],"seen_basis":"fixture-basis",
                  "author":"viewer","role":"owner","session_digest":a["session_digest"],
                  "value":{"forecastBytes":FORECAST},"at_ms":100},
        });
        self.close_with(&[pick], tick)
    }

    fn close_with(&self, picks: &[Value], tick: i64) -> Value {
        let binding = json!({
            "execution":"synthetic-planned-execution","executor":"fixture-app","session_digest":vec![7;32],
            "phone_row":{"offer":"fixture-offer","index":1,"selection":"8".repeat(64)}
        });
        let mut evidence_ids: Vec<_> = picks
            .iter()
            .map(|pick| pick["ml"]["evidence_id"].as_str().unwrap())
            .collect();
        evidence_ids.sort_unstable();
        assert_eq!(
            self.send(
                &self.curator,
                tick,
                current("closing"),
                json!({"target":self.target,"binding":binding,"picks":picks}),
                "prepare_close"
            ),
            json!({"status":"ok"})
        );
        let close = json!({"id":"fixture-ml-close","plan":self.target["plan"],"binding":binding,
                           "evidence_ids":evidence_ids,"closed_at_ms":101});
        assert_eq!(
            self.send(
                &self.curator,
                tick + 1,
                current("closed"),
                json!({"target":self.target,"close":close}),
                "confirm_close"
            ),
            json!({"status":"ok"})
        );
        assert_eq!(self.c.count("cache_candidate_close_seals"), 1);
        close
    }

    fn counts(&self) -> (i64, i64, i64) {
        let db = rusqlite::Connection::open_with_flags(
            self.c.dir.path().join("team.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        db.query_row(
            "SELECT count(*),count(seen_at),count(replied_at) FROM cache_candidate_consultations",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap()
    }
}

fn appoint_reviewer(c: &mut Client, id: &str, start: i64) -> AppointmentAuthority {
    c.db.appoint_team(
        &caller("viewer"),
        &AppointmentSpec {
            id: id.into(),
            role_id: "reviewer".into(),
            principal: "advisor".into(),
            connector: "link".into(),
            window: window(start, 95),
        },
        &VerifiedConnection::from_trusted_adapter(
            caller("advisor"),
            caller("link"),
            "mac-a",
            100,
            &["read", "propose"],
        ),
        0,
        start,
    )
    .unwrap()
}

#[test]
fn only_the_requested_reviewer_can_read_and_cite_the_actual_opinion() {
    let f = Fixture::new();
    let (a, b) = f.initial_reads();
    let input = f.input(&a, &b);
    let request = json!({"kind":"request"});
    assert_eq!(
        f.step(
            &f.researcher,
            11,
            "planning",
            input.clone(),
            request.clone()
        ),
        unavailable()
    );
    assert_eq!(f.counts(), (0, 0, 0));
    f.opinion(&f.researcher, &a, json!({"forecastBytes":FORECAST}));
    f.opinion(&f.reviewer, &b, review());
    assert_eq!(f.counts(), (0, 0, 0));
    assert_eq!(f.c.count("cache_candidate_opinions"), 2);
    let mut no_permission = input.clone();
    no_permission["permission"] = Value::Null;
    assert_eq!(
        f.step(
            &f.researcher,
            13,
            "planning",
            no_permission,
            request.clone()
        ),
        unavailable()
    );
    let mut too_broad = input.clone();
    too_broad["permission"]["window"]["until"] = json!(91);
    assert_eq!(
        f.step(&f.researcher, 13, "planning", too_broad, request.clone()),
        unavailable()
    );
    let mut self_request = input.clone();
    self_request["reviewer"] = self_request["researcher"].clone();
    self_request["review_read_id"] = a["id"].clone();
    assert_eq!(
        f.step(&f.researcher, 13, "planning", self_request, request.clone()),
        unavailable()
    );

    let ask = f.step(
        &f.researcher,
        13,
        "planning",
        input.clone(),
        request.clone(),
    );
    let id = ask["consultation"]["receipt"]["id"].clone();
    assert_eq!(ask["consultation"]["stage"], "requested");
    assert!(ask["consultation"].get("citation").is_none());
    assert_eq!(
        f.step(
            &f.researcher,
            14,
            "planning",
            input.clone(),
            request.clone()
        ),
        ask
    );
    assert_eq!(f.counts(), (1, 0, 0));

    let read_command = json!({"kind":"read","consultation_id":id});
    assert_eq!(
        f.step(
            &f.researcher,
            14,
            "planning",
            input.clone(),
            read_command.clone()
        ),
        unavailable()
    );
    let mut copied_reviewer = f.reviewer.clone();
    copied_reviewer["session_id"] = json!("other-review-session");
    assert_eq!(
        f.step(
            &copied_reviewer,
            14,
            "planning",
            input.clone(),
            read_command.clone()
        ),
        unavailable()
    );
    let mut altered_target = f.target.clone();
    altered_target["plan"]["revision"] = json!(2);
    let mut wrong = input.clone();
    wrong["step"] = read_command.clone();
    assert_eq!(
        f.send(
            &f.session(&f.reviewer),
            14,
            current("planning"),
            json!({"target":altered_target,"input":wrong}),
            "consult"
        ),
        unavailable()
    );
    let early_reply =
        json!({"kind":"reply","consultation_id":id,"citation":vec![0;16],"value":review()});
    assert_eq!(
        f.step(&f.reviewer, 14, "planning", input.clone(), early_reply),
        unavailable()
    );
    assert_eq!(f.counts(), (1, 0, 0));

    let read = f.step(
        &f.reviewer,
        14,
        "planning",
        input.clone(),
        read_command.clone(),
    );
    assert_eq!(
        read["consultation"]["opinion"],
        json!({"forecastBytes":FORECAST})
    );
    assert!(!read.to_string().contains("private-fixture"));
    assert_eq!(
        read["consultation"]["receipt"],
        ask["consultation"]["receipt"]
    );
    assert_eq!(
        f.step(
            &f.reviewer,
            15,
            "planning",
            input.clone(),
            read_command.clone()
        ),
        read
    );
    assert_eq!(f.counts(), (1, 1, 0));
    let cmd = Fixture::reply_command(&read);
    let mut wrong_quote = cmd.clone();
    wrong_quote["consultation_id"] = json!(20);
    assert_eq!(
        f.step(&f.reviewer, 15, "planning", input.clone(), wrong_quote),
        unavailable()
    );
    let mut wrong_token = cmd.clone();
    let first = cmd["citation"][0].as_u64().unwrap();
    wrong_token["citation"][0] = json!((first + 1) % 256);
    assert_eq!(
        f.step(&f.reviewer, 15, "planning", input.clone(), wrong_token),
        unavailable()
    );
    assert_eq!(
        f.step(&f.researcher, 15, "planning", input.clone(), cmd.clone()),
        unavailable()
    );
    let reply = f.step(&f.reviewer, 16, "planning", input.clone(), cmd.clone());
    assert_eq!(reply["consultation"]["stage"], "replied");
    assert_eq!(reply["consultation"]["value"], review());
    assert_eq!(reply["consultation"]["seen_at"], json!(14));
    assert_eq!(reply["consultation"]["replied_at"], json!(16));
    assert_eq!(
        f.step(&f.reviewer, 17, "planning", input.clone(), cmd.clone()),
        reply
    );
    let mut contradictory = cmd.clone();
    contradictory["value"]["vote"] = json!("agree");
    assert_eq!(
        f.step(
            &f.reviewer,
            17,
            "planning",
            input.clone(),
            contradictory.clone()
        ),
        unavailable()
    );
    assert_eq!(f.counts(), (1, 1, 1));

    f.close(&a, 20);
    assert_eq!(
        f.step(&f.researcher, 22, "closed", input.clone(), request),
        ask
    );
    assert_eq!(
        f.step(&f.reviewer, 22, "closed", input.clone(), read_command),
        unavailable()
    );
    assert_eq!(
        f.step(&f.reviewer, 22, "closed", input.clone(), contradictory),
        unavailable()
    );
    assert_eq!(
        f.step(&f.reviewer, 22, "closed", input.clone(), cmd.clone()),
        reply
    );
    f.c.db
        .revoke_wiki_access_at(&caller("cache-source"), "consult-advisor", 23)
        .unwrap();
    assert_eq!(f.step(&f.reviewer, 23, "closed", input, cmd), unavailable());
    assert_eq!(f.counts(), (1, 1, 1));
    assert_eq!(f.c.count("cache_candidate_opinions"), 2);
    f.c.no_effect();
    let db = rusqlite::Connection::open_with_flags(
        f.c.dir.path().join("team.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let stored: (i64, i64, i64, i64, i64, i64, i64, String) = db
        .query_row(
            "SELECT x.research_read_id,x.review_read_id,a.evidence_id,b.evidence_id,
                x.requested_at,x.seen_at,x.replied_at,x.reply
         FROM cache_candidate_consultations x
         JOIN cache_candidate_reads a ON a.id=x.research_read_id
         JOIN cache_candidate_reads b ON b.id=x.review_read_id",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(json!(stored.0), a["id"]);
    assert_eq!(json!(stored.1), b["id"]);
    assert_eq!(json!(stored.2), a["evidence_id"]);
    assert_eq!(stored.2, stored.3);
    assert_eq!((stored.4, stored.5, stored.6), (13, 14, 16));
    assert_eq!(serde_json::from_str::<Value>(&stored.7).unwrap(), review());
    println!(
        "consult proof {}",
        json!({"request":ask,"delivery":read,"reply":reply,
               "source_evidence_id":stored.2,"counts":{"requests":1,"reads_of_opinion":1,"replies":1,
               "independent_opinions":2,"approval_or_file_effects":0}})
    );
}

#[test]
fn a_pending_consultation_cannot_be_completed_after_plan_close() {
    let f = Fixture::new();
    let (a, b) = f.initial_reads();
    f.opinion(&f.researcher, &a, json!({"forecastBytes":FORECAST}));
    let input = f.input(&a, &b);
    let (_, read) = f.ask_and_read(&input);
    f.close(&a, 20);
    for phase in ["planning", "closing", "closed", "held", "cancelled"] {
        assert_eq!(
            f.step(
                &f.reviewer,
                22,
                phase,
                input.clone(),
                Fixture::reply_command(&read)
            ),
            unavailable()
        );
    }
    assert_eq!(f.counts(), (1, 1, 0));
    assert_eq!(f.c.count("cache_candidate_opinions"), 1);
    f.c.no_effect();
}

#[test]
fn reissued_permission_and_source_grants_do_not_revive_old_delivery() {
    let f = Fixture::new();
    let (a, b) = f.initial_reads();
    f.opinion(&f.researcher, &a, json!({"forecastBytes":FORECAST}));
    let input = f.input(&a, &b);
    let (_, read) = f.ask_and_read(&input);
    let mut suspended = input.clone();
    suspended["permission"] = Value::Null;
    assert_eq!(
        f.step(
            &f.reviewer,
            15,
            "planning",
            suspended,
            Fixture::reply_command(&read)
        ),
        unavailable()
    );
    let mut renewed = input.clone();
    renewed["permission"] = json!({"generation":2,"window":{"from":16,"until":80}});
    assert_eq!(
        f.step(
            &f.reviewer,
            16,
            "planning",
            renewed.clone(),
            Fixture::reply_command(&read)
        ),
        unavailable()
    );
    let ask = f.step(
        &f.researcher,
        16,
        "planning",
        renewed.clone(),
        json!({"kind":"request"}),
    );
    let id = ask["consultation"]["receipt"]["id"].clone();
    assert_ne!(id, read["consultation"]["receipt"]["id"]);
    let reread = f.step(
        &f.reviewer,
        17,
        "planning",
        renewed.clone(),
        json!({"kind":"read","consultation_id":id}),
    );
    assert_ne!(
        reread["consultation"]["citation"],
        read["consultation"]["citation"]
    );
    let answer = Fixture::reply_command(&reread);
    let mut expired_scope = renewed.clone();
    expired_scope["permission"]["window"]["until"] = json!(18);
    assert_eq!(
        f.step(&f.reviewer, 18, "planning", expired_scope, answer.clone()),
        unavailable()
    );
    let mut reissued_context = current("planning");
    reissued_context["consent"]["generation"] = json!(2);
    let mut input_with_step = renewed.clone();
    input_with_step["step"] = answer.clone();
    assert_eq!(
        f.send(
            &f.session(&f.reviewer),
            18,
            reissued_context,
            json!({"target":f.target,"input":input_with_step}),
            "consult"
        ),
        unavailable()
    );

    f.c.db
        .revoke_wiki_access_at(&caller("cache-source"), "consult-advisor", 19)
        .unwrap();
    assert_eq!(
        f.step(&f.reviewer, 19, "planning", renewed.clone(), answer.clone()),
        unavailable()
    );
    f.c.db
        .grant_wiki_access(
            &caller("cache-source"),
            &WikiGrant {
                id: "replacement-grant".into(),
                principal: "advisor".into(),
                scope: f.scope.clone(),
                operation: WikiOperation::Read,
                window: window(20, 90),
            },
        )
        .unwrap();
    let mut substitute = renewed.clone();
    substitute["reviewer"]["grant_id"] = json!("replacement-grant");
    assert_eq!(
        f.step(&f.reviewer, 20, "planning", substitute, answer.clone()),
        unavailable()
    );
    assert_eq!(
        f.step(&f.reviewer, 20, "planning", renewed, answer),
        unavailable()
    );
    assert_eq!(f.counts(), (2, 2, 0));
    f.c.no_effect();
}

#[test]
fn a_replacement_appointment_or_republished_source_cannot_use_old_receipts() {
    for replace_role in [true, false] {
        let mut f = Fixture::new();
        let (a, b) = f.initial_reads();
        f.opinion(&f.researcher, &a, json!({"forecastBytes":FORECAST}));
        let mut input = f.input(&a, &b);
        let (_, read) = f.ask_and_read(&input);
        if replace_role {
            let cut =
                f.c.db
                    .fence_appointment(
                        &caller("viewer"),
                        "assign-reviewer",
                        AppointmentFence::Offboard,
                        16,
                    )
                    .unwrap();
            f.c.db
                .acknowledge_appointment_connector(&caller("link"), &cut, 16)
                .unwrap();
            let authority = appoint_reviewer(&mut f.c, "successor-reviewer", 17);
            assert_eq!(
                f.step(
                    &f.reviewer,
                    17,
                    "planning",
                    input.clone(),
                    Fixture::reply_command(&read)
                ),
                unavailable()
            );
            f.reviewer["appointment"] = json!(authority);
            input["reviewer"] = f.reviewer.clone();
        } else {
            // The current evidence ID changes while both source bytes and revision stay identical.
            f.c.db
                .share_project_source(
                    &caller("cache-source"),
                    &f.project,
                    MemoryKind::Shared,
                    &f.source,
                    17,
                )
                .unwrap();
        }
        assert_eq!(
            f.step(
                &f.reviewer,
                17,
                "planning",
                input,
                Fixture::reply_command(&read)
            ),
            unavailable()
        );
        assert_eq!(f.counts(), (1, 1, 0));
        f.c.no_effect();
    }
}

fn snapshot(f: &Fixture) -> Vec<u8> {
    std::fs::read(f.c.dir.path().join("team.sqlite3")).unwrap()
}

fn cite(f: &Fixture, now: i64, next: &Value, close: &Value, authors: &Value) -> Value {
    let before = snapshot(f);
    let reply = f.send(
        &f.curator,
        now,
        current("closed"),
        json!({"origin":f.target,"next":next,"close":close,"reusable_authors":authors}),
        "citations",
    );
    assert_eq!(snapshot(f), before, "citations wrote the ledger");
    reply
}

/// A second case and plan under the same project and room, readable by the
/// owner, for citing the first plan's contributions.
fn next_case(f: &mut Fixture) -> (Value, ProjectScope, SourceObservation) {
    let owner = caller("viewer");
    let next_scope = WikiScope {
        owner: "cache-source".into(),
        document: "synthetic-next-candidate".into(),
        case_id: "cache-consult-next".into(),
        purpose: "plan".into(),
    };
    let next_project = ProjectScope {
        project_id: "team".into(),
        room_id: "design".into(),
        wiki: next_scope.clone(),
    };
    f.c.db
        .create_case(
            &owner,
            &CaseSpec {
                scope: next_scope.clone(),
                target: "schedule.md".into(),
                window: window(1, 100),
                max_source_age: 100,
            },
        )
        .unwrap();
    f.c.db.bind_project_case(&owner, &next_project, 21).unwrap();
    f.c.db
        .grant_wiki_access(
            &caller("cache-source"),
            &WikiGrant {
                id: "next-viewer".into(),
                principal: "viewer".into(),
                scope: next_scope.clone(),
                operation: WikiOperation::Read,
                window: window(1, 100),
            },
        )
        .unwrap();
    let next_source = SourceObservation {
        document: next_scope.document.clone(),
        revision: 1,
        observed_at: 21,
        effective: window(1, 100),
        body: r#"{"candidate":"synthetic-next-only"}"#.into(),
    };
    let mut next = f.target.clone();
    next["plan"]["event"] = json!("fixture-next-event");
    next["plan"]["task"] = json!("fixture-next-task");
    next["project"]["wiki"]["document"] = json!(next_scope.document);
    next["project"]["wiki"]["case_id"] = json!(next_scope.case_id);
    next["source"] = json!({"revision":1,
        "digest":<&[u8; 32]>::from(&Sha256::digest(next_source.body.as_bytes()))});

    (next, next_project, next_source)
}

fn next_target(f: &mut Fixture) -> Value {
    let (target, project, source) = next_case(f);
    let issuer = caller("cache-source");
    f.c.db.record_source(&issuer, &source).unwrap();
    f.c.db
        .share_project_source(&issuer, &project, MemoryKind::Shared, &source, 22)
        .unwrap();
    target
}

#[test]
fn citation_set_requires_a_current_next_publication() {
    let mut f = Fixture::new();
    let (read, _) = f.initial_reads();
    f.opinion(&f.researcher, &read, json!({"forecastBytes":FORECAST}));
    let close: CacheCandidateCommittedClose = serde_json::from_value(f.close(&read, 20)).unwrap();
    let (mut target, project, source) = next_case(&mut f);
    let plan = serde_json::from_value(target["plan"].clone()).unwrap();
    let owner = caller("viewer");
    let issuer = caller("cache-source");
    let context = |now, authors| CacheCandidateHistoryContext {
        owner: &owner,
        origin_project: &f.project,
        next_plan: &plan,
        next_project: &project,
        physical_id: "workspace",
        reusable_authors: authors,
        now,
    };
    let both = ["viewer", "advisor"];
    let before = snapshot(&f);
    for authors in [both.as_slice(), &[]] {
        let scope = context(23, authors);
        assert_eq!(
            f.c.db
                .cache_candidate_citation_set(Some(&scope), Some(&close))
                .unwrap(),
            None,
            "an unpublished B cannot authorize assignment, even with no reusable authors"
        );
        assert!(
            f.c.db
                .cache_candidate_citations(Some(&scope), Some(&close))
                .unwrap()
                .is_empty()
        );
    }
    assert_eq!(snapshot(&f), before);

    f.c.db.record_source(&issuer, &source).unwrap();
    f.c.db
        .share_project_source(&issuer, &project, MemoryKind::Shared, &source, 24)
        .unwrap();
    let pin = |db: &Ledger, now| {
        db.cache_candidate_parent_source(&owner, &project, &plan, now)
            .unwrap()
    };
    let first = pin(&f.c.db, 25);
    target["source"] = json!({"evidence_id": first.evidence_id});
    let live =
        f.c.db
            .cache_candidate_citation_set(Some(&context(25, &both)), Some(&close))
            .unwrap()
            .unwrap();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].read_id, read["id"].as_i64().unwrap());
    assert_eq!(
        f.c.db
            .cache_candidate_citation_set(Some(&context(25, &[])), Some(&close))
            .unwrap(),
        Some(vec![]),
    );
    let close_wire = json!(close);
    let authors_wire = json!(both);
    let answer = json!({"status":"ok", "citations":live});
    assert_eq!(cite(&f, 25, &target, &close_wire, &authors_wire), answer);

    f.c.db
        .share_project_source(&issuer, &project, MemoryKind::Shared, &source, 26)
        .unwrap();
    let identical = pin(&f.c.db, 26);
    assert_eq!(first.version, identical.version);
    assert_ne!(first.evidence_id, identical.evidence_id);
    assert_eq!(
        f.c.db
            .cache_candidate_citation_set(Some(&context(26, &both)), Some(&close))
            .unwrap(),
        Some(live.clone())
    );
    assert_eq!(
        cite(&f, 26, &target, &close_wire, &authors_wire),
        unavailable()
    );
    target["source"] = json!({"evidence_id": identical.evidence_id});
    assert_eq!(cite(&f, 26, &target, &close_wire, &authors_wire), answer);

    let corrected = SourceObservation {
        revision: 2,
        observed_at: 27,
        effective: window(27, 31),
        body: r#"{"candidate":"corrected-next"}"#.into(),
        ..source
    };
    f.c.db.record_source(&issuer, &corrected).unwrap();
    f.c.db
        .correct_project_source(&issuer, &project, 1, &corrected, 27)
        .unwrap();
    assert_eq!(
        f.c.db
            .cache_candidate_citation_set(Some(&context(28, &both)), Some(&close))
            .unwrap(),
        Some(live)
    );
    assert_eq!(
        cite(&f, 28, &target, &close_wire, &authors_wire),
        unavailable()
    );
    target["source"] = json!({"evidence_id": pin(&f.c.db, 28).evidence_id});
    assert_eq!(cite(&f, 28, &target, &close_wire, &authors_wire), answer);
    assert_eq!(
        f.c.db
            .cache_candidate_citation_set(Some(&context(31, &both)), Some(&close))
            .unwrap(),
        None
    );
    assert_eq!(
        f.c.db
            .cache_candidate_citation_set(Some(&context(31, &[])), Some(&close))
            .unwrap(),
        None
    );
    assert_eq!(
        cite(&f, 31, &target, &close_wire, &authors_wire),
        unavailable()
    );
    f.c.no_effect();
}

fn sealed_history_fixture() -> (Fixture, Value, Value) {
    let mut f = Fixture::new();
    let (read, _) = f.initial_reads();
    f.opinion(&f.researcher, &read, json!({"forecastBytes":FORECAST}));
    let close = f.close(&read, 20);
    let next = next_target(&mut f);
    (f, next, close)
}

fn bridge_citation_pair(
    directory: &std::path::Path,
    f: &Fixture,
    next: &Value,
    close: &Value,
    now: i64,
    first_action: Option<(&str, Value, &str)>,
) -> Vec<Value> {
    let citation = json!({
        "origin":f.target, "next":next, "close":close, "reusable_authors":["viewer","advisor"]
    });
    let (frames, selectors): (Vec<_>, Vec<_>) = first_action
        .into_iter()
        .chain([("citations", citation, "closed")])
        .enumerate()
        .map(|(index, (action, mut call, phase))| {
            let selector = json!({"protocol":"cottage.cache-candidate.v1","action":action});
            call["action"] = json!(action);
            let frame = json!({"sequence":index+1,"session_id":f.curator["session_id"],
                "now":now,"expected":selector,"context":current(phase),"call":call});
            (frame, selector)
        })
        .unzip();
    run_at(directory, &f.curator, &frames, &selectors)
}

#[test]
fn citation_reads_use_the_committed_snapshot_under_a_write_reservation() {
    let (f, next, close) = sealed_history_fixture();
    let directory = f.c.dir.path();
    let expected = cite(&f, 23, &next, &close, &json!(["viewer", "advisor"]));
    assert_eq!(expected["status"], "ok");
    assert_eq!(expected["citations"].as_array().unwrap().len(), 1);

    // Opening and closing the file directly in the SQLite process can
    // release its advisory lock. Compare bytes outside the reservation.
    let before = snapshot(&f);
    let mut writer = rusqlite::Connection::open(directory.join("team.sqlite3")).unwrap();
    let reserved = writer
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    let first = bridge_citation_pair(directory, &f, &next, &close, 24, None);
    assert_eq!(
        first.as_slice(),
        std::slice::from_ref(&expected),
        "a reserved writer must not hide committed history"
    );
    let after_source = bridge_citation_pair(
        directory,
        &f,
        &next,
        &close,
        24,
        Some((
            "source",
            json!({"target":{"plan":next["plan"],"project":next["project"]}}),
            "planning",
        )),
    );
    assert_eq!(after_source[0]["status"], "ok");
    assert_eq!(after_source[1], expected);
    reserved.rollback().unwrap();
    assert!(
        snapshot(&f) == before,
        "citations wrote during the reservation"
    );

    // The first frame takes the regular ledger path, so the citation must
    // also work after the bridge has cached a writable Ledger.
    let after_confirm = bridge_citation_pair(
        directory,
        &f,
        &next,
        &close,
        25,
        Some((
            "confirm_close",
            json!({"target":f.target,"close":close}),
            "closed",
        )),
    );
    assert_eq!(after_confirm, [json!({"status":"ok"}), expected]);
    assert!(
        snapshot(&f) == before,
        "idempotent confirmation and citations wrote"
    );
    f.c.no_effect();
}

#[test]
fn citation_reads_preserve_schema_and_hold_on_invalid_or_revoked_inputs() {
    let (f, next, close) = sealed_history_fixture();
    let directory = f.c.dir.path().to_path_buf();
    let db = rusqlite::Connection::open(directory.join("team.sqlite3")).unwrap();
    // A normal writable open would install this unrelated optional table.
    db.execute_batch("DROP TABLE team_writes").unwrap();
    drop(db);
    let before = snapshot(&f);
    let valid = bridge_citation_pair(&directory, &f, &next, &close, 23, None);
    assert_eq!(valid[0]["status"], "ok");
    assert_eq!(valid[0]["citations"].as_array().unwrap().len(), 1);
    let db = rusqlite::Connection::open(directory.join("team.sqlite3")).unwrap();
    assert!(
        !db.table_exists(None, "team_writes").unwrap(),
        "citations installed an optional table"
    );
    assert!(snapshot(&f) == before, "citations changed ledger bytes");

    for version in [1, 15] {
        db.pragma_update(None, "user_version", version).unwrap();
        let bytes = snapshot(&f);
        assert_eq!(
            bridge_citation_pair(&directory, &f, &next, &close, 23, None),
            [unavailable()]
        );
        assert!(
            snapshot(&f) == bytes,
            "citations wrote on schema version {version}"
        );
    }
    db.pragma_update(None, "user_version", 12).unwrap();

    // Removing this unused C5 table leaves the actual close and its links
    // intact. The explicit schema guard must still hold the request.
    let partial = tempfile::tempdir().unwrap();
    let file = partial.path().join("team.sqlite3");
    std::fs::write(&file, snapshot(&f)).unwrap();
    let partial_db = rusqlite::Connection::open(&file).unwrap();
    partial_db
        .execute_batch("DROP TABLE cache_candidate_consultations")
        .unwrap();
    let before_partial = std::fs::read(&file).unwrap();
    assert_eq!(
        bridge_citation_pair(partial.path(), &f, &next, &close, 24, None),
        [unavailable()]
    );
    assert!(
        std::fs::read(&file).unwrap() == before_partial,
        "citations wrote on an incomplete schema"
    );

    f.c.db
        .revoke_wiki_access_at(&caller("cache-source"), "next-viewer", 25)
        .unwrap();
    let revoked = snapshot(&f);
    assert_eq!(
        bridge_citation_pair(&directory, &f, &next, &close, 26, None),
        [unavailable()]
    );
    assert!(snapshot(&f) == revoked, "citations wrote after revocation");
    f.c.no_effect();
}

#[test]
fn next_plan_cites_only_the_surviving_original_appointment() {
    let mut f = Fixture::new();
    let pin = |db: &Ledger, target: &Value, now| {
        let project = serde_json::from_value(target["project"].clone()).unwrap();
        let plan = serde_json::from_value(target["plan"].clone()).unwrap();
        let source = db
            .cache_candidate_parent_source(&caller("viewer"), &project, &plan, now)
            .unwrap();
        json!({"evidence_id":source.evidence_id})
    };
    // A is published at 8 and both appointments are active at 10.
    f.target["source"] = pin(&f.c.db, &f.target, 10);
    let (research, review_read) = f.initial_reads();
    let forecast = json!({"forecastBytes":FORECAST});
    let review_value = review();
    f.opinion(&f.researcher, &research, forecast.clone());
    f.opinion(&f.reviewer, &review_read, review_value.clone());
    let pick = |writer: &Value, read: &Value, id: &str, role: &str, value: Value| {
        json!({
            "writer":writer,"read_id":read["id"],
            "ml":{"evidence_id":id,"plan":f.target["plan"],"seen_basis":f.target["plan"]["basis"],
                  "author":read["author"],"role":role,"session_digest":read["session_digest"],
                  "value":value,"at_ms":100},
        })
    };
    let close = f.close_with(
        &[
            pick(
                &f.researcher,
                &research,
                "fixture-ml-research",
                "owner",
                forecast,
            ),
            pick(
                &f.reviewer,
                &review_read,
                "fixture-ml-review",
                "advisor",
                review_value,
            ),
        ],
        20,
    );
    let mut next = next_target(&mut f);
    // B is published at 22, after A's close is confirmed at 21.
    next["source"] = pin(&f.c.db, &next, 23);
    assert_ne!(next["source"], f.target["source"]);
    let authors = json!(["viewer", "advisor"]);
    let original = cite(&f, 23, &next, &close, &authors);
    let refs = original["citations"].as_array().unwrap();
    assert_eq!(original["status"], "ok");
    assert_eq!(refs.len(), 2);
    let reference_for = |role| {
        refs.iter()
            .find(|reference| reference["role"] == role)
            .unwrap()
    };
    let research_reference = reference_for("researcher");
    let review_reference = reference_for("reviewer");
    for (reference, read, evidence) in [
        (research_reference, &research, "fixture-ml-research"),
        (review_reference, &review_read, "fixture-ml-review"),
    ] {
        assert_eq!(reference["close_id"], close["id"]);
        assert_eq!(reference["author"], read["author"]);
        assert_eq!(reference["role"], read["role"]);
        assert_eq!(reference["read_id"], read["id"]);
        assert_eq!(reference["ml_evidence_id"], evidence);
    }

    // Fork the same sealed A and B source. The parent's reuse list remains
    // unchanged, so only the ledger's appointment can exclude a contributor.
    for (ended, dropped, survivor) in [
        (&f.researcher, research_reference, review_reference),
        (&f.reviewer, review_reference, research_reference),
    ] {
        let copy = tempfile::tempdir().unwrap();
        let path = copy.path().join("team.sqlite3");
        std::fs::write(&path, snapshot(&f)).unwrap();
        std::fs::copy(
            f.c.dir.path().join("schedule.md"),
            copy.path().join("schedule.md"),
        )
        .unwrap();
        let mut fork = Fixture {
            c: Client {
                dir: copy,
                db: Ledger::open_existing(&path).unwrap(),
                session: f.c.session.clone(),
            },
            scope: f.scope.clone(),
            curator: f.curator.clone(),
            researcher: f.researcher.clone(),
            reviewer: f.reviewer.clone(),
            target: f.target.clone(),
            source: f.source.clone(),
            project: f.project.clone(),
        };
        let owner = caller("viewer");
        let old = ended["appointment"]["appointment_id"].as_str().unwrap();
        let role = dropped["role"].as_str().unwrap();
        let principal = dropped["author"].as_str().unwrap();
        let cutoff = fork
            .c
            .db
            .fence_appointment(&owner, old, AppointmentFence::Offboard, 24)
            .unwrap();
        assert_eq!(cutoff.epoch, 1);
        let expected = json!({"status":"ok","citations":[survivor]});
        assert_eq!(cite(&fork, 25, &next, &close, &authors), expected);
        let replacement = fork
            .c
            .db
            .appoint_team(
                &owner,
                &AppointmentSpec {
                    id: format!("replacement-{role}"),
                    role_id: role.into(),
                    principal: principal.into(),
                    connector: "link".into(),
                    window: window(26, 95),
                },
                &VerifiedConnection::from_trusted_adapter(
                    caller(principal),
                    caller("link"),
                    "mac-a",
                    100,
                    &["read", "propose"],
                ),
                0,
                26,
            )
            .unwrap();
        assert_eq!(replacement.epoch, cutoff.epoch);
        assert!(
            fork.c
                .db
                .check_team_action(&caller(principal), &replacement, "read", 27)
                .is_ok()
        );
        fork.curator["session_id"] = json!("reconnected-citation-owner");
        fork.c.db = Ledger::open_existing(&path).unwrap();
        assert_eq!(cite(&fork, 27, &next, &close, &authors), expected);
        assert_eq!(fork.c.count("cache_candidate_reads"), 2);
        assert_eq!(fork.c.count("cache_candidate_opinions"), 2);
        assert_eq!(fork.c.count("cache_candidate_close_links"), 2);
        fork.c.no_effect();
    }
}

#[test]
fn citations_answer_an_explicit_empty_set_only_for_a_confirmed_close() {
    let mut f = Fixture::new();
    let (a, _) = f.initial_reads();
    f.opinion(&f.researcher, &a, json!({"forecastBytes":FORECAST}));
    let close = f.close(&a, 20);

    let owner = caller("viewer");
    let next = next_target(&mut f);

    let both = json!(["viewer", "advisor"]);
    let found = cite(&f, 23, &next, &close, &both);
    assert_eq!(found["status"], "ok");
    let refs = found["citations"].as_array().unwrap();
    assert_eq!(refs.len(), 1);
    assert_eq!(refs[0]["author"], "viewer");
    assert_eq!(refs[0]["role"], "researcher");
    assert_eq!(refs[0]["ml_evidence_id"], "fixture-ml-opinion");
    assert_eq!(cite(&f, 24, &next, &close, &both), found);

    // The parent's current reuse list names nobody: confirmed, and empty.
    let none = json!({"status":"ok","citations":[]});
    assert_eq!(cite(&f, 25, &next, &close, &json!(["advisor"])), none);

    // Unconfirmed input is never reported as "no evidence".
    let mut edited = close.clone();
    edited["id"] = json!("another-ml-close");
    assert_eq!(cite(&f, 26, &next, &edited, &both), unavailable());
    let mut early = close.clone();
    early["closed_at_ms"] = json!(99);
    assert_eq!(cite(&f, 26, &next, &early, &both), unavailable());
    let mut same_task = next.clone();
    same_task["plan"]["task"] = f.target["plan"]["task"].clone();
    assert_eq!(cite(&f, 26, &same_task, &close, &both), unavailable());
    let mut same_case = next.clone();
    same_case["project"] = f.target["project"].clone();
    same_case["source"] = f.target["source"].clone();
    assert_eq!(cite(&f, 26, &same_case, &close, &both), unavailable());

    // The contributor's appointment is suspended: still confirmed, now empty.
    f.c.db
        .fence_appointment(&owner, "assign-researcher", AppointmentFence::Suspend, 27)
        .unwrap();
    assert_eq!(cite(&f, 28, &next, &close, &both), none);

    // The owner can no longer read the next case: not an answer.
    f.c.db
        .revoke_wiki_access_at(&caller("cache-source"), "next-viewer", 29)
        .unwrap();
    assert_eq!(cite(&f, 30, &next, &close, &both), unavailable());
    f.c.no_effect();
}

#[test]
fn citations_hold_when_the_sealed_source_is_no_longer_current() {
    let mut f = Fixture::new();
    let (a, _) = f.initial_reads();
    f.opinion(&f.researcher, &a, json!({"forecastBytes":FORECAST}));
    let close = f.close(&a, 20);
    let next = next_target(&mut f);
    let both = json!(["viewer", "advisor"]);
    assert_eq!(
        cite(&f, 23, &next, &close, &both)["citations"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Same bytes and revision, new evidence ID. A version-only origin claim
    // still matches, but the sealed reads belong to the old publication: the
    // answer is a hold, never a confirmed empty set.
    f.c.db
        .share_project_source(
            &caller("cache-source"),
            &f.project,
            MemoryKind::Shared,
            &f.source,
            24,
        )
        .unwrap();
    assert_eq!(cite(&f, 25, &next, &close, &both), unavailable());
    assert_eq!(
        cite(&f, 25, &next, &close, &json!(["advisor"])),
        unavailable()
    );
    f.c.no_effect();
}

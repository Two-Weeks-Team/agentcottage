use agent_collaboration_baseline::*;
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};
use tempfile::TempDir;

pub fn caller(id: &str) -> FixtureCaller {
    FixtureCaller::from_trusted_adapter(id)
}
pub fn msg(action: &str, id: &str) -> Value {
    let mut e = serde_json::from_str::<Value>(include_str!("../../fixtures/team-v1.json")).unwrap()
        ["valid"][0]
        .clone();
    e["action"] = json!(action);
    e["request_id"] = json!(id);
    e
}

pub struct Client {
    pub dir: TempDir,
    pub db: Ledger,
    pub session: Value,
}
impl Client {
    pub fn new() -> Self {
        Self::on_device("mac-a", "workspace")
    }

    pub fn on_device(device: &str, physical: &str) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Ledger::open(dir.path().join("team.sqlite3")).unwrap();
        fs::write(dir.path().join("schedule.md"), b"Deadline 2026-12-22").unwrap();
        let owner = caller("viewer");
        let src = caller("source");
        let window = Window {
            from: 1,
            until: 500,
        };
        let scope = ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki: WikiScope {
                owner: "source".into(),
                document: "deadline".into(),
                case_id: "due-01".into(),
                purpose: "plan".into(),
            },
        };
        db.create_case(
            &owner,
            &CaseSpec {
                scope: scope.wiki.clone(),
                window,
                target: "schedule.md".into(),
                max_source_age: 200,
            },
        )
        .unwrap();
        db.grant_wiki_access(
            &src,
            &WikiGrant {
                id: "g".into(),
                principal: "viewer".into(),
                scope: scope.wiki.clone(),
                operation: WikiOperation::Read,
                window,
            },
        )
        .unwrap();
        db.bind_project_case(&owner, &scope, 6).unwrap();
        let event = SourceObservation {
            document: "deadline".into(),
            revision: 2,
            observed_at: 7,
            effective: window,
            body: "2026-12-27".into(),
        };
        db.record_source(&src, &event).unwrap();
        db.share_project_source(&src, &scope, MemoryKind::Shared, &event, 8)
            .unwrap();
        db.create_execution_budget(
            &owner,
            &ExecutionBudget {
                id: "period".into(),
                accountant: "accounts".into(),
                limit: 1,
            },
        )
        .unwrap();
        for (role, principal, caps) in [
            ("executor", "worker", &["save"][..]),
            ("researcher", "viewer", &["read", "propose"][..]),
            ("observer", "audit", &["readback"][..]),
        ] {
            db.create_role(
                &owner,
                &RoleSpec {
                    id: role.into(),
                    purpose: "plan".into(),
                    target_id: "schedule.md".into(),
                    device: device.into(),
                    physical_id: physical.into(),
                    budget_id: "period".into(),
                },
            )
            .unwrap();
            let connection = VerifiedConnection::from_trusted_adapter(
                caller(principal),
                caller("link"),
                device,
                500,
                caps,
            );
            db.appoint_team(
                &owner,
                &AppointmentSpec {
                    id: format!("assign-{role}"),
                    role_id: role.into(),
                    principal: principal.into(),
                    connector: "link".into(),
                    window: Window {
                        from: 10,
                        until: 300,
                    },
                },
                &connection,
                0,
                10,
            )
            .unwrap();
        }
        Self {
            dir,
            db,
            session: json!({"protocol":"team.parent.v1","session_id":"session-a","actor_id":"viewer","device_id":device,"role_id":"owner","appointment_id":"assign-executor","machine":device,"physical_id":physical,"paired":true,"valid_until":250}),
        }
    }
    pub fn frame(&self, seq: usize, e: &Value) -> Value {
        json!({"sequence":seq,"session_id":self.session["session_id"],"now":12+seq,"utc":"2026-12-22T00:00:00Z","expected":e})
    }
    pub fn run(&self, frames: &[Value], messages: &[Value]) -> Vec<Value> {
        run_at(self.dir.path(), &self.session, frames, messages)
    }
}
pub fn run_at(
    dir: &std::path::Path,
    session: &Value,
    frames: &[Value],
    messages: &[Value],
) -> Vec<Value> {
    // Synthetic Mac parent. FD 3 is a separate anonymous pipe. Neither
    // channel takes shell commands or paths from an envelope.
    let mut cmd = Command::new("/bin/sh");
    cmd.current_dir(dir).args([
        "-c",
        r#"exec 3<&0; printf '%s' "$2" | "$1" bridge --stdio"#,
        "test",
        env!("CARGO_BIN_EXE_agent-collaboration-baseline"),
    ]);
    let lines = |rows: &[Value]| rows.iter().map(|v| format!("{v}\n")).collect::<String>();
    let mut child = cmd
        .arg(lines(messages))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{}\n{}", session, lines(frames)).as_bytes());
    let output = child.wait_with_output().unwrap();
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect()
}
impl Client {
    pub fn single(&self, e: &Value) -> Value {
        self.run(&[self.frame(1, e)], std::slice::from_ref(e))
            .remove(0)
    }
    pub fn count(&self, table: &str) -> i64 {
        let c = rusqlite::Connection::open(self.dir.path().join("team.sqlite3")).unwrap();
        c.query_row(&format!("select count(*) from {table}"), [], |r| r.get(0))
            .unwrap()
    }
    pub fn no_effect(&self) {
        for table in [
            "case_approvals",
            "claims",
            "execution_outbox",
            "effect_receipts",
            "cost_receipts",
        ] {
            assert_eq!(self.count(table), 0, "{table}");
        }
        assert_eq!(
            fs::read(self.dir.path().join("schedule.md")).unwrap(),
            b"Deadline 2026-12-22"
        );
    }
}

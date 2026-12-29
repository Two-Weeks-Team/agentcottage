#![cfg(unix)]
#[allow(dead_code)]
#[path = "support/team_client.rs"]
mod team_client;

use serde_json::json;
use team_client::{Client, run_at};

#[test]
fn paired_c5_protocol_holds_without_current_context() {
    let c = Client::new();
    let mut session = c.session.clone();
    session["protocol"] = json!("team.parent.c5.v1");
    let marker = json!({"protocol":"cottage.cache-candidate.v1","action":"read"});
    let control = json!({
        "sequence":1,"session_id":session["session_id"],"now":12,"expected":marker,
    });
    assert_eq!(
        run_at(c.dir.path(), &session, &[control], &[marker]),
        [json!({"status":"unavailable"})],
    );
    c.no_effect();
}

#[test]
fn cache_readback_reports_missing_source_without_using_document_history() {
    let c = Client::new();
    let mut session = c.session.clone();
    session["device_id"] = json!("phone");
    let marker = json!({"protocol":"cottage.cache-readback.v1"});
    let roster = json!({"actors":[["viewer",11]],"cases":[["cache-K",21]]});
    let context = json!({
        "registration":{"id":"cafe-registration","owner":"viewer","reader_device":"phone",
                        "source_device":"mac-a","physical_id":"workspace",
                        "window":{"from":8,"until":100},"generation":1,"roster":roster},
        "current":roster,
        "consent":{"registration_id":"cafe-registration","window":{"from":9,"until":100}},
        "cache_scope":{"id":"fixture-reg","generation":1,"consent_generation":1,
                       "registration_window":{"from":8,"until":100},"window":{"from":9,"until":100}},
    });
    let control = json!({
        "sequence":1,"session_id":session["session_id"],"now":12,"expected":marker,
        "context":context,
    });
    assert_eq!(
        run_at(c.dir.path(), &session, &[control], &[marker]),
        [json!({"status":"unavailable","missing":"cache_work_source"})],
    );
    c.no_effect();
}

mod joined {
    use super::*;
    use agent_collaboration_baseline::*;
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{
        fs,
        path::{Path, PathBuf},
        process::Command,
    };
    use team_client::caller;

    fn grant(db: &Ledger, scope: &WikiScope, principal: &str, id: &str, from: i64) {
        db.grant_wiki_access(
            &caller("cache-source"),
            &WikiGrant {
                id: id.into(),
                principal: principal.into(),
                scope: scope.clone(),
                operation: WikiOperation::Read,
                window: Window { from, until: 100 },
            },
        )
        .unwrap();
    }

    fn candidate(db: &mut Ledger, id: &str) -> (ProjectScope, Value) {
        let window = Window {
            from: 1,
            until: 100,
        };
        let scope = ProjectScope {
            project_id: "team".into(),
            room_id: "design".into(),
            wiki: WikiScope {
                owner: "cache-source".into(),
                document: format!("doc-{id}"),
                case_id: id.into(),
                purpose: "plan".into(),
            },
        };
        db.create_case(
            &caller("viewer"),
            &CaseSpec {
                scope: scope.wiki.clone(),
                target: "schedule.md".into(),
                window,
                max_source_age: 100,
            },
        )
        .unwrap();
        db.bind_project_case(&caller("viewer"), &scope, 6).unwrap();
        grant(db, &scope.wiki, "viewer", &format!("view-{id}"), 1);
        let observation = SourceObservation {
            document: scope.wiki.document.clone(),
            revision: 2,
            observed_at: 7,
            effective: window,
            body: format!(r#"{{"kind":"cache-candidate","alias":"{id}"}}"#),
        };
        let source: [u8; 32] = Sha256::digest(observation.body.as_bytes()).into();
        db.record_source(&caller("cache-source"), &observation)
            .unwrap();
        db.share_project_source(
            &caller("cache-source"),
            &scope,
            MemoryKind::Shared,
            &observation,
            8,
        )
        .unwrap();
        let encoded = json!({
            "project":{"project_id":scope.project_id, "room_id":scope.room_id,
                       "wiki":{"owner":scope.wiki.owner, "document":scope.wiki.document,
                               "case_id":scope.wiki.case_id, "purpose":scope.wiki.purpose}},
            "source":{"revision":2, "digest":source},
        });
        (scope, encoded)
    }

    fn ml(stage: &str, db_dir: &Path, fixture: &Value) {
        let out = PathBuf::from(std::env::var_os("C5_HISTORY_ML_STORE").unwrap());
        let input = out.join(format!("{stage}-input.json"));
        fs::write(&input, fixture.to_string()).unwrap();
        let result = Command::new(std::env::var_os("C5_HOST_PYTHON").unwrap())
            .arg(std::env::var_os("C5_HOST_DRIVER").unwrap())
            .arg(stage)
            .arg(input)
            .arg(db_dir)
            .env(
                "C5_TEST_BRIDGE",
                env!("CARGO_BIN_EXE_agent-collaboration-baseline"),
            )
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{stage}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        let proof: Value = serde_json::from_slice(&result.stdout).unwrap();
        fs::write(out.join(format!("{stage}-output.json")), &result.stdout).unwrap();
        println!("C5 bridge {stage} {proof}");
    }

    #[test]
    #[ignore = "requires the MacLounge fixture runtimes; use run-focused.sh"]
    fn existing_parent_roundtrips_c5_with_the_committed_ml_ledger() {
        let mut c = Client::new();
        let owner = caller("viewer");
        let (old, origin) = candidate(&mut c.db, "cache-K");
        let (_, next) = candidate(&mut c.db, "cache-K2");
        grant(&c.db, &old.wiki, "advisor", "read-advisor", 10);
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
        let review =
            c.db.appoint_team(
                &owner,
                &AppointmentSpec {
                    id: "assign-cache-reviewer".into(),
                    role_id: "reviewer".into(),
                    principal: "advisor".into(),
                    connector: "link".into(),
                    window: Window {
                        from: 10,
                        until: 100,
                    },
                },
                &VerifiedConnection::from_trusted_adapter(
                    caller("advisor"),
                    caller("link"),
                    "mac-a",
                    100,
                    &["read", "propose"],
                ),
                0,
                10,
            )
            .unwrap();
        let research =
            c.db.appointment_status(&owner, "assign-researcher")
                .unwrap()
                .authority;
        let fixture = json!({"origin":origin, "next":next, "research":research, "review":review});
        ml("complete", c.dir.path(), &fixture);
        assert_eq!(c.count("cache_candidate_reads"), 2);
        assert_eq!(c.count("cache_candidate_opinions"), 2);
        assert_eq!(c.count("cache_candidate_close_seals"), 1);
        assert_eq!(c.count("cache_candidate_close_links"), 2);
        assert_eq!(c.count("cache_work_events"), 4);
        assert_eq!(c.count("document_readback_events"), 0);

        // Fork only this synthetic ledger so appointment and grant changes
        // can be tested against the same unchanged baseline independently.
        let previous = c.dir.path().join("team.sqlite3");
        let replaced = tempfile::tempdir().unwrap();
        let replacement_db = replaced.path().join("team.sqlite3");
        fs::copy(&previous, &replacement_db).unwrap();
        let mut other = Ledger::open_existing(&replacement_db).unwrap();
        let cutoff = other
            .fence_appointment(
                &owner,
                &review.appointment_id,
                AppointmentFence::Offboard,
                33,
            )
            .unwrap();
        other
            .acknowledge_appointment_connector(&caller("link"), &cutoff, 33)
            .unwrap();
        let replacement = other
            .appoint_team(
                &owner,
                &AppointmentSpec {
                    id: "review-advisor-successor".into(),
                    role_id: "reviewer".into(),
                    principal: "advisor".into(),
                    connector: "link".into(),
                    window: Window {
                        from: 34,
                        until: 100,
                    },
                },
                &VerifiedConnection::from_trusted_adapter(
                    caller("advisor"),
                    caller("link"),
                    "mac-a",
                    100,
                    &["read", "propose"],
                ),
                0,
                34,
            )
            .unwrap();
        assert_ne!(replacement, review);
        drop(other);
        ml("replace", replaced.path(), &fixture);

        let unstamped = tempfile::tempdir().unwrap();
        fs::copy(&previous, unstamped.path().join("team.sqlite3")).unwrap();
        ml("unstamped", unstamped.path(), &fixture);

        let republished = tempfile::tempdir().unwrap();
        let republished_db = republished.path().join("team.sqlite3");
        fs::copy(&previous, &republished_db).unwrap();
        let mut other = Ledger::open_existing(&republished_db).unwrap();
        // The revision, bytes and digest remain identical. Only the
        // current project evidence ID changes.
        let identical = SourceObservation {
            document: old.wiki.document.clone(),
            revision: 2,
            observed_at: 7,
            effective: Window {
                from: 1,
                until: 100,
            },
            body: r#"{"kind":"cache-candidate","alias":"cache-K"}"#.into(),
        };
        other
            .share_project_source(
                &caller("cache-source"),
                &old,
                MemoryKind::Shared,
                &identical,
                34,
            )
            .unwrap();
        drop(other);
        ml("republish", republished.path(), &fixture);

        c.db.revoke_wiki_access_at(&caller("cache-source"), "read-advisor", 33)
            .unwrap();
        grant(&c.db, &old.wiki, "advisor", "renewed-advisor", 34);
        ml("withdraw", c.dir.path(), &fixture);
        let corrected = SourceObservation {
            document: old.wiki.document.clone(),
            revision: 3,
            observed_at: 36,
            effective: Window {
                from: 1,
                until: 100,
            },
            body: r#"{"kind":"cache-candidate","changed":true}"#.into(),
        };
        c.db.record_source(&caller("cache-source"), &corrected)
            .unwrap();
        c.db.correct_project_source(&caller("cache-source"), &old, 2, &corrected, 36)
            .unwrap();
        ml("correct", c.dir.path(), &fixture);
        assert_eq!(c.count("cache_candidate_reads"), 2);
        assert_eq!(c.count("cache_candidate_opinions"), 2);
        assert_eq!(c.count("cache_candidate_close_seals"), 1);
        assert_eq!(c.count("cache_work_events"), 4);
        assert_eq!(c.count("document_readback_events"), 0);
        c.no_effect();
    }
}

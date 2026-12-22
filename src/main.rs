mod m2;

use agent_collaboration_baseline::*;
use std::{env, error, fs::File, io, path::Path, process::ExitCode};

const HELP: &str = "\
Agent collaboration local fixture

Usage: agent-collaboration-baseline demo --state <PATH>
       agent-collaboration-baseline m2 --help
       agent-collaboration-baseline bridge --stdio  (paired parent only)
       agent-collaboration-baseline --help

The demo creates a fresh SQLite file at PATH. Its parent directory must
exist. Use a different path for each run.
";

fn main() -> ExitCode {
    let arguments = env::args_os().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        #[cfg(unix)]
        [name, flag] if name == "bridge" && flag == "--stdio" => {
            if team_bridge::serve_stdio().is_err() {
                eprintln!("Team bridge held: paired parent pipes required.");
                return ExitCode::from(2);
            }
        }
        [] => print!("{HELP}"),
        [help] if help == "--help" || help == "-h" || help == "help" => print!("{HELP}"),
        [command, rest @ ..] if command == "m2" => return m2::main(rest),
        [command, help] if command == "demo" && (help == "--help" || help == "-h") => {
            print!("{HELP}");
        }
        [command, flag, path] if command == "demo" && flag == "--state" => {
            if let Err(error) = demo(Path::new(path)) {
                eprintln!("demo failed: {error}");
                return ExitCode::FAILURE;
            }
        }
        _ => {
            eprintln!("Expected demo --state <PATH> or --help.\n\n{HELP}");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}

fn demo(path: &Path) -> Result<(), Box<dyn error::Error>> {
    File::create_new(path)?;
    let mut ledger = Ledger::open(path)?;
    let curator = FixtureCaller::from_trusted_adapter("curator");
    let reviewer = FixtureCaller::from_trusted_adapter("reviewer");
    let wiki_scope = WikiScope {
        owner: "curator".into(),
        document: "handoff".into(),
        case_id: "fixture-case".into(),
        purpose: "review".into(),
    };
    let live = Window {
        from: 10,
        until: 20,
    };
    ledger.publish_wiki_page(&curator, "handoff", 1, 9, "Fixture notes for review.")?;
    for (id, operation) in [
        ("wiki-read", WikiOperation::Read),
        ("wiki-cache", WikiOperation::Cache),
    ] {
        ledger.grant_wiki_access(
            &curator,
            &WikiGrant {
                id: id.into(),
                principal: "reviewer".into(),
                scope: wiki_scope.clone(),
                operation,
                window: live,
            },
        )?;
    }
    let evidence = ledger.ingest_wiki(&reviewer, &wiki_scope, 11)?;
    println!(
        "wiki evidence stored locally, origin={}/{} version={} recorded_at={}",
        evidence.scope.owner, evidence.scope.document, evidence.version, evidence.recorded_at,
    );

    let target = NativeTarget {
        device: "fixture-device".into(),
        provider: "local-fixture".into(),
        session: "native-session".into(),
        physical_id: "fixture-workspace".into(),
    };
    ledger.register_route(
        &reviewer,
        &FixtureRoute {
            id: "direct".into(),
            profile: "profile-a".into(),
            target: target.clone(),
            access: RouteAccess::Execute,
            window: live,
        },
    )?;
    let alias_target = NativeTarget {
        provider: "another-fixture-provider".into(),
        session: "another-native-session".into(),
        ..target.clone()
    };
    ledger.register_route(
        &curator,
        &FixtureRoute {
            id: "alias".into(),
            profile: "profile-b".into(),
            target: alias_target.clone(),
            access: RouteAccess::Execute,
            window: Window {
                from: 10,
                until: 60,
            },
        },
    )?;
    let claim = ClaimRequest {
        id: "claim-1".into(),
        case_id: wiki_scope.case_id.clone(),
        step: "review".into(),
        target,
    };
    let ClaimAttempt::Granted(receipt) =
        ledger.claim(&reviewer, &claim, &["missing", "direct"], 11)?
    else {
        return Err(io::Error::other("expected a new claim").into());
    };
    println!(
        "claim granted, route={} profile={}",
        receipt.route_id, receipt.profile
    );
    drop(ledger);

    let mut ledger = Ledger::open(path)?;
    require(
        ledger.local_evidence(&reviewer, &wiki_scope, 12)? == [evidence],
        "expected cached evidence while both grants are active",
    )?;
    require(
        matches!(
            ledger.local_evidence(&reviewer, &wiki_scope, 20),
            Err(Error::WikiDenied)
        ),
        "expected expired wiki grants to deny cached delivery",
    )?;
    println!("expired grants denied cached delivery after reopen");
    require(
        ledger.claim(&reviewer, &claim, &["alias"], 21)? == ClaimAttempt::Replay(receipt),
        "expected the original claim receipt after reopening",
    )?;
    println!("claim replay returned the original receipt after reopen");
    let unknown = ledger.mark_unknown(&reviewer, "claim-1")?;
    drop(ledger);

    let mut ledger = Ledger::open(path)?;
    require(
        unknown.state == ClaimState::Unknown
            && ledger.claim(&reviewer, &claim, &[], 50)? == ClaimAttempt::Replay(unknown),
        "expected the unknown claim after reopening",
    )?;
    let competing = ClaimRequest {
        id: "claim-2".into(),
        case_id: "another-case".into(),
        step: "deliver".into(),
        target: alias_target,
    };
    require(
        matches!(
            ledger.claim(&curator, &competing, &["alias"], 50),
            Err(Error::PhysicalTargetBusy)
        ),
        "expected the unknown claim to exclude the alias route to this workspace",
    )?;
    println!("unknown persisted after reopen and blocked the same physical workspace");
    ledger.reconcile_fixture(&reviewer, "claim-1")?;
    println!("fixture reconciliation recorded a terminal state");

    let payload = b"An inert local fixture.";
    let digest = sha256(payload);
    let approvals =
        [("approval-1", "profile-a"), ("approval-2", "profile-b")].map(|(id, profile)| Approval {
            id: id.into(),
            artifact: ArtifactSpec {
                item: "fixture-note".into(),
                version: 1,
                digest,
                destination: Destination {
                    device: competing.target.device.clone(),
                    profile: profile.into(),
                },
            },
            window: Window {
                from: 50,
                until: 60,
            },
            epoch: 1,
        });
    let mut receipts = Vec::with_capacity(approvals.len());
    for approval in &approvals {
        ledger.set_artifact_epoch(&approval.artifact.destination, 1)?;
        ledger.prepare_artifact(&approval.artifact, payload)?;
        ledger.approve_artifact(approval)?;
        let ApplyOutcome::Applied(receipt) =
            ledger.apply_artifact(&approval.id, &approval.artifact, payload, 51)?
        else {
            return Err(io::Error::other(
                "expected first artifact application for this destination",
            )
            .into());
        };
        receipts.push(receipt);
    }
    println!("separate artifact approvals applied in profile-a and profile-b");
    require(
        matches!(
            ledger.apply_artifact(&approvals[0].id, &approvals[1].artifact, payload, 52),
            Err(Error::ArtifactMismatch)
        ),
        "expected an approval to work only on its own destination",
    )?;
    println!("artifact approval rejected on the other profile");
    drop(ledger);

    let mut ledger = Ledger::open(path)?;
    for (approval, receipt) in approvals.iter().zip(receipts) {
        let artifact = &approval.artifact;
        require(
            ledger.apply_artifact(&approval.id, artifact, payload, 61)?
                == ApplyOutcome::Replay(receipt),
            "expected the artifact replay receipt after reopening",
        )?;
        require(
            ledger
                .installed_payload(&artifact.item, artifact.version, &artifact.destination)?
                .as_deref()
                == Some(payload),
            "expected the original persisted payload at this destination",
        )?;
    }
    let effects = ledger.artifact_effect_count()?;
    require(
        effects == 2,
        "expected one persisted effect per destination",
    )?;
    println!("artifact replay returned the original receipts, effects={effects}");
    Ok(())
}

fn require(condition: bool, message: &'static str) -> io::Result<()> {
    if !condition {
        return Err(io::Error::other(message));
    }
    Ok(())
}

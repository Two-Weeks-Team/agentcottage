//! Opt-in mutation tests for the V16 fixture. Mutants exist only in disposable source trees.

use serde_json::Value;
use std::{collections::BTreeMap, fs, io, path::Path, process::Command};
use tempfile::tempdir;

struct Edit {
    file: &'static str,
    before: &'static str,
    after: &'static str,
}

struct Control {
    variant: &'static str,
    case: &'static str,
    edits: &'static [Edit],
}

const CONTROLS: &[Control] = &[
    Control {
        variant: "allowStaleStart",
        case: "I06",
        edits: &[
            Edit {
                file: "src/appointment.rs",
                before: "cancel_unstarted(tx, appointment, now, one_off_case)?;",
                after: "if false { cancel_unstarted(tx, appointment, now, one_off_case)?; }",
            },
            Edit {
                file: "src/appointment.rs",
                before: "if appointment.role_epoch != epoch\n        || appointment.authority.epoch != epoch\n        || appointment.state != AppointmentState::Active\n        || now < appointment.issued_at",
                after: "if now < appointment.issued_at",
            },
        ],
    },
    Control {
        variant: "releaseOnLostResponse",
        case: "I07",
        edits: &[Edit {
            file: "src/settlement.rs",
            before: "if matches!(report.finding, EffectFinding::AuthoritativeAbsence(_)) {",
            after: "if matches!(report.finding, EffectFinding::AuthoritativeAbsence(_) | EffectFinding::Unknown(_)) {",
        }],
    },
    Control {
        variant: "ignoreRevokedViewer",
        case: "I09",
        edits: &[
            Edit {
                file: "src/attention.rs",
                before: "?6 < valid_until AND revoked = 0",
                after: "?6 < valid_until",
            },
            Edit {
                file: "src/wiki.rs",
                before: "?7 < valid_until AND revoked = 0",
                after: "?7 < valid_until",
            },
        ],
    },
    Control {
        variant: "acceptMostVotes",
        case: "I03",
        edits: &[Edit {
            file: "src/decision.rs",
            before: "GROUP BY revision, body LIMIT 2",
            after: "GROUP BY revision, body ORDER BY COUNT(*) DESC LIMIT 1",
        }],
    },
    Control {
        variant: "ignoreExactDigest",
        case: "I04",
        edits: &[Edit {
            file: "src/decision.rs",
            before: "if current_target.id != case.target || current_target.digest != approval.target_digest {",
            after: "if current_target.id != case.target {",
        }],
    },
    Control {
        variant: "ignorePhysicalClaim",
        case: "I05",
        edits: &[
            Edit {
                file: "src/claim.rs",
                before: "if physical_busy {",
                after: "if false && physical_busy {",
            },
            Edit {
                file: "src/execution.sql",
                before: "CREATE UNIQUE INDEX outstanding_physical_target",
                after: "CREATE INDEX outstanding_physical_target",
            },
        ],
    },
    Control {
        variant: "ignoreReservation",
        case: "I10",
        edits: &[
            Edit {
                file: "src/execution.rs",
                before: "if plan.max_units > limit {",
                after: "if false && plan.max_units > limit {",
            },
            Edit {
                file: "src/budget.rs",
                before: "if requested > available {",
                after: "if false && requested > available {",
            },
        ],
    },
];

fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let destination = to.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &destination)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), destination)?;
        } else {
            return Err(io::Error::other("unexpected entry in V16 source tree"));
        }
    }
    Ok(())
}

#[test]
fn frozen_v16_cases_reject_all_seven_weakenings() {
    let original: Value =
        serde_json::from_slice(include_bytes!("fixtures/V16-Decision-Control-Results.json"))
            .unwrap();
    let expected: BTreeMap<_, _> = original["detectable"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let cases = entry["cases"].as_array().unwrap();
            assert_eq!(cases.len(), 1);
            (
                entry["variant"].as_str().unwrap(),
                cases[0].as_str().unwrap(),
            )
        })
        .collect();
    let controls: BTreeMap<_, _> = CONTROLS
        .iter()
        .map(|control| (control.variant, control.case))
        .collect();
    assert_eq!(CONTROLS.len(), controls.len());
    assert_eq!(controls, expected);

    let product = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = tempdir().unwrap();
    for control in CONTROLS {
        let copy = scratch.path().join(control.variant);
        fs::create_dir(&copy).unwrap();
        fs::create_dir(copy.join("fixtures")).unwrap();
        for file in [
            "Cargo.toml",
            "Cargo.lock",
            "fixtures/skill-checklist-v1.json",
        ] {
            fs::copy(product.join(file), copy.join(file)).unwrap();
        }
        for directory in ["src", "tests"] {
            copy_tree(&product.join(directory), &copy.join(directory)).unwrap();
        }
        for edit in control.edits {
            let path = copy.join(edit.file);
            let source = fs::read_to_string(&path).unwrap();
            assert_eq!(
                source.matches(edit.before).count(),
                1,
                "{} mutation must match exactly one site in {}",
                control.variant,
                edit.file
            );
            fs::write(path, source.replacen(edit.before, edit.after, 1)).unwrap();
        }

        let case_test = format!("v16_{}", control.case.to_ascii_lowercase());
        let output = Command::new(env!("CARGO"))
            .current_dir(&copy)
            .env("CARGO_TARGET_DIR", scratch.path().join("mutant-target"))
            .args([
                "test",
                "--locked",
                "--offline",
                "--test",
                "v16",
                &case_test,
                "--",
                "--exact",
                "--nocapture",
            ])
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let marker = format!("V16_OUTCOME_MISMATCH {}", control.case);
        assert!(
            output.status.code() == Some(101)
                && stdout.contains("test result: FAILED. 0 passed; 1 failed;")
                && stderr.contains(&marker),
            "{} must reach and fail its frozen outcome assertion\nstdout:\n{stdout}\nstderr:\n{stderr}",
            control.variant
        );
        let prefix = format!("V16 {}: ", control.case);
        let actual = stdout
            .lines()
            .find_map(|line| line.strip_prefix(&prefix))
            .unwrap();
        let actual: Value = serde_json::from_str(actual).unwrap();
        println!(
            "V16 negative control {} {} rejected: {actual}",
            control.variant, control.case
        );
    }
}

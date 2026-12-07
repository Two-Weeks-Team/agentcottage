use agentcottage_m2_rehearsal::anchor::JournalRole;
use agentcottage_m2_rehearsal::{
    Application, AuthorityState, Origin, Receiver, VerifiedAnchor, anchor, wire,
};
use serde_json::json;
use std::{
    env,
    error::Error,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

enum WorktreeState {
    Baseline,
    BaselineOrApplied,
    Applied,
}

fn status_matches(state: WorktreeState, status: &[u8]) -> bool {
    const APPEND_STATUS: &[u8] = b" M README.md\0";
    match state {
        WorktreeState::Baseline => status.is_empty(),
        WorktreeState::BaselineOrApplied => status.is_empty() || status == APPEND_STATUS,
        WorktreeState::Applied => status == APPEND_STATUS,
    }
}

fn check_checkout(approval: &VerifiedAnchor, state: WorktreeState) -> Result<()> {
    let expected = approval
        .intent()
        .target
        .parent()
        .ok_or("no pilot checkout")?;
    let read_git = |arguments: &[&str]| -> Result<Vec<u8>> {
        let output = Command::new("/usr/bin/git")
            .args(["--no-optional-locks", "-C"])
            .arg(expected)
            .args(arguments)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_COMMON_DIR")
            .output()?;
        if !output.status.success() {
            return Err("cannot inspect the pilot Git checkout".into());
        }
        Ok(output.stdout)
    };
    let root = String::from_utf8(read_git(&["rev-parse", "--show-toplevel"])?)?;
    let head = String::from_utf8(read_git(&["rev-parse", "HEAD"])?)?;
    if Path::new(root.trim_end_matches('\n')) != expected
        || head.trim_end_matches('\n') != anchor::BASELINE_HEAD
    {
        return Err("receiver checkout or baseline HEAD differs from the signed pilot".into());
    }
    let status = read_git(&[
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--ignore-submodules=none",
    ])?;
    if !status_matches(state, &status)
        || !read_git(&["diff", "--summary", "--", "README.md"])?.is_empty()
    {
        return Err("pilot checkout has changes outside the expected README append".into());
    }
    Ok(())
}

fn journal_path(
    approval: &VerifiedAnchor,
    role: JournalRole,
    path: &Path,
    allow_create: bool,
) -> Result<PathBuf> {
    let authorized = approval
        .journal_for(role)
        .ok_or("anchor has no signed journal pair")?;
    if path.as_os_str() != authorized.as_os_str() {
        return Err("journal differs from the signed role path".into());
    }
    let parent = path
        .parent()
        .ok_or("no journal directory")?
        .canonicalize()?;
    let filename = path.file_name().ok_or("no journal filename")?;
    let path = parent.join(filename);
    if path.as_os_str() != authorized.as_os_str() {
        return Err("signed journal path is not canonical on this host".into());
    }
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() => {}
        Err(error) if allow_create && error.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err("journal must be a regular file at the authorized path".into()),
    }
    Ok(path)
}

fn open_origin(approval: &VerifiedAnchor, path: &std::ffi::OsStr, create: bool) -> Result<Origin> {
    let path = journal_path(approval, JournalRole::Origin, Path::new(path), create)?;
    Ok(Origin::open(&path)?)
}

fn execute(arguments: &[std::ffi::OsString]) -> Result<()> {
    let [operation, bundle, pin, input @ ..] = arguments else {
        return Err("usage: m2-wire OPERATION BUNDLE_DIR PINNED_SIGNERS_SHA256 INPUT…".into());
    };
    let operation = operation.to_str().ok_or("invalid operation")?;
    let pin = pin.to_str().ok_or("invalid signer pin")?;
    let bundle = Path::new(bundle);
    let manifest = bundle.join("anchor.json");
    let signers = bundle.join("allowed_signers");
    let verify = |historical| {
        if historical {
            anchor::verify_historical(&manifest, &signers, pin, bundle)
        } else {
            anchor::verify(&manifest, &signers, pin, bundle)
        }
    };
    match (operation, input) {
        ("prepare", [database, executor_key]) => {
            let approval = verify(false)?;
            let path = journal_path(&approval, JournalRole::Receiver, Path::new(database), true)?;
            check_checkout(&approval, WorktreeState::Baseline)?;
            let envelope = wire::prepare(
                &mut Receiver::open(&path)?,
                &approval,
                Path::new(executor_key),
            )?;
            println!("{}", serde_json::to_string(&envelope)?);
        }
        ("observe-before", [prepared, observer_key]) => {
            let approval = verify(false)?;
            check_checkout(&approval, WorktreeState::Baseline)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let evidence = wire::observe_before(&approval, &prepared, Path::new(observer_key))?;
            println!("{}", serde_json::to_string(&evidence)?);
        }
        ("reserve", [database, prepared, baseline]) => {
            let approval = verify(false)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let baseline = wire::read_envelope(Path::new(baseline))?;
            wire::reserve(
                &mut open_origin(&approval, database, true)?,
                &approval,
                &prepared,
                &baseline,
            )?;
            println!("{}", json!({"kind":"reserved"}));
        }
        ("sign-start-request", [prepared, executor_key]) => {
            let approval = verify(false)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let request = wire::sign_start_request(&approval, &prepared, Path::new(executor_key))?;
            println!("{}", serde_json::to_string(&request)?);
        }
        ("issue-request", [database, prepared, request, owner_key]) => {
            let approval = verify(false)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let request = wire::read_envelope(Path::new(request))?;
            let bytes = wire::issue_request(
                Some(&mut open_origin(&approval, database, false)?),
                &approval,
                &prepared,
                &request,
                Path::new(owner_key),
            )?;
            io::stdout().lock().write_all(&bytes)?;
        }
        ("issue", [database, prepared, owner_key]) => {
            let approval = verify(false)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let bytes = wire::issue(
                Some(&mut open_origin(&approval, database, false)?),
                &approval,
                &prepared,
                Path::new(owner_key),
            )?;
            io::stdout().lock().write_all(&bytes)?;
        }
        ("recover-start", [database, prepared]) => {
            let approval = verify(true)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let origin = open_origin(&approval, database, false)?;
            let bytes = wire::recover_start(&origin, &approval, &prepared)?;
            io::stdout().lock().write_all(&bytes)?;
        }
        ("verify-revocation-denial", [prepared, denial]) => {
            let approval = verify(true)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let denial = wire::read_envelope(Path::new(denial))?;
            let verified = wire::verify_revocation_denial(&approval, &prepared, &denial)?;
            println!("{}", serde_json::to_string(&verified)?);
        }
        ("revoke", [database, prepared]) => {
            let approval = verify(true)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let epoch = wire::revoke(
                &mut open_origin(&approval, database, false)?,
                &approval,
                &prepared,
            )?;
            println!("{}", json!({"kind":"revoked","epoch":epoch}));
        }
        ("apply", [database, start]) => {
            let approval = verify(true)?;
            let path = journal_path(&approval, JournalRole::Receiver, Path::new(database), false)?;
            check_checkout(&approval, WorktreeState::BaselineOrApplied)?;
            let start = wire::read_envelope(Path::new(start))?;
            let effect = wire::apply(&mut Receiver::open(&path)?, &approval, &start)?;
            let kind = match effect {
                Application::Applied => "applied",
                Application::Replay => "replay",
            };
            println!("{}", json!({"kind":kind}));
        }
        ("observe-after", [start, observer_key]) => {
            let approval = verify(true)?;
            check_checkout(&approval, WorktreeState::Applied)?;
            let start = wire::read_envelope(Path::new(start))?;
            let evidence = wire::observe_after(&approval, &start, Path::new(observer_key))?;
            println!("{}", serde_json::to_string(&evidence)?);
        }
        ("settle", [database, start, observed]) => {
            let approval = verify(true)?;
            let start = wire::read_envelope(Path::new(start))?;
            let observed = wire::read_envelope(Path::new(observed))?;
            wire::settle(
                &mut open_origin(&approval, database, false)?,
                &approval,
                &start,
                &observed,
            )?;
            println!("{}", json!({"kind":"settled"}));
        }
        ("state", [database, prepared]) => {
            let approval = verify(true)?;
            let prepared = wire::read_envelope(Path::new(prepared))?;
            let state = wire::state(
                &open_origin(&approval, database, false)?,
                &approval,
                &prepared,
            )?;
            let state = match state {
                AuthorityState::Reserved => "reserved",
                AuthorityState::Held => "held",
                AuthorityState::Settled => "settled",
            };
            println!("{}", json!({"kind":state}));
        }
        ("handoff", [database, observed, excerpt, owner_key]) => {
            let approval = verify(false)?;
            let observed = wire::read_envelope(Path::new(observed))?;
            let transfer = wire::export_handoff(
                &open_origin(&approval, database, false)?,
                &approval,
                &observed,
                Path::new(excerpt),
                Path::new(owner_key),
            )?;
            println!("{}", serde_json::to_string(&transfer)?);
        }
        ("accept-handoff", [transfer, successor_key]) => {
            let approval = verify(false)?;
            let transfer = wire::read_handoff(Path::new(transfer))?;
            let receipt = wire::accept_handoff(
                &approval,
                &transfer.handoff,
                transfer.excerpt.as_bytes(),
                Path::new(successor_key),
            )?;
            println!("{}", serde_json::to_string(&receipt)?);
        }
        ("record-handoff", [database, transfer, accepted]) => {
            let approval = verify(true)?;
            let transfer = wire::read_handoff(Path::new(transfer))?;
            let accepted = wire::read_envelope(Path::new(accepted))?;
            wire::record_handoff(
                &mut open_origin(&approval, database, false)?,
                &approval,
                &transfer.handoff,
                &accepted,
            )?;
            println!("{}", json!({"kind":"handoff_recorded"}));
        }
        ("recover-handoff", [database, observed]) => {
            let approval = verify(true)?;
            let observed = wire::read_envelope(Path::new(observed))?;
            let path = journal_path(&approval, JournalRole::Origin, Path::new(database), false)?;
            let origin = Origin::open_read_only(&path)?;
            let bytes = wire::recover_handoff(&origin, &approval, &observed)?;
            io::stdout().lock().write_all(&bytes)?;
        }
        _ => return Err("invalid M2 operation or inputs".into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args_os().skip(1).collect();
    match execute(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            if let Some(denial) = error.downcast_ref::<wire::RevokedStart>() {
                eprintln!("{}", json!(denial.envelope()));
            } else {
                eprintln!("{error}");
            }
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkout_status_accepts_only_the_expected_unstaged_readme_change() {
        assert!(status_matches(WorktreeState::Baseline, b""));
        assert!(!status_matches(WorktreeState::Baseline, b" M README.md\0"));
        assert!(status_matches(WorktreeState::BaselineOrApplied, b""));
        assert!(status_matches(
            WorktreeState::BaselineOrApplied,
            b" M README.md\0"
        ));
        assert!(status_matches(WorktreeState::Applied, b" M README.md\0"));
        assert!(!status_matches(WorktreeState::Applied, b""));
        assert!(!status_matches(WorktreeState::Applied, b"M  README.md\0"));
        assert!(!status_matches(
            WorktreeState::BaselineOrApplied,
            b" M README.md\0?? witness\0"
        ));
    }
}

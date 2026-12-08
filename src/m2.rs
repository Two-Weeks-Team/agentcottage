mod files;

use agent_collaboration_baseline::*;
use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::ExitCode,
    time::{SystemTime, UNIX_EPOCH},
};

const HELP: &str = "\
AgentCottage M2 file adapter

Usage: agent-collaboration-baseline m2 STEP ANCHOR PIN OUT [INPUTS...]
       agent-collaboration-baseline m2 connection-json OUT ORIGIN_DEVICE RECEIVER_DEVICE PAIRING ROUTE_ID ORIGIN_CONVERSATION

STEP                         INPUTS
verify-anchor
sign-enrollment              OWNER_KEY ENROLLMENT_SPEC
origin-enroll                CONNECTION OWNER_KEY SIGNED_ENROLLMENT
receiver-register            CONNECTION EXECUTOR_KEY
receiver-preparation         EXECUTOR_KEY
observer-baseline            CONNECTION OBSERVER_KEY PREPARATION
origin-prepare               CONNECTION OWNER_KEY PREPARATION BASELINE
sign-start                   EXECUTOR_KEY PREPARATION
observer-route-request       CONNECTION OBSERVER_KEY REQUEST
observer-route-start         CONNECTION OBSERVER_KEY REQUEST START
origin-issue                 CONNECTION OWNER_KEY REQUEST ROUTE_PROOF
origin-recover               CONNECTION OWNER_KEY REQUEST
receiver-apply               CONNECTION EXECUTOR_KEY REQUEST START APPEND ROUTE_PROOF
receiver-recover             EXECUTOR_KEY REQUEST START
receiver-seal                CONNECTION EXECUTOR_KEY REQUEST START
observer-offline             CONNECTION OBSERVER_KEY REQUEST
receiver-refuse-offline      CONNECTION EXECUTOR_KEY REQUEST OFFLINE_OBSERVATION
origin-record-offline        CONNECTION OWNER_KEY REQUEST OFFLINE_OBSERVATION OFFLINE_REFUSAL
observer-readback            CONNECTION OBSERVER_KEY REQUEST START [TERMINAL]
origin-settle                CONNECTION OWNER_KEY REQUEST START READBACK [TERMINAL]
origin-verify-revocation     CONNECTION OWNER_KEY REQUEST ROUTE_PROOF REFUSAL
origin-offer-handoff         CONNECTION OWNER_KEY REQUEST START READBACK EXCERPT
successor-accept             SUCCESSOR_KEY OFFER EXCERPT
origin-record-handoff        CONNECTION OWNER_KEY REQUEST START READBACK OFFER ACCEPTANCE
origin-recover-handoff       CONNECTION OWNER_KEY REQUEST START READBACK

ANCHOR is JSON with payload bytes, the four public keys in keys, and signatures
in owner, executor, observer, successor order. PIN is the independently supplied
64-digit hex public roster pin. CONNECTION is independently observed route JSON.
Role key files contain exactly 32 raw Ed25519 seed bytes. Store them outside a
Git repository in a 0700 parent directory with file mode 0600, owned by
the effective user running the command.
Create the run ledger with origin-enroll. It requires the owner's separately
signed enrollment inputs. Other origin commands open that ledger at the signed
path. connection-json packages observations collected through the approved
Orca route and does not contact either device.
The binary uses OS UTC time. Carry files over the approved route outside the CLI.
OUT names a new file. Signed receipts are written as original envelopes.
Handoff results carry the original offer and acceptance bytes in JSON arrays.
Exit 0 means success. Exit 1 means a refusal or hold was recorded.
Exit 2 means invalid input. Exit 3 means a procedure failed. Inspect and
recover from the enrolled journals before retrying.
";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    payload: Vec<u8>,
    keys: M2RoleKeys,
    signatures: [Vec<u8>; 4],
}

#[derive(Debug)]
enum Failure {
    Input(&'static str),
    InvalidEvidence(Error),
    Held(Error),
    Procedure(&'static str),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        match error {
            Error::StateFile(_) | Error::Sqlite(_) | Error::UnsupportedSchema(_) => {
                Self::Procedure("local state or journal operation failed")
            }
            Error::M2ClockUnavailable => Self::Procedure("OS clock is unavailable"),
            Error::M2RandomUnavailable => Self::Procedure("OS randomness is unavailable"),
            Error::M2InvalidAnchor
            | Error::M2SignatureDenied
            | Error::M2InvalidPayload
            | Error::M2OriginMismatch
            | Error::M2InvalidEnrollment
            | Error::M2PreparationMismatch
            | Error::M2ReceiverEvidenceMismatch
            | Error::M2HandoffConflict => Self::InvalidEvidence(error),
            _ => Self::Held(error),
        }
    }
}

struct Reply {
    bytes: Vec<u8>,
    denied: bool,
}

impl Reply {
    fn json(value: &impl Serialize) -> Result<Self, Failure> {
        let bytes =
            serde_json::to_vec(value).map_err(|_| Failure::Procedure("cannot serialize result"))?;
        Ok(Self::raw(bytes, false))
    }

    fn raw(bytes: Vec<u8>, denied: bool) -> Self {
        Self { bytes, denied }
    }

    fn denied(mut self) -> Self {
        self.denied = true;
        self
    }
}

pub(super) fn main(arguments: &[OsString]) -> ExitCode {
    if arguments.is_empty() || matches!(arguments, [arg] if arg == "--help" || arg == "-h") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    report(run(arguments, os_clock))
}

fn report(result: Result<bool, Failure>) -> ExitCode {
    match result {
        Ok(denied) => ExitCode::from(u8::from(denied)),
        Err(Failure::Input(message)) => {
            eprintln!("m2: {message}");
            ExitCode::from(2)
        }
        Err(Failure::InvalidEvidence(error)) => {
            eprintln!("m2: {error}");
            ExitCode::from(2)
        }
        Err(Failure::Procedure(reason)) => {
            eprintln!("m2: {reason}; inspect the enrolled journals before retrying");
            ExitCode::from(3)
        }
        Err(Failure::Held(_)) => {
            eprintln!("m2: result was not recorded; inspect the enrolled journals before retrying");
            ExitCode::from(3)
        }
    }
}

fn os_clock() -> Result<i64, Error> {
    unix_seconds(SystemTime::now())
}

fn unix_seconds(now: SystemTime) -> Result<i64, Error> {
    now.duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok())
        .ok_or(Error::M2ClockUnavailable)
}

fn run(arguments: &[OsString], clock: impl Fn() -> Result<i64, Error>) -> Result<bool, Failure> {
    if let [step, arguments @ ..] = arguments
        && step == "connection-json"
    {
        return connection_json(arguments);
    }
    let [step, anchor_file, pin_file, output_file, arguments @ ..] = arguments else {
        return Err(Failure::Input(
            "expected STEP ANCHOR PIN OUT [INPUTS...]; see m2 --help",
        ));
    };
    let step = step.to_str().ok_or(Failure::Input("invalid step name"))?;
    let bundle: Bundle = files::json(Path::new(anchor_file))?;
    let pin = files::pin(Path::new(pin_file))?;
    let anchor = VerifiedM2Anchor::verify(&bundle.payload, &bundle.keys, pin, &bundle.signatures)?;
    let run = Run {
        anchor,
        keys: bundle.keys,
        clock,
    };
    let out = files::Output::reserve(Path::new(output_file))?;
    let args = arguments.iter().map(PathBuf::from).collect::<Vec<_>>();
    let reply = match run.step(step, &args) {
        Err(Failure::Held(error)) => {
            Reply::json(&json!({"status": "held", "reason": error.to_string()}))?.denied()
        }
        other => other?,
    };
    out.write(&reply.bytes)?;
    Ok(reply.denied)
}

fn connection_json(args: &[OsString]) -> Result<bool, Failure> {
    let [output, origin, receiver, pairing, route, conversation] = args else {
        return Err(Failure::Input(
            "incorrect connection-json arguments; see m2 --help",
        ));
    };
    let identifier = |value: &OsString| {
        value
            .to_str()
            .map(str::to_owned)
            .ok_or(Failure::Input("invalid connection identifier"))
    };
    let connection = M2Connection {
        origin_device: identifier(origin)?,
        receiver_device: identifier(receiver)?,
        pairing: identifier(pairing)?,
        route_id: identifier(route)?,
        origin_conversation: identifier(conversation)?,
    };
    connection.validate()?;
    files::Output::reserve(Path::new(output))?.write(&Reply::json(&connection)?.bytes)?;
    Ok(false)
}

struct Run<C> {
    anchor: VerifiedM2Anchor,
    keys: M2RoleKeys,
    clock: C,
}

struct Origin {
    connection: M2Connection,
    key: SigningKey,
    ledger: Ledger,
}

struct Delivery {
    request: M2Envelope,
    start: Vec<u8>,
}

impl Delivery {
    fn read(request: &Path, start: &Path) -> Result<Self, Failure> {
        Ok(Self {
            request: files::json(request)?,
            start: files::read(start)?,
        })
    }

    fn as_ref(&self) -> M2Delivery<'_> {
        M2Delivery {
            request: &self.request,
            start: &self.start,
        }
    }
}

impl<C: Fn() -> Result<i64, Error>> Run<C> {
    fn key(&self, path: &Path, expected: [u8; 32]) -> Result<SigningKey, Failure> {
        let key = files::key(path, self.anchor.scope())?;
        if key.verifying_key().to_bytes() != expected {
            return Err(Error::M2SignatureDenied.into());
        }
        Ok(key)
    }

    fn connection(&self, path: &Path) -> Result<M2Connection, Failure> {
        let connection = files::json(path)?;
        if connection != self.anchor.scope().connection {
            return Err(Error::M2OriginMismatch.into());
        }
        Ok(connection)
    }

    fn origin(&self, connection: &Path, key: &Path) -> Result<Origin, Failure> {
        let connection = self.connection(connection)?;
        let key = self.key(key, self.keys.owner)?;
        let path = &self.anchor.scope().origin_journal;
        let metadata = path
            .symlink_metadata()
            .map_err(|_| Failure::Procedure("cannot inspect the enrolled origin ledger"))?;
        let canonical = path
            .canonicalize()
            .map_err(|_| Failure::Procedure("cannot resolve the enrolled origin ledger"))?;
        if !metadata.is_file() || canonical != *path {
            return Err(Failure::Input(
                "origin ledger must be at its canonical path",
            ));
        }
        let ledger = Ledger::open_existing(path)?;
        Ok(Origin {
            connection,
            key,
            ledger,
        })
    }

    fn receiver(&self) -> Result<M2Receiver, Failure> {
        Ok(M2Receiver::open(
            &self.anchor,
            &self.anchor.scope().receiver_journal,
        )?)
    }

    fn step(&self, command: &str, args: &[PathBuf]) -> Result<Reply, Failure> {
        let anchor = &self.anchor;
        let clock = &self.clock;
        match (command, args) {
            ("verify-anchor", []) => Reply::json(&json!({
                "status": "verified", "anchor_digest": anchor.digest(), "public_pin": m2_role_keys_pin(&self.keys),
            })),
            ("sign-enrollment", [key, spec]) => Reply::json(&sign_m2_enrollment(
                anchor,
                files::json(spec)?,
                &self.key(key, self.keys.owner)?,
            )?),
            ("origin-enroll", [connection, key, enrollment]) => Reply::json(&enroll_m2_origin(
                anchor,
                &self.connection(connection)?,
                &files::json(enrollment)?,
                &self.key(key, self.keys.owner)?,
                clock,
            )?),
            ("receiver-register", [connection, key]) => {
                let connection = self.connection(connection)?;
                let key = self.key(key, self.keys.executor)?;
                let receiver = M2Receiver::register(
                    anchor,
                    &anchor.scope().receiver_journal,
                    &connection,
                    &key,
                    clock,
                )?;
                Reply::json(&receiver.preparation()?)
            }
            ("receiver-preparation", [key]) => {
                self.key(key, self.keys.executor)?;
                Reply::json(&self.receiver()?.preparation()?)
            }
            ("observer-baseline", [connection, key, preparation]) => {
                Reply::json(&observe_m2_baseline(
                    anchor,
                    &self.connection(connection)?,
                    &files::json(preparation)?,
                    &self.key(key, self.keys.observer)?,
                    clock,
                )?)
            }
            ("origin-prepare", [connection, key, preparation, baseline]) => {
                let preparation = files::json(preparation)?;
                let baseline = files::json(baseline)?;
                let mut origin = self.origin(connection, key)?;
                let intent = origin.ledger.prepare_m2_origin(
                    anchor,
                    &origin.connection,
                    &preparation,
                    &baseline,
                    clock,
                )?;
                Reply::json(&json!({
                    "status": "prepared", "execution": intent.request, "route_id": intent.route_id,
                    "target_id": intent.target.id, "before_digest": intent.target.digest,
                    "after_digest": intent.effect_digest,
                }))
            }
            ("sign-start", [key, preparation]) => Reply::json(&sign_m2_start_request(
                anchor,
                &files::json(preparation)?,
                &self.key(key, self.keys.executor)?,
                clock,
            )?),
            ("observer-route-request", [connection, key, request]) => {
                Reply::json(&attest_m2_request_route(
                    anchor,
                    &self.connection(connection)?,
                    &files::json(request)?,
                    &self.key(key, self.keys.observer)?,
                    clock,
                )?)
            }
            ("observer-route-start", [connection, key, request, start]) => {
                Reply::json(&attest_m2_start_route(
                    anchor,
                    &self.connection(connection)?,
                    Delivery::read(request, start)?.as_ref(),
                    &self.key(key, self.keys.observer)?,
                    clock,
                )?)
            }
            ("origin-issue", [connection, key, request, proof]) => {
                let request: M2Envelope = files::json(request)?;
                let proof = files::json(proof)?;
                let mut origin = self.origin(connection, key)?;
                verify_m2_live_route_binding(anchor, &origin.connection, &proof, request.digest())?;
                let attempt = origin.ledger.issue_m2_start(
                    anchor,
                    &origin.connection,
                    &request,
                    &origin.key,
                    &proof,
                    clock,
                )?;
                Ok(match attempt {
                    M2StartAttempt::Issued(bytes) | M2StartAttempt::Replay(bytes) => {
                        Reply::raw(bytes, false)
                    }
                    M2StartAttempt::Revoked { receipt, .. } => Reply::raw(receipt, true),
                })
            }
            ("origin-recover", [connection, key, request]) => {
                let request = files::json(request)?;
                let origin = self.origin(connection, key)?;
                let bytes = origin
                    .ledger
                    .recover_m2_start(anchor, &origin.connection, &request)?;
                Ok(Reply::raw(bytes, false))
            }
            ("receiver-apply", [connection, key, request, start, append, proof]) => {
                let connection = self.connection(connection)?;
                let key = self.key(key, self.keys.executor)?;
                let delivery = Delivery::read(request, start)?;
                let append = files::read(append)?;
                if sha256(&append) != anchor.scope().checkout.append_digest {
                    return Err(Failure::Input("append bytes do not match the anchor"));
                }
                let proof = files::json(proof)?;
                verify_m2_live_route_binding(anchor, &connection, &proof, sha256(&delivery.start))?;
                let bytes = self.receiver()?.apply(
                    anchor,
                    &connection,
                    M2Apply {
                        delivery: delivery.as_ref(),
                        append: &append,
                        route_proof: &proof,
                    },
                    &key,
                    clock,
                )?;
                let signed: M2Envelope = serde_json::from_slice(&bytes)
                    .map_err(|_| Failure::Procedure("cannot decode local result"))?;
                let terminal: M2ReceiverTerminal = serde_json::from_slice(&signed.payload)
                    .map_err(|_| Failure::Procedure("cannot decode local result"))?;
                Ok(Reply::raw(
                    bytes,
                    terminal.outcome == M2TerminalOutcome::SealedAbsent,
                ))
            }
            ("receiver-recover", [key, request, start]) => {
                self.key(key, self.keys.executor)?;
                let delivery = Delivery::read(request, start)?;
                let bytes = self.receiver()?.recover(anchor, delivery.as_ref())?;
                Ok(Reply::raw(bytes, false))
            }
            ("receiver-seal", [connection, key, request, start]) => {
                let connection = self.connection(connection)?;
                let key = self.key(key, self.keys.executor)?;
                let delivery = Delivery::read(request, start)?;
                let bytes = self.receiver()?.seal_absence(
                    anchor,
                    &connection,
                    delivery.as_ref(),
                    &key,
                    clock,
                )?;
                Ok(Reply::raw(bytes, false))
            }
            ("observer-offline", [connection, key, request]) => Reply::json(&observe_m2_offline(
                anchor,
                &self.connection(connection)?,
                &files::json(request)?,
                &self.key(key, self.keys.observer)?,
                clock,
            )?),
            ("receiver-refuse-offline", [connection, key, request, proof]) => {
                let connection = self.connection(connection)?;
                let key = self.key(key, self.keys.executor)?;
                let bytes = self.receiver()?.refuse_offline(
                    anchor,
                    &connection,
                    &files::json(request)?,
                    &files::json(proof)?,
                    &key,
                    clock,
                )?;
                Ok(Reply::raw(bytes, true))
            }
            ("origin-record-offline", [connection, key, request, proof, refusal]) => {
                let request = files::json(request)?;
                let proof = files::json(proof)?;
                let bytes = files::read(refusal)?;
                let mut origin = self.origin(connection, key)?;
                origin.ledger.record_m2_offline(
                    anchor,
                    &origin.connection,
                    &request,
                    &proof,
                    &bytes,
                )?;
                Ok(Reply::raw(bytes, true))
            }
            ("observer-readback", [connection, key, request, start, terminal @ ..])
                if terminal.len() <= 1 =>
            {
                let connection = self.connection(connection)?;
                let key = self.key(key, self.keys.observer)?;
                let delivery = Delivery::read(request, start)?;
                let terminal = read_optional(terminal)?;
                let envelope = observe_m2_target(
                    anchor,
                    &connection,
                    delivery.as_ref(),
                    terminal.as_deref(),
                    &key,
                    clock,
                )?;
                let readback: M2Readback = serde_json::from_slice(&envelope.payload)
                    .map_err(|_| Failure::Procedure("cannot decode local result"))?;
                let mut reply = Reply::json(&envelope)?;
                reply.denied = readback.checkout.is_none();
                Ok(reply)
            }
            ("origin-settle", [connection, key, request, start, readback, terminal @ ..])
                if terminal.len() <= 1 =>
            {
                let delivery = Delivery::read(request, start)?;
                let readback = files::json(readback)?;
                let terminal = read_optional(terminal)?;
                let mut origin = self.origin(connection, key)?;
                let status = origin.ledger.settle_m2_target(
                    anchor,
                    &origin.connection,
                    delivery.as_ref(),
                    &readback,
                    terminal.as_deref(),
                    clock,
                )?;
                let reply =
                    Reply::json(&json!({"status": format!("{status:?}"), "readback": readback}))?;
                Ok(
                    if matches!(
                        status,
                        TargetSettlement::Confirmed | TargetSettlement::Absent
                    ) {
                        reply
                    } else {
                        reply.denied()
                    },
                )
            }
            ("origin-verify-revocation", [connection, key, request, proof, refusal]) => {
                let origin = self.origin(connection, key)?;
                let owner = FixtureCaller::from_trusted_adapter(&anchor.scope().actors.owner);
                let status = origin
                    .ledger
                    .appointment_status(&owner, &anchor.scope().authority.appointment_id)?;
                let cutoff = status.cutoff.ok_or(Error::AppointmentInactive)?;
                Reply::json(&verify_m2_revocation(
                    anchor,
                    &files::json(request)?,
                    &files::json(proof)?,
                    &files::read(refusal)?,
                    &cutoff,
                )?)
            }
            ("origin-offer-handoff", [connection, key, request, start, readback, excerpt]) => {
                let delivery = Delivery::read(request, start)?;
                let source = M2HandoffSource {
                    delivery: delivery.as_ref(),
                    readback: &files::json(readback)?,
                };
                let excerpt = files::read(excerpt)?;
                let mut origin = self.origin(connection, key)?;
                let bytes = origin.ledger.offer_m2_handoff(
                    anchor,
                    &origin.connection,
                    source,
                    &excerpt,
                    &origin.key,
                    clock,
                )?;
                Ok(Reply::raw(bytes, false))
            }
            ("successor-accept", [key, offer, excerpt]) => {
                let key = self.key(key, self.keys.successor)?;
                let bytes = accept_m2_handoff(
                    anchor,
                    &files::read(offer)?,
                    &files::read(excerpt)?,
                    &key,
                    clock,
                )?;
                Ok(Reply::raw(bytes, false))
            }
            (
                "origin-record-handoff",
                [connection, key, request, start, readback, offer, acceptance],
            ) => {
                let delivery = Delivery::read(request, start)?;
                let source = M2HandoffSource {
                    delivery: delivery.as_ref(),
                    readback: &files::json(readback)?,
                };
                let offer = files::read(offer)?;
                let acceptance = files::read(acceptance)?;
                let mut origin = self.origin(connection, key)?;
                Reply::json(&origin.ledger.record_m2_handoff(
                    anchor,
                    &origin.connection,
                    source,
                    &offer,
                    &acceptance,
                    clock,
                )?)
            }
            ("origin-recover-handoff", [connection, key, request, start, readback]) => {
                let delivery = Delivery::read(request, start)?;
                let source = M2HandoffSource {
                    delivery: delivery.as_ref(),
                    readback: &files::json(readback)?,
                };
                let origin = self.origin(connection, key)?;
                Reply::json(&origin.ledger.recover_m2_handoff(
                    anchor,
                    &origin.connection,
                    source,
                )?)
            }
            _ => Err(Failure::Input(
                "unknown step or incorrect file arguments; see m2 --help",
            )),
        }
    }
}

fn read_optional(paths: &[PathBuf]) -> Result<Option<Vec<u8>>, Failure> {
    paths.first().map(|path| files::read(path)).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn invalid_os_clock_produces_procedure_exit() {
        let result = unix_seconds(UNIX_EPOCH - Duration::from_secs(1));
        assert!(matches!(result, Err(Error::M2ClockUnavailable)));
        assert_eq!(
            report(result.map(|_| false).map_err(Failure::from)),
            ExitCode::from(3)
        );
    }
}

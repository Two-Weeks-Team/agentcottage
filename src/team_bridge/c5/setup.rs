//! First-publication checks, preparation, and receipts on the paired owner's private pipe.

use super::{
    Action, CacheCandidateParentSource, Context, Parent, Value, identifier, json, publication,
};
use crate::{
    AppointmentAuthority, CacheCandidatePlan, CacheCandidateSetup, CacheSetupEnrollment,
    CacheSetupReader, CaseSpec, FixtureCaller, Ledger, ProjectScope, SourceObservation, Window,
    sha256,
};
use serde::Deserialize;
use std::path::Path;

/// The local parent supplies these attestations after authenticating the
/// parties and separately checking the current case-purpose consent. The
/// control pipe carries this proof; stdin only selects the matching action.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Preparation {
    consent: AuthorizedCase,
    source: AuthenticatedSource,
    owner_read_grant: String,
    researcher: Member,
    reviewer: Member,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthorizedCase {
    registration: String,
    project: ProjectScope,
    target: String,
    window: Window,
    max_source_age: i64,
}

/// The parent independently authenticates the publisher for this exact
/// observation and provides its approved digest and authentication window.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AuthenticatedSource {
    publisher: String,
    session_id: String,
    window: Window,
    document: String,
    revision: i64,
    observed_at: i64,
    effective: Window,
    digest: [u8; 32],
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Member {
    actor: String,
    appointment: AppointmentAuthority,
    read_grant: String,
}

impl Member {
    fn bind<'a>(&'a self, actor: &'a FixtureCaller) -> CacheSetupReader<'a> {
        CacheSetupReader {
            actor,
            appointment: &self.appointment,
            read_grant: &self.read_grant,
        }
    }
}

pub(super) fn respond(
    parent: &Parent,
    context: &Context,
    owner: &FixtureCaller,
    plan: &CacheCandidatePlan,
    input: &Preparation,
    now: i64,
    action: Action,
) -> Option<Value> {
    let registration = &context.registration;
    let consent = &context.consent;
    let authorized = &input.consent;
    let source = &input.source;
    if authorized.registration != context.scope()
        || authorized.window.from < consent.window.from
        || authorized.window.until > consent.window.until.min(registration.window.until)
        || authorized.window.from > now
        || now >= authorized.window.until
        || !identifier(&source.publisher)
        || !identifier(&source.session_id)
        || source.session_id == parent.session_id
        || source.window.from < 0
        || source.window.from > now
        || now >= source.window.until
        || sha256(source.body.as_bytes()) != source.digest
    {
        return None;
    }

    let enrollment = CacheSetupEnrollment {
        id: &registration.id,
        owner: &registration.owner,
        device: &registration.device,
        physical_id: &registration.physical_id,
        registration_generation: registration.generation,
        consent_generation: consent.generation,
        registration_window: registration.window,
        consent_window: consent.window,
    };
    let case = CaseSpec {
        scope: authorized.project.wiki.clone(),
        target: authorized.target.clone(),
        window: authorized.window,
        max_source_age: authorized.max_source_age,
    };
    let observation = SourceObservation {
        document: source.document.clone(),
        revision: source.revision,
        observed_at: source.observed_at,
        effective: source.effective,
        body: source.body.clone(),
    };
    let publisher = FixtureCaller::from_trusted_adapter(&source.publisher);
    let researcher = FixtureCaller::from_trusted_adapter(&input.researcher.actor);
    let reviewer = FixtureCaller::from_trusted_adapter(&input.reviewer.actor);
    let request = CacheCandidateSetup {
        enrollment: &enrollment,
        project: &authorized.project,
        case: &case,
        plan,
        observation: &observation,
        owner_read_grant: &input.owner_read_grant,
        researcher: input.researcher.bind(&researcher),
        reviewer: input.reviewer.bind(&reviewer),
    };
    let (status, result) = match action {
        Action::CheckInputs => {
            let ledger = super::super::open_readback_ledger().ok()?;
            ledger
                .check_cache_candidate_inputs(owner, &publisher, &request, now)
                .ok()?;
            return Some(json!({"status":"ok"}));
        }
        Action::PrepareSource => {
            // Do not initialize or migrate before the atomic preparation.
            let mut ledger = Ledger::open_enrolled_for_write(Path::new("team.sqlite3")).ok()?;
            let result = ledger
                .setup_cache_candidate(owner, &publisher, &request, || now)
                .ok()?;
            ("ok", result)
        }
        Action::PrepareReceipt => {
            let ledger = super::super::open_readback_ledger().ok()?;
            let result = ledger
                .cache_candidate_prepare_receipt(owner, &publisher, &request, now)
                .ok()?;
            ("recorded", result)
        }
        _ => return None,
    };
    let source = CacheCandidateParentSource {
        evidence_id: result.evidence_id,
        version: result.version,
    };
    Some(json!({"status":status, "publication":publication(source)}))
}

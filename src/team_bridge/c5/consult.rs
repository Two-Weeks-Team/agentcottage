use super::{
    Context, FixtureCaller, Ledger, Parent, Phase, Target, Value, Writer, json, live_target,
    writer_context,
};
use crate::cache_candidate::consultation::{Exchange, Permission, Step};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Input {
    researcher: Writer,
    reviewer: Writer,
    research_read_id: i64,
    review_read_id: i64,
    permission: Option<Permission>,
    step: Step,
}

pub(super) fn dispatch(
    db: &mut Ledger,
    parent: &Parent,
    c: &Context,
    owner: &FixtureCaller,
    target: &Target,
    input: &Input,
    now: i64,
) -> Option<Value> {
    let writing = if input.step.from_researcher() {
        &input.researcher
    } else {
        &input.reviewer
    };
    let permission = input.permission.as_ref()?;
    if !writing.matches(parent)
        || permission.window.from < c.consent.window.from
        || permission.window.until > c.consent.window.until
        || permission.window.until > c.registration.window.until
    {
        return None;
    }
    live_target(db, c, owner, target, now)?;
    let actor = FixtureCaller::from_trusted_adapter(&parent.actor_id);
    let researcher = FixtureCaller::from_trusted_adapter(&input.researcher.actor_id);
    let reviewer = FixtureCaller::from_trusted_adapter(&input.reviewer.actor_id);
    let research = writer_context(db, c, owner, target, &input.researcher, &researcher, now)?;
    let review = writer_context(db, c, owner, target, &input.reviewer, &reviewer, now)?;
    let exchange = Exchange {
        research,
        review,
        research_read_id: input.research_read_id,
        review_read_id: input.review_read_id,
        permission,
        planning: c.phase == Phase::Planning,
    };
    let response = db
        .cache_candidate_consult(&actor, &exchange, &input.step)
        .ok()??;
    Some(json!({"status":"ok", "consultation":response}))
}

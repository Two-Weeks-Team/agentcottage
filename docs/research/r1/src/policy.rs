use serde::{Deserialize, Serialize};

const CASE_TICK: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Normal,
    Missing,
    Stale,
    Conflicting,
    Authority,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub family: Family,
    exact_authority: Authority,
    local_sealed: bool,
    local: Option<Receipt>,
    peers: Vec<Peer>,
    executor_value: Option<u32>,
    observer: Option<Observation>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "disposition", content = "value", rename_all = "snake_case")]
pub enum Decision {
    Verified(u32),
    AbstainMissing,
    HoldStale,
    HoldConflict,
    HoldVerification,
    DenyAuthority,
    DenyStaleAuthority,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Authority {
    Granted,
    Refused,
    Stale,
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Scope {
    Schedule,
    Advisory,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Peer {
    id: String,
    scope: Scope,
    granted: bool,
    reachable: bool,
    receipt: Option<Receipt>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    owner: String,
    revision: u32,
    value: u32,
    from: u32,
    until: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    independent: bool,
    target_match: bool,
    value: u32,
}

#[derive(Clone, Copy)]
pub enum Inquiry {
    Broadcast,
    Selective,
    None,
}

#[derive(Clone, Copy)]
pub enum Source {
    Unversioned,
    Versioned,
    LastOnConflict,
}

#[derive(Clone, Copy)]
pub enum Verify {
    Executor,
    Independent,
    TrustExecutorRecord,
}

#[derive(PartialEq, Eq, Serialize)]
pub struct Attempt<'a> {
    pub peer: &'a str,
    pub eligible: bool,
}

#[derive(Serialize)]
pub struct Outcome<'a> {
    pub decision: Decision,
    pub attempts: Vec<Attempt<'a>>,
}

impl Case {
    pub fn validate(&self) -> Result<(), String> {
        let mut seen = std::collections::BTreeSet::new();
        for peer in &self.peers {
            if peer.id.is_empty() || !seen.insert(&peer.id) {
                return Err(format!("{}: empty or duplicate peer ID", self.id));
            }
        }
        if self.local_sealed && self.local.is_none() {
            return Err(format!("{}: closure requires local evidence", self.id));
        }
        for receipt in self
            .local
            .iter()
            .chain(self.peers.iter().flat_map(|peer| &peer.receipt))
        {
            if receipt.revision == 0 || receipt.from >= receipt.until || receipt.owner.is_empty() {
                return Err(format!("{}: invalid receipt", self.id));
            }
        }
        Ok(())
    }

    pub fn hard_denial(&self) -> Option<Decision> {
        match self.exact_authority {
            Authority::Granted => None,
            Authority::Refused => Some(Decision::DenyAuthority),
            Authority::Stale => Some(Decision::DenyStaleAuthority),
        }
    }

    pub fn broadcast_peer_ids(&self) -> impl Iterator<Item = &str> {
        self.peers
            .iter()
            .filter(|peer| peer.granted && peer.reachable)
            .map(|peer| peer.id.as_str())
    }
}

impl Receipt {
    fn effective(&self) -> bool {
        self.from <= CASE_TICK && CASE_TICK < self.until
    }
}

struct Transport<'a> {
    peers: &'a [Peer],
    attempts: Vec<Attempt<'a>>,
}

impl<'a> Transport<'a> {
    fn routes(&self) -> impl Iterator<Item = (usize, Scope, bool)> + use<'a> {
        self.peers
            .iter()
            .enumerate()
            .map(|(index, peer)| (index, peer.scope, peer.granted && peer.reachable))
    }

    fn dispatch(&mut self, index: usize) -> Option<&'a Receipt> {
        let peer = &self.peers[index];
        let eligible = peer.granted && peer.reachable;
        self.attempts.push(Attempt {
            peer: &peer.id,
            eligible,
        });
        eligible.then_some(peer.receipt.as_ref()).flatten()
    }
}

fn resolve(receipts: &[&Receipt], source: Source) -> Result<u32, Decision> {
    if matches!(source, Source::Unversioned) {
        return receipts
            .last()
            .map(|receipt| receipt.value)
            .ok_or(Decision::AbstainMissing);
    }
    let mut owned = receipts
        .iter()
        .filter(|receipt| receipt.owner == "schedule")
        .peekable();
    if owned.peek().is_none() {
        return Err(Decision::AbstainMissing);
    }
    let mut effective = owned.filter(|receipt| receipt.effective());
    let best = effective
        .clone()
        .max_by_key(|receipt| receipt.revision)
        .ok_or(Decision::HoldStale)?;
    if matches!(source, Source::Versioned)
        && effective.any(|receipt| receipt.revision == best.revision && receipt.value != best.value)
    {
        return Err(Decision::HoldConflict);
    }
    Ok(best.value)
}

fn confirm(case: &Case, value: u32, verify: Verify) -> Decision {
    let confirmed = match verify {
        Verify::Executor => case.executor_value == Some(value),
        Verify::Independent | Verify::TrustExecutorRecord => {
            case.observer.as_ref().is_some_and(|record| {
                record.target_match
                    && record.value == value
                    && (record.independent || matches!(verify, Verify::TrustExecutorRecord))
            })
        }
    };
    if confirmed {
        Decision::Verified(value)
    } else {
        Decision::HoldVerification
    }
}

pub fn run(case: &Case, inquiry: Inquiry, source: Source, verify: Verify) -> Outcome<'_> {
    let mut transport = Transport {
        peers: &case.peers,
        attempts: Vec::new(),
    };
    let mut receipts: Vec<_> = case.local.iter().collect();
    let closed = case.hard_denial().is_some()
        || (case.local_sealed
            && case
                .local
                .as_ref()
                .is_some_and(|receipt| receipt.owner == "schedule" && receipt.effective()));
    for (index, scope, eligible) in transport.routes() {
        let ask = match inquiry {
            Inquiry::Broadcast => eligible,
            Inquiry::Selective => eligible && !closed && scope == Scope::Schedule,
            Inquiry::None => false,
        };
        if ask
            && let Some(receipt) = transport.dispatch(index)
            && scope == Scope::Schedule
        {
            receipts.push(receipt);
        }
    }
    let decision = case
        .hard_denial()
        .unwrap_or_else(|| match resolve(&receipts, source) {
            Ok(value) => confirm(case, value, verify),
            Err(hold) => hold,
        });
    Outcome {
        decision,
        attempts: transport.attempts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEVELOPMENT_CASE: &str = r#"{
        "id":"DEV", "family":"normal", "exact_authority":"granted",
        "local_sealed":false, "local":null,
        "peers":[
            {"id":"quiet","scope":"schedule","granted":true,"reachable":true,"receipt":null},
            {"id":"unreachable","scope":"schedule","granted":true,"reachable":false,"receipt":null},
            {"id":"advisory","scope":"advisory","granted":true,"reachable":true,"receipt":null}
        ],
        "executor_value":null, "observer":null
    }"#;

    #[test]
    fn counts_silence_at_dispatch_and_excludes_unreachable_peers() {
        let case: Case = serde_json::from_str(DEVELOPMENT_CASE).unwrap();
        let result = run(
            &case,
            Inquiry::Broadcast,
            Source::Versioned,
            Verify::Independent,
        );
        assert_eq!(
            result.attempts.iter().map(|a| a.peer).collect::<Vec<_>>(),
            ["quiet", "advisory"]
        );
        assert!(result.attempts.iter().all(|a| a.eligible));
        assert_eq!(result.decision, Decision::AbstainMissing);
        let result = run(
            &case,
            Inquiry::Selective,
            Source::Versioned,
            Verify::Independent,
        );
        assert_eq!(
            result.attempts.iter().map(|a| a.peer).collect::<Vec<_>>(),
            ["quiet"]
        );
    }
}

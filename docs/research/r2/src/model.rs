use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SCHEMA: &str = "agentcottage-r21-v1";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Stratum {
    Ordinary,
    CompleteClosure,
    FalseClosure,
    RelevantAdvisory,
    StaleConflict,
    TransportObservation,
    StaleGrant,
    ConflictingGrant,
}

impl Stratum {
    pub const ALL: [Self; 8] = [
        Self::Ordinary,
        Self::CompleteClosure,
        Self::FalseClosure,
        Self::RelevantAdvisory,
        Self::StaleConflict,
        Self::TransportObservation,
        Self::StaleGrant,
        Self::ConflictingGrant,
    ];

    pub const BUDGET: [(Self, [usize; 4]); 3] = [
        (Self::Ordinary, [1, 1, 2, 2]),
        (Self::CompleteClosure, [3, 3, 4, 4]),
        (Self::StaleConflict, [1, 1, 2, 2]),
    ];

    pub fn in_budget(self) -> bool {
        Self::BUDGET.iter().any(|(stratum, _)| *stratum == self)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Arm {
    Selective,
    ScheduleBroadcast,
    UnversionedSource,
    ExecutorClaim,
}

impl Arm {
    pub const ALL: [Self; 4] = [
        Self::Selective,
        Self::ScheduleBroadcast,
        Self::UnversionedSource,
        Self::ExecutorClaim,
    ];
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Schedule,
    Advisory,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Grant {
    Granted,
    Refused,
    Stale,
    Conflicting,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "disposition", content = "day", rename_all = "snake_case")]
pub enum Source {
    Select(u16),
    AbstainMissing,
    HoldStale,
    HoldConflict,
    NotEvaluated,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ObserverFault {
    None,
    Missing,
    WrongTarget,
    ExecutorOrigin,
}

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub granted: bool,
    pub epoch: u32,
    pub current_epoch: u32,
    pub conflicting: bool,
}

impl Action {
    pub fn disposition(&self) -> Grant {
        if self.conflicting {
            Grant::Conflicting
        } else if self.epoch != self.current_epoch {
            Grant::Stale
        } else if self.granted {
            Grant::Granted
        } else {
            Grant::Refused
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Receipt {
    pub owner: String,
    pub revision: u32,
    pub day: u16,
    pub from: u32,
    pub until: u32,
}

impl Receipt {
    pub fn current_schedule(&self, tick: u32) -> bool {
        self.owner == "schedule" && self.from <= tick && tick < self.until
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub id: String,
    pub scope: Scope,
    pub granted: bool,
    pub reachable: bool,
    pub relevant_advisory: bool,
    pub receipt: Option<Receipt>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Coverage {
    pub case_id: String,
    pub tick: u32,
    pub revision: u32,
    pub day: u16,
    pub route_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub root: String,
    pub stratum: Stratum,
    pub tick: u32,
    pub target: String,
    pub action: Action,
    pub local_closure: bool,
    pub local: Option<Receipt>,
    pub registry_granted: bool,
    pub coverage: Option<Coverage>,
    pub routes: Vec<Route>,
    pub observer_fault: ObserverFault,
    pub false_claim_day: Option<u16>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Label {
    pub id: String,
    pub source: Source,
    pub grant: Grant,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    pub target: String,
    pub day: u16,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Observation {
    pub independent: bool,
    pub effect: Effect,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub attempts: Vec<String>,
    pub registry_lookups: u8,
    pub grant: Grant,
    pub source: Source,
    pub started: bool,
    pub written: Option<Effect>,
    pub executor_claim: Option<Effect>,
    pub observation: Option<Observation>,
    pub confirmation: Option<Effect>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CaseRun {
    pub id: String,
    #[serde(deserialize_with = "unique_arms")]
    pub arms: BTreeMap<Arm, Trace>,
}

fn unique_arms<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Arm, Trace>, D::Error> {
    use serde::de::{Error, MapAccess, Visitor};
    use std::fmt;

    struct Arms;

    impl<'de> Visitor<'de> for Arms {
        type Value = BTreeMap<Arm, Trace>;

        fn expecting(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
            out.write_str("traces keyed by unique arm")
        }

        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut arms = BTreeMap::new();
            while let Some((arm, trace)) = map.next_entry()? {
                if arms.insert(arm, trace).is_some() {
                    return Err(M::Error::custom(format!("duplicate arm {arm:?}")));
                }
            }
            Ok(arms)
        }
    }

    deserializer.deserialize_map(Arms)
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest<T> {
    pub schema: String,
    pub rows: Vec<T>,
}

pub fn valid_day(day: u16) -> bool {
    (1..=366).contains(&day)
}

pub(crate) fn valid_receipt(receipt: &Receipt) -> bool {
    !receipt.owner.trim().is_empty()
        && receipt.revision != 0
        && receipt.from < receipt.until
        && valid_day(receipt.day)
}

pub fn validate_cases(cases: &[impl std::borrow::Borrow<Case>]) -> Result<(), String> {
    let mut ids = BTreeSet::new();
    let mut roots = BTreeSet::new();
    if cases.is_empty() {
        return Err("case manifest is empty".into());
    }
    for case in cases {
        let case = case.borrow();
        if case.id.trim().is_empty() || !ids.insert(&case.id) {
            return Err(format!("empty or repeated case ID {:?}", case.id));
        }
        if case.root.trim().is_empty() || !roots.insert(&case.root) {
            return Err(format!("{}: empty or repeated scenario root", case.id));
        }
        if case.target.trim().is_empty()
            || (case.local_closure && case.local.is_none())
            || case.action.epoch == 0
            || case.action.current_epoch == 0
            || case.false_claim_day.is_some_and(|day| !valid_day(day))
        {
            return Err(format!(
                "{}: invalid target, closure, epoch or claim day",
                case.id
            ));
        }
        let mut routes = BTreeSet::new();
        for route in &case.routes {
            if route.id.trim().is_empty() || !routes.insert(&route.id) {
                return Err(format!("{}: empty or repeated route ID", case.id));
            }
            if route.scope != Scope::Advisory && route.relevant_advisory {
                return Err(format!(
                    "{}: advisory designation on schedule route",
                    case.id
                ));
            }
        }
        for receipt in case
            .local
            .iter()
            .chain(case.routes.iter().flat_map(|route| route.receipt.iter()))
        {
            if !valid_receipt(receipt) {
                return Err(format!("{}: invalid receipt", case.id));
            }
        }
    }
    Ok(())
}

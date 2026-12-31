use super::{Date, Regime};
use crate::{data::CountryDef, ids::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! named { ($n:ident, $first:ident = $fid:literal $(, $v:ident = $id:literal)*) => {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum $n { #[default] $first $(, $v)* }
    impl $n {
        pub const ALL: &'static [$n] = &[$n::$first $(, $n::$v)*];
        pub fn id(self) -> &'static str { match self { $n::$first => $fid $(, $n::$v => $id)* } }
        pub fn parse(s: &str) -> Option<$n> { Self::ALL.iter().copied().find(|x| x.id() == s) }
    }
}}
named!(Passing, Cession = "cession", Annexation = "annexation", Secession = "secession", Union = "union", Partition = "partition", Restitution = "restitution", Sale = "sale");
named!(Basis, Treaty = "treaty", Plebiscite = "plebiscite", Conquest = "conquest", Declaration = "declaration", Consent = "consent");
named!(Coin, Own = "own", Keep = "keep");
named!(Question, Independence = "independence", Join = "join");

impl Basis {
    pub fn lawful(self) -> bool { !matches!(self, Basis::Conquest | Basis::Declaration) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Handover {
    pub id: u32, pub kind: Passing, pub basis: Basis, pub from: CountryId, pub to: Option<CountryId>,
    pub state: Option<String>, pub regions: Vec<RegionId>, pub by: Option<CountryId>,
    pub debt: f64, pub coin: Coin, pub army: f64, pub regime: Option<Regime>, pub support: f64, pub price: f64,
    pub due: Date, pub cause: CauseId,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Handed { pub region: RegionId, pub from: CountryId, pub to: CountryId, pub date: Date, pub kind: Passing, pub basis: Basis, pub cause: CauseId }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim { pub region: RegionId, pub by: CountryId, pub weight: f64, pub since: Date, pub key: String, pub cause: Option<CauseId> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Statehood { pub country: CountryId, pub parent: CountryId, pub since: Date, pub basis: Basis, pub def: CountryDef, pub recognised: Vec<CountryId>, pub ended: Option<Date>, pub cause: CauseId }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LandContest { pub id: u32, pub holder: CountryId, pub loser: CountryId, pub regions: Vec<RegionId>, pub since: Date, pub kind: Passing, pub basis: Basis, pub accepted: Vec<CountryId>, #[serde(skip_serializing_if = "BTreeMap::is_empty")] pub stance: BTreeMap<CountryId, f64>, pub turned: Vec<CountryId>, pub breaks: bool, pub settled: Option<Date>, pub cause: CauseId }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exile { pub country: CountryId, pub since: Date, pub by: CountryId, pub home: Option<CountryId>, pub leader: PersonId, pub recognised: Vec<CountryId>, pub ended: Option<Date> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Poll {
    pub id: u32, pub region: RegionId, pub country: CountryId, pub by: CountryId, pub question: Question, pub to: Option<CountryId>, pub state: Option<String>,
    pub called: Date, pub on: Date, pub held: bool, pub agreed: bool, pub yes: f64, pub turnout: f64, pub groups: Vec<f64>, pub why: Vec<(String, f64)>, pub cause: CauseId,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LandCrisis {
    pub id: u32, pub regions: Vec<RegionId>, pub country: CountryId, pub since: Date, pub stage: String, pub support: f64, pub state: Option<String>,
    pub leader: Option<PersonId>, pub by: Option<CountryId>, pub answer: Option<String>, pub ended: Option<Date>, pub outcome: String, pub cause: CauseId,
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Selfrule { pub autonomy: f64, pub since: Date, pub cause: Option<CauseId>, pub drive: f64, pub goal: f64, pub asked: Option<Date> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Territory {
    pub next: u32, pub stamp: u32,
    pub queue: Vec<Handover>, pub past: Vec<Handed>, pub claims: Vec<Claim>, pub states: Vec<Statehood>,
    pub contests: Vec<LandContest>, pub exiles: Vec<Exile>, pub polls: Vec<Poll>, pub crises: Vec<LandCrisis>, pub rule: BTreeMap<RegionId, Selfrule>,
}
impl LandContest { pub fn by_treaty(&self, c: CountryId) -> bool { c == self.loser && self.basis.lawful() } }
impl Territory {
    pub fn is_empty(&self) -> bool {
        self.next == 0 && self.stamp == 0 && self.queue.is_empty() && self.past.is_empty() && self.claims.is_empty() && self.states.is_empty() && self.contests.is_empty() && self.exiles.is_empty() && self.polls.is_empty() && self.crises.is_empty() && self.rule.is_empty()
    }
    pub fn id(&mut self) -> u32 { self.next += 1; self.next }
    pub fn autonomy(&self, r: RegionId) -> f64 { self.rule.get(&r).map_or(0.0, |x| x.autonomy) }
    pub fn claim(&self, by: CountryId, r: RegionId) -> f64 { self.claims.iter().filter(|c| c.by == by && c.region == r).map(|c| c.weight).fold(0.0, f64::max) }
    pub fn moving(&self, r: RegionId) -> bool { self.queue.iter().any(|h| h.regions.contains(&r)) }
    pub fn statehood(&self, c: CountryId) -> Option<&Statehood> { self.states.iter().rev().find(|s| s.country == c) }
    pub fn recognised(&self, c: CountryId, by: CountryId) -> bool { c == by || self.statehood(c).is_none_or(|s| s.recognised.contains(&by)) }
    pub fn contest(&self, r: RegionId) -> Option<&LandContest> { self.contests.iter().rev().find(|x| x.settled.is_none() && x.regions.contains(&r)) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved { pub region: RegionId, pub was: usize, pub now: usize }

#[derive(Clone, Debug)]
pub struct Change {
    pub id: u32, pub kind: Passing, pub basis: Basis, pub from: CountryId, pub to: CountryId, pub by: Option<CountryId>,
    pub founded: bool, pub ended: bool,
    pub moved: Vec<Moved>, pub kept: Vec<Option<usize>>, pub old_capital: RegionId,
    pub people: f64, pub output: f64, pub debt: f64, pub coin: Coin, pub army: f64, pub support: f64, pub price: f64,
    pub regime: Option<Regime>, pub cause: CauseId, pub date: Date,
}
impl Change {
    pub fn has(&self, r: RegionId) -> bool { self.moved.iter().any(|m| m.region == r) }
}

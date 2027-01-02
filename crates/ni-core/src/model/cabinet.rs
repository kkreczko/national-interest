use super::{Args, Controller, Country, Date, Fiscal, Office};
use crate::{calls::Press, ids::*, system::Cost};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rein { #[default] Mine, Ask, Run }
impl Rein {
    pub const ALL: [Rein; 3] = [Rein::Mine, Rein::Ask, Rein::Run];
    pub fn id(self) -> &'static str { match self { Rein::Mine => "mine", Rein::Ask => "ask", Rein::Run => "run" } }
    pub fn parse(s: &str) -> Option<Rein> { Rein::ALL.into_iter().find(|r| r.id() == s) }
}

pub const FIELDS: [(&str, Office); 13] = [
    ("finance", Office::Finance), ("economy", Office::Economy), ("energy", Office::Energy), ("bank", Office::CentralBankGovernor), ("foreign", Office::Foreign), ("defence", Office::Defense), ("staff", Office::ArmyChief),
    ("interior", Office::Interior), ("justice", Office::Justice), ("health", Office::Health), ("education", Office::Education), ("services", Office::IntelligenceChief), ("chamber", Office::Speaker),
];
pub fn field_of(o: Office) -> Option<&'static str> { FIELDS.iter().find(|f| f.1 == o).map(|f| f.0) }
pub fn holder_of(field: &str) -> Option<Office> { FIELDS.iter().find(|f| f.0 == field).map(|f| f.1) }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Pin { pub lever: String, pub since: Date, pub action: String, #[serde(default)] pub params: Value, #[serde(default)] pub bill: Option<u32> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bound { Floor, Ceiling, NoRise, NoCut, Forbid, Ask }
impl Bound {
    pub const ALL: [Bound; 6] = [Bound::Floor, Bound::Ceiling, Bound::NoRise, Bound::NoCut, Bound::Forbid, Bound::Ask];
    pub fn id(self) -> &'static str { match self { Bound::Floor => "floor", Bound::Ceiling => "ceiling", Bound::NoRise => "no_rise", Bound::NoCut => "no_cut", Bound::Forbid => "forbid", Bound::Ask => "ask" } }
    pub fn parse(s: &str) -> Option<Bound> { Bound::ALL.into_iter().find(|r| r.id() == s) }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StandingOrder { pub id: u32, #[serde(default)] pub preset: String, pub lever: String, pub bound: Bound, pub value: f64, pub since: Date }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReferralState { #[default] Open, Approved, Declined, Lapsed, Defaulted, Void }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Referral {
    pub id: u32, pub kind: String, pub field: String, pub who: Option<PersonId>, pub made: Date, pub due: Date,
    pub action: String, pub params: Value, pub key: String, pub args: Args,
    pub value: BTreeMap<String, f64>, pub why: Vec<String>, pub cost: Cost, pub grave: bool,
    pub go: bool,
    #[serde(default)] pub levers: Vec<String>,
    #[serde(default)] pub missed: BTreeMap<String, f64>,
    #[serde(default)] pub state: ReferralState,
    #[serde(default)] pub closed: Option<Date>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Errand {
    pub id: u32, pub date: Date, pub field: String, pub who: Option<PersonId>, pub action: String, pub params: Value, pub key: String, pub args: Args,
    pub value: BTreeMap<String, f64>, pub cost: Cost,
    pub by: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Protest { pub date: Date, pub field: String, pub who: PersonId, pub kind: String, pub lever: String, pub expect: BTreeMap<String, f64> }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Study { #[serde(default)] pub id: u32, pub date: Date, pub what: String, pub figures: Vec<StudyFigure> }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StudyFigure { pub topic: String, pub without: f64, pub with: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settled { pub call: String, pub reply: String, pub date: Date }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Cabinet {
    pub known: bool,
    pub reins: BTreeMap<String, Rein>,
    pub pins: Vec<Pin>,
    pub priorities: Vec<String>,
    pub orders: Vec<StandingOrder>,
    pub matters: Vec<Referral>,
    pub deeds: Vec<Errand>,
    pub protests: Vec<Protest>,
    pub strain: BTreeMap<PersonId, f64>,
    pub reserve: f64,
    pub next: u32,
    pub purse: Option<(Fiscal, f64)>,
    pub blur: f64,
    pub mail: Vec<(String, Vec<String>)>,
    pub held: f64,
    pub pace: i32,
    pub left: BTreeSet<String>,
    pub press: BTreeMap<String, Press>,
    pub settled: Vec<Settled>,
    pub council: bool,
    pub arisen: BTreeMap<String, Date>,
    #[serde(skip_serializing_if = "Vec::is_empty")] pub studies: Vec<Study>,
}
impl Cabinet {
    pub fn rein(&self, field: &str) -> Rein { self.reins.get(field).copied().unwrap_or_default() }
    pub fn pinned(&self, lever: &str) -> bool { self.pins.iter().any(|p| p.lever == lever) }
    pub fn shut(&self, lever: &str, date: Date) -> bool {
        self.pinned(lever) || self.matters.iter().any(|m| m.levers.iter().any(|l| l == lever) && match m.state {
            ReferralState::Open => true,
            ReferralState::Declined => m.closed.is_some_and(|d| date.months_since(d) < 24),
            ReferralState::Approved if lever.starts_with("policy:") => m.closed.is_some_and(|d| date.months_since(d) < 24),
            ReferralState::Lapsed => m.closed.is_some_and(|d| date.months_since(d) < 12),
            _ => false,
        })
    }
    pub fn open(&self) -> impl Iterator<Item = &Referral> { self.matters.iter().filter(|m| m.state == ReferralState::Open) }
}

impl Country {
    pub fn human(&self) -> bool { matches!(self.controller, Controller::Player { .. }) }
    pub fn played(&self) -> bool { self.human() }
    pub fn steered(&self, field: &str) -> bool {
        !self.played() || self.politics.cabinet.rein(field) != Rein::Mine
    }
}

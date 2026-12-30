use super::{Date, Views};
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Tally = [f64; 10];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Feel { Approval, Trust, Fear, Radicalism, Protest, WarSupport, Vaccine, Deposits, Tension }
impl Feel {
    pub const ALL: [Feel; 9] = [Feel::Approval, Feel::Trust, Feel::Fear, Feel::Radicalism, Feel::Protest, Feel::WarSupport, Feel::Vaccine, Feel::Deposits, Feel::Tension];
    pub fn id(self) -> &'static str { ["approval", "trust", "fear", "radicalism", "protest", "war_support", "vaccine", "deposits", "tension"][self as usize] }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sway {
    pub views: [Views; 10],
    pub feel: [Tally; 9],
    pub whole: [f64; 9],
    pub toward: BTreeMap<CountryId, f64>,
    pub causes: Vec<(CauseId, f64)>,
}
impl Sway {
    pub fn group(&self, f: Feel, g: usize) -> f64 { self.feel[f as usize].get(g).copied().unwrap_or(0.0) }
    pub fn all(&self, f: Feel) -> f64 { self.whole[f as usize] }
    pub fn toward(&self, c: CountryId) -> f64 { self.toward.get(&c).copied().unwrap_or(0.0) }
    pub fn war_support(&self) -> f64 { self.all(Feel::WarSupport) }
    pub fn deposit_confidence(&self) -> f64 { self.all(Feel::Deposits) }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub country: CountryId,
    pub since: Date,
    pub belief: Tally,
    pub tired: Tally,
    pub reach: f64,
    pub before: f64,
    pub peak: f64,
    pub lived: f64,
    pub abroad: f64,
    pub hushed: f64,
    pub leak: f64,
    pub leak_limit: f64,
    pub freed: f64,
    pub exposed: Option<Date>,
    pub told: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Narrative {
    pub id: u32,
    pub kind: String,
    pub home: CountryId,
    pub subject: EntityRef,
    #[serde(default)] pub other: Option<EntityRef>,
    #[serde(default)] pub faith: Option<u8>,
    #[serde(default)] pub against: Option<u32>,
    pub claim: f64,
    pub truth: f64,
    #[serde(default)] pub ground: f64,
    pub origin: EntityRef,
    #[serde(default)] pub hidden: bool,
    #[serde(default)] pub known_to: Vec<CountryId>,
    #[serde(default)] pub denial: bool,
    #[serde(default)] pub doubt: f64,
    pub cause: CauseId,
    #[serde(default)] pub event: Option<u32>,
    pub born: Date,
    #[serde(default)] pub fed: Date,
    pub spots: Vec<Spot>,
}
impl Narrative {
    pub fn spot(&self, c: CountryId) -> Option<&Spot> { self.spots.iter().find(|s| s.country == c) }
    pub fn spot_mut(&mut self, c: CountryId) -> Option<&mut Spot> { self.spots.iter_mut().find(|s| s.country == c) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InfoCampaign {
    pub id: u32,
    pub actor: CountryId,
    pub target: CountryId,
    pub story: u32,
    pub mode: String,
    pub monthly: f64,
    pub since: Date,
    pub until: Date,
    #[serde(default)] pub op: Option<OpId>,
    #[serde(default)] pub trail: f64,
    #[serde(default)] pub limit: f64,
    #[serde(default)] pub hazard: f64,
    #[serde(default)] pub traced: Option<Date>,
    #[serde(default)] pub exposed: Option<Date>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Unmasked { pub by: CountryId, pub against: CountryId, pub date: Date, pub weight: f64, #[serde(default)] pub hands: f64, pub story: u32, pub cause: CauseId }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct InfoLand {
    pub sway: Sway,
    pub usual: Sway,
    pub brew: BTreeMap<String, f64>,
    pub limit: BTreeMap<String, f64>,
    pub trolls: f64,
    pub trolls_goal: f64,
    pub trolls_trail: f64,
    pub trolls_known: Option<Date>,
    pub checkers: f64,
    pub checkers_goal: f64,
    pub block: f64,
    pub block_since: Option<Date>,
    pub bypass: f64,
    pub shutdowns: Vec<(RegionId, f64, Date)>,
    pub revoked: Vec<(u8, f64)>,
    pub silenced: f64,
    pub digital_loss: f64,
    pub cause: Option<CauseId>,
    pub censored: Option<Date>,
    pub told: BTreeMap<String, Date>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub ready: bool,
    pub calm: bool,
    pub next: u32,
    pub list: Vec<Narrative>,
    pub campaigns: Vec<InfoCampaign>,
    pub lands: Vec<InfoLand>,
    pub unmasked: Vec<Unmasked>,
    pub seen: u32,
    pub near: Vec<Vec<(CountryId, f64)>>,
}
impl Info {
    pub fn land(&self, c: CountryId) -> Option<&InfoLand> { self.lands.get(c.i()) }
    pub fn sway(&self, c: CountryId) -> Option<&Sway> { self.lands.get(c.i()).map(|l| &l.sway) }
    pub fn find(&self, id: u32) -> Option<&Narrative> { self.list.binary_search_by_key(&id, |n| n.id).ok().map(|i| &self.list[i]) }
    pub fn find_mut(&mut self, id: u32) -> Option<&mut Narrative> { self.list.binary_search_by_key(&id, |n| n.id).ok().map(|i| &mut self.list[i]) }
}

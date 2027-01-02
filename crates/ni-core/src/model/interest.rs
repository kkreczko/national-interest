use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AssetKind { Cash, Account, Property, Shell, Crypto }
impl AssetKind {
    pub const ALL: [AssetKind; 5] = [AssetKind::Cash, AssetKind::Account, AssetKind::Property, AssetKind::Shell, AssetKind::Crypto];
    pub fn id(self) -> &'static str { ["cash", "account", "property", "shell", "crypto"][self as usize] }
    pub fn parse(s: &str) -> Option<AssetKind> { AssetKind::ALL.into_iter().find(|k| k.id() == s) }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    #[serde(rename = "k")] pub kind: AssetKind,
    #[serde(rename = "p")] pub place: CountryId,
    #[serde(rename = "v")] pub value: f64,
    #[serde(rename = "o")] pub declared: bool,
    #[serde(rename = "t")] pub trace: f32,
    #[serde(rename = "d", default)] pub dirty: f32,
    #[serde(rename = "f", default, skip_serializing_if = "Option::is_none")] pub frozen: Option<Date>,
}

pub const FLOWS: [&str; 10] = ["salary", "dividends", "rents", "business", "bribes", "gifts", "living", "upkeep", "deals", "purchases"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Owned {
    pub id: String, pub since: Date, pub paid: f64,
    #[serde(default)] pub target: Option<EntityRef>,
    #[serde(default)] pub out: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Fortune {
    #[serde(rename = "a")] pub assets: Vec<Asset>,
    #[serde(rename = "s")] pub shares: f64,
    #[serde(rename = "w")] pub seen: f64,
    #[serde(rename = "f")] pub flow: [f32; 10],
    #[serde(rename = "l")] pub lawful: f32,
    #[serde(rename = "b", skip_serializing_if = "Vec::is_empty")] pub goods: Vec<Owned>,
    #[serde(rename = "x", skip_serializing_if = "Vec::is_empty")] pub fronts: Vec<EntityRef>,
    #[serde(rename = "r")] pub ready: bool,
}
impl Fortune {
    pub fn total(&self) -> f64 { self.assets.iter().map(|a| a.value).sum::<f64>() + self.shares }
    pub fn free(&self) -> f64 { self.assets.iter().filter(|a| a.frozen.is_none() && a.kind != AssetKind::Property).map(|a| a.value).sum() }
    pub fn hidden(&self) -> f64 { self.assets.iter().filter(|a| !a.declared).map(|a| a.value).sum() }
    pub fn dirty(&self) -> f64 { self.assets.iter().map(|a| a.value * a.dirty as f64).sum() }
    pub fn owns(&self, id: &str) -> bool { self.goods.iter().any(|g| g.id == id) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DealState { Pending, Done, Broken, Out }
impl DealState { pub fn id(self) -> &'static str { match self { DealState::Pending => "pending", DealState::Done => "done", DealState::Broken => "broken", DealState::Out => "out" } } }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Deal {
    pub id: u32, pub country: CountryId, pub what: String,
    pub payer: EntityRef, pub by: Option<PersonId>, pub taker: PersonId, pub via: Option<PersonId>,
    #[serde(default)] pub matter: String,
    #[serde(default)] pub firm: Option<FirmId>,
    pub amount: f64,
    #[serde(default)] pub rest: f64,
    pub gravity: f64,
    pub since: Date, pub due: Date, pub state: DealState,
    pub knows: Vec<PersonId>,
    #[serde(default)] pub leak: Option<(PersonId, Date)>,
    #[serde(default)] pub told: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Approach {
    pub id: u32, pub country: CountryId, pub to: PersonId, pub from: EntityRef, pub by: PersonId,
    pub what: String,
    #[serde(default)] pub matter: String,
    #[serde(default)] pub firm: Option<FirmId>,
    pub amount: f64, pub gain: f64, pub since: Date, pub until: Date,
    #[serde(default)] pub talk: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProbeStage { Inquiry, Charged, Convicted, Acquitted, Dropped }
impl ProbeStage {
    pub fn id(self) -> &'static str { match self { ProbeStage::Inquiry => "inquiry", ProbeStage::Charged => "charged", ProbeStage::Convicted => "convicted", ProbeStage::Acquitted => "acquitted", ProbeStage::Dropped => "dropped" } }
    pub fn open(self) -> bool { matches!(self, ProbeStage::Inquiry | ProbeStage::Charged) }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Paper { pub deed: u32, pub weight: f64, pub breach: f64, #[serde(default)] pub op: Option<OpId>, #[serde(default)] pub out: bool }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Probe {
    pub id: u32, pub country: CountryId, pub who: PersonId, pub by: String,
    pub since: Date, pub evidence: f64, pub stage: ProbeStage, pub moved: Date,
    #[serde(default)] pub taken: f64,
    #[serde(default)] pub judge: Option<PersonId>,
    #[serde(default)] pub papers: Vec<Paper>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct LandInterest {
    pub leader: PersonId,
    pub since: Date,
    pub fx: f64, #[serde(default)] pub unit: f64,
    pub clean: f64,
    pub kickback: f64,
    pub skin: String,
    pub last_offer: Date,
    pub refused: u32,
    pub taken: u32,
    pub filed: Option<(Date, bool)>,
    pub debts: Vec<(PersonId, f64)>,
    pub scandals: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Interest {
    pub off: bool,
    pub ready: bool,
    pub next: u32,
    pub lands: Vec<LandInterest>,
    pub deals: Vec<Deal>,
    pub offers: Vec<Approach>,
    pub probes: Vec<Probe>,
    pub coin: f64,
}
impl Interest {
    pub fn id(&mut self) -> u32 { self.next += 1; self.next }
    pub fn land(&self, c: CountryId) -> Option<&LandInterest> { self.lands.get(c.i()) }
    pub fn deal(&self, id: u32) -> Option<&Deal> { self.deals.iter().find(|d| d.id == id) }
    pub fn on(&self) -> bool { self.ready && !self.off }
}

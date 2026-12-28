use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Weather {
    pub temp: f32, pub temp_norm: f32,
    pub rain: f32, pub rain_norm: f32,
    pub soil: f32, pub snow: f32, pub ground: f32, pub flow: f32,
    pub dry: f32, pub flood: f32, pub heat: f32, pub cold: f32, pub fire: f32, pub storm: f32,
    pub wind: f32, pub sun: f32,
    pub crop: f32, pub hydro: f32, pub thirst: f32, pub baked: [f32; 3],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Heat { pub days: f64, pub hours: f64, pub lost: f64, pub dead: f64, pub told: i32 }

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Effects {
    pub crops: f32, pub pasture: f32,
    pub hydro: f32, pub cooling: f32, pub wind: f32, pub solar: f32,
    pub heating: f32, pub air_con: f32,
    pub river: f32, pub infra: f32,
    pub grain: f32, pub rice: f32, pub garden: f32,
}
impl Default for Effects { fn default() -> Self { Effects { grain: 1.0, rice: 1.0, garden: 1.0, crops: 1.0, pasture: 1.0, hydro: 1.0, cooling: 1.0, wind: 1.0, solar: 1.0, heating: 1.0, air_con: 1.0, river: 1.0, infra: 1.0 } } }
impl Effects {
    pub fn items(&self) -> [(&'static str, f32); 13] { [("grain", self.grain), ("rice", self.rice), ("garden", self.garden), ("crops", self.crops), ("pasture", self.pasture), ("hydro", self.hydro), ("cooling", self.cooling), ("wind", self.wind), ("solar", self.solar), ("heating", self.heating), ("air_con", self.air_con), ("river", self.river), ("infra", self.infra)] }
}

macro_rules! kinds { ($($v:ident = $id:literal),*) => {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum DisasterKind { $($v),* }
    impl DisasterKind {
        pub const ALL: [DisasterKind; 9] = [$(DisasterKind::$v),*];
        pub fn id(self) -> &'static str { match self { $(DisasterKind::$v => $id),* } }
    }
}}
kinds!(Drought = "drought", Flood = "flood", Wildfire = "wildfire", Hurricane = "hurricane", Earthquake = "earthquake", HeatWave = "heat_wave", ColdWave = "cold_wave", Epidemic = "epidemic", Accident = "accident");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone { Truth, Calm, Silence }
impl Tone {
    pub fn id(self) -> &'static str { match self { Tone::Truth => "truth", Tone::Calm => "calm", Tone::Silence => "silence" } }
    pub fn share(self) -> f64 { match self { Tone::Truth => 1.0, Tone::Calm => 0.4, Tone::Silence => 0.1 } }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Site {
    pub region: RegionId, pub force: f64,
    pub exposed: f64, pub dead: f64, pub hurt: f64, pub displaced: f64,
    pub damage: f64, pub evacuated: f64,
    #[serde(default)] pub immune: f64,
    #[serde(default)] pub sick: f64,
    #[serde(default)] pub crops: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AidOffer { pub from: CountryId, pub amount: f64, pub accepted: Option<bool>, pub date: Date }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Disaster {
    pub id: u32, pub kind: DisasterKind, pub country: CountryId, pub started: Date, pub ended: Option<Date>, pub cause: CauseId,
    pub sites: Vec<Site>, pub force: f64, pub peak: f64,
    pub dead: f64, pub displaced: f64, pub loss: f64, pub loss_crops: f64,
    #[serde(default)] pub warned: bool,
    #[serde(default)] pub source: Option<IndustryId>,
    #[serde(default)] pub strain: Option<(u32, f64, f64)>,
    #[serde(default)] pub need: f64,
    #[serde(default)] pub stock: f64,
    #[serde(default)] pub met: f64,
    #[serde(default)] pub spent: f64,
    #[serde(default)] pub foreign: f64,
    #[serde(default)] pub stolen: f64,
    #[serde(default)] pub thief: Option<(PersonId, u16)>,
    #[serde(default)] pub probed: Option<Date>,
    #[serde(default)] pub troops: f64,
    #[serde(default)] pub measures: f64,
    #[serde(default)] pub food: f64,
    #[serde(default)] pub acted: Option<Date>,
    #[serde(default)] pub appeal: Option<Date>,
    #[serde(default)] pub offers: Vec<AidOffer>,
    #[serde(default)] pub tone: Option<Tone>,
    #[serde(default)] pub op: Option<OpId>,
    #[serde(default)] pub revealed: bool,
    #[serde(default)] pub grade: f64,
    #[serde(default)] pub blame: Option<CauseId>,
    #[serde(default)] pub praise: Option<CauseId>,
    #[serde(default)] pub told: f64,
}
impl Disaster {
    pub fn active(&self) -> bool { self.ended.is_none() }
    pub fn official(&self) -> f64 { if self.revealed { self.dead } else { self.dead * self.tone.map_or(1.0, Tone::share) } }
    pub fn site(&self, r: RegionId) -> Option<&Site> { self.sites.iter().find(|s| s.region == r) }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Level { pub level: f64, pub base: f64, pub goal: f64, pub cause: Option<CauseId> }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Works { pub levees: Level, pub reservoirs: Level }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Care { pub rescue: Level, pub warning: Level, pub insurance: Level, pub trust: f64, pub income0: f64, pub spent: f64, pub paid_out: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Repair { pub region: RegionId, pub left: f64, pub monthly: f64, pub total: f64, pub cause: CauseId, pub disaster: Option<u32>, #[serde(default)] pub stolen: f64 }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Evacuation { pub region: RegionId, pub share: f64, pub date: Date, pub cause: CauseId }
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Warning { pub region: RegionId, pub kind: DisasterKind, pub chance: f32, pub force: f32, pub date: Date }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Trace { pub disaster: u32, pub kind: DisasterKind, pub date: Date, pub dead: f64, pub displaced: f64, pub grade: f64, pub leader: PersonId }
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Hazard { pub built: f64, pub limit: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Climate {
    pub calm: bool,
    pub modes: Vec<f32>, pub rest: Vec<[f32; 2]>,
    pub now: Vec<Weather>, pub next: Vec<Weather>,
    pub effects: Vec<Effects>,
    pub past: Vec<Vec<[f32; 4]>>,
    pub warming: f64, pub emissions: f64, pub emitted: f64,
    pub quake: Vec<Hazard>, pub wear: Vec<Hazard>, pub germs: Vec<Hazard>,
    pub works: Vec<Works>, pub care: Vec<Care>,
    pub disasters: Vec<Disaster>,
    pub repairs: Vec<Repair>, pub evacuations: Vec<Evacuation>, pub warnings: Vec<Warning>,
    pub traces: Vec<Vec<Trace>>,
    pub heat: Vec<Heat>,
    pub next_id: u32,
}
impl Climate {
    pub fn effect(&self, r: RegionId) -> Effects { self.effects.get(r.i()).copied().unwrap_or_default() }
    pub fn active(&self) -> impl Iterator<Item = &Disaster> { self.disasters.iter().filter(|d| d.active()) }
    pub fn find(&self, id: u32) -> Option<&Disaster> { self.disasters.iter().find(|d| d.id == id) }
}

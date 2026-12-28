use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outbreak { pub e: f64, pub i: f64, pub r: f64, pub v: f64, pub primed: f64, pub new: f64, pub cases: f64, pub dead: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plague {
    pub id: u32,
    pub kind: String,
    pub name: String,
    pub since: Date,
    pub origin: RegionId,
    pub lab: bool,
    pub traced: bool,
    pub known: Option<Date>,
    pub r0: f64,
    pub lethal: Vec<f64>,
    pub lethal0: Vec<f64>,
    pub hidden: f64,
    pub latent: f64,
    pub sick: f64,
    pub season: f64,
    pub memory: f64,
    pub mutation: f64,
    pub strain: u32,
    pub built: f64,
    pub limit: f64,
    pub progress: BTreeMap<CountryId, f64>,
    pub vaccine: Option<Date>,
    pub maker: Option<CountryId>,
    pub luck: f64,
    pub spots: Vec<Outbreak>,
    pub cases: f64,
    pub dead: f64,
    pub new: f64,
    pub killed: f64,
    pub peak: f64,
    pub reached: BTreeSet<CountryId>,
    pub over: Option<Date>,
    pub endemic: bool,
    pub lore: f64,
    pub genome: Option<Date>,
    pub test: Option<Date>,
    pub trial: Option<Date>,
    pub drug: Option<Date>,
    pub cure: f64,
    pub relief: f64,
    pub half: Option<Date>,
    pub level: f64,
    pub back: Option<Date>,
    pub gone: Option<Date>,
    pub world_dosed: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plagues { pub accord: HealthPact, pub gone: BTreeMap<String, Date>, pub calm: bool, pub ready: bool, pub list: Vec<Plague>, pub norm: f64, pub built: f64, pub limit: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Response {
    pub borders: f64, pub lockdown: f64, pub testing: f64, pub masks: f64, pub mandate: f64, pub secrecy: f64, pub schools: f64,
    pub shut: BTreeMap<crate::ids::RegionId, f64>, pub alone: std::collections::BTreeSet<crate::ids::RegionId>, pub shut_share: f64, pub home: f64,
    pub research: f64, pub orders: f64, pub orders_until: Date,
    pub stock: f64, pub dosed: f64,
    pub fatigue: f64, pub doubt: f64, pub fear: f64, pub load: f64, pub activity: f64, pub compliance: f64,
    pub cases: f64, pub dead: f64, pub dead_total: f64, pub cost: f64, pub base: f64, pub hoard: f64, pub plant: f64, pub plant_budget: f64, pub plant_until: Date,
    pub since: Option<Date>,
    pub told: BTreeMap<String, Date>,
}
impl Default for Response {
    fn default() -> Self {
        Response { borders: 0.0, lockdown: 0.0, testing: 0.0, masks: 0.0, mandate: 0.0, secrecy: 0.0, schools: 0.0, shut: BTreeMap::new(), alone: Default::default(), shut_share: 0.0, home: 0.0, research: 0.0, orders: 0.0, orders_until: Date(0), stock: 0.0, dosed: 0.0, fatigue: 0.0, doubt: 0.0, fear: 0.0, load: 0.0, activity: 1.0, compliance: 0.7, cases: 0.0, dead: 0.0, dead_total: 0.0, cost: 0.0, base: 1.0, hoard: 0.0, plant: 0.0, plant_budget: 0.0, plant_until: Date(0), since: None, told: BTreeMap::new() }
    }
}

pub const CAUSES: [&str; 9] = ["heart", "cancer", "metabolic", "lungs", "infections", "mind", "addiction", "injury", "other"];
pub const RISKS: [&str; 11] = ["smoke", "drink", "weight", "air", "poverty", "care", "knowledge", "stress", "work", "resistance", "heat"];
pub const CARE: [&str; 7] = ["screening", "vaccination", "mind", "training", "pay", "antibiotics", "food"];
pub const FACTS: [&str; 24] = ["comm", "ncd", "injury", "suicide", "road", "under5", "smoke", "alcohol", "pm25", "diabetes", "measles", "dpt", "hiv", "art", "tb", "tbfound", "malaria", "hunger", "doctors", "nurses", "water", "toilets", "pocket", "kcal"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Burden {
    pub ready: bool,
    pub since: Date,
    pub facts: Vec<f64>,
    pub rates: Vec<[f64; 9]>,
    pub mix: Vec<[f64; 9]>,
    pub toll: Vec<[f64; 9]>,
    pub hot: Vec<[f64; 9]>,
    pub heat: [f64; 9],
    pub heated: f64,
    pub start: BTreeMap<String, f64>,
    pub now: [f64; 10],
    pub late: [f64; 10],
    pub risk: [f64; 9],
    pub why: Vec<[f64; 10]>,
    pub load: Vec<[f64; 9]>,
    pub mind: [f64; 10],
    pub strain: [f64; 10],
    pub usual: f64,
    pub long: f64,
    pub dead: [f64; 9],
    pub suicides: f64,
    pub killed: Vec<f64>,
    pub life: f64,
    pub life0: f64,
    pub calm: f64,
    pub healthy: f64,
    pub need: f64,
    pub medics: f64,
    pub care: [f64; 9],
    pub trainees: f64,
    pub tools: [f64; 7],
    pub tools0: [f64; 7],
    pub paid: f64,
    pub unfit: f64,
    pub fit0: f64,
    pub sick: f64,
    pub hungry: [f64; 10],
    pub floor: Vec<f64>,
    pub lacking: f64,
    pub lacking0: f64,
    pub relief: f64,
    pub eaten: f64,
    pub starved: f64,
    pub starved_all: f64,
    pub famine: Option<Date>,
}
impl Burden {
    pub fn fitness(&self) -> f64 { if !self.ready { return 1.0; } (1.0 - 4.0 * self.unfit - 0.25 * (self.now[2] - 1.0) * (self.fact("diabetes") / 0.095)).clamp(0.4, 1.2) }
    pub fn fact(&self, k: &str) -> f64 { FACTS.iter().position(|x| *x == k).and_then(|i| self.facts.get(i)).copied().unwrap_or(0.0) }
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn risk_of(&self, k: &str) -> f64 { RISKS.iter().position(|x| *x == k).map_or(1.0, |i| self.exposed(i)) }
    pub fn exposed(&self, risk: usize) -> f64 { self.now.get(risk).copied().unwrap_or(1.0 + self.heated) }
    pub fn reasons(&self, cause: usize) -> Vec<(usize, f64)> { self.why.get(cause).map_or(vec![], |w| w.iter().copied().chain([self.heat[cause]]).enumerate().filter(|x| x.1.abs() > 0.004).collect()) }
    pub fn tool(&self, k: &str) -> f64 { CARE.iter().position(|x| *x == k).map_or(0.0, |i| self.tools[i]) }
    pub fn starving(&self) -> f64 { self.starved }
}

pub const KNOWN: [&str; 8] = ["tuberculosis", "malaria", "hiv", "measles", "cholera", "flu", "polio", "plague"];
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Scourge { pub level: f64, pub level0: f64, pub cover: f64, pub cover0: f64, pub open: f64, pub cases: f64, pub dead: f64, pub dead0: f64, pub usual: f64, pub effort: f64, pub until: Date, pub since: Option<Date>, pub gone: Option<Date>, pub sum: [f64; 2] }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct HealthPact { pub members: BTreeSet<CountryId>, pub wish: BTreeMap<CountryId, f64>, pub give: BTreeMap<CountryId, f64>, pub teeth: f64, pub fund: f64, pub raised: f64, pub since: Date }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ills { pub ready: bool, pub addiction: f64, pub drugs0: f64, pub jobs0: f64, pub mood0: f64, pub care0: f64, pub resistance: f64, pub resistance0: f64, pub nurses0: f64, pub age0: f64, pub elder: f64, pub tech0: f64, pub overdoses: f64, pub told: BTreeMap<String, Date>, pub body: Burden, pub known: Vec<Scourge> }

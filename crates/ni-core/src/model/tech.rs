use super::Date;
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TECH_FIELDS: [&str; 16] = ["energy", "materials", "machinery", "electronics", "computing", "biotech", "agriculture", "transport", "space", "land", "air", "naval", "missiles", "nuclear", "cyber", "sensors"];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Venture {
    pub what: String, pub mega: bool, pub since: Date, pub budget: f64,
    pub cost: f64, pub hidden: f64, pub spent: f64, pub progress: f64, pub monthly: f64,
    pub setbacks: u32, pub secret: bool, pub partners: Vec<(CountryId, f64)>, pub cause: CauseId,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TechControl { pub country: CountryId, pub level: f64, pub since: Date, pub cause: CauseId }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Licence { pub from: CountryId, pub field: String, pub until: Date, pub monthly: f64 }
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spying { pub from: CountryId, pub field: String, pub since: Date, pub until: Date, pub inflow: f64, pub gained: f64, pub op: Option<OpId> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tech {
    pub level: BTreeMap<String, f64>,
    pub start: BTreeMap<String, f64>,
    pub focus: BTreeMap<String, f64>,
    pub pace: BTreeMap<String, [f64; 3]>,
    pub habit: BTreeMap<String, f64>,
    pub private0: [f64; 2],
    pub effects: BTreeMap<String, f64>,
    pub done: BTreeMap<String, Date>,
    pub built: BTreeMap<String, Date>,
    pub ventures: Vec<Venture>,
    pub controls: Vec<TechControl>,
    pub licences: Vec<Licence>,
    pub spying: Vec<Spying>,
    pub stolen: BTreeMap<String, f64>,
    pub prestige: f64,
}
impl Tech {
    pub fn year(&self, field: &str) -> f64 { self.level.get(field).copied().unwrap_or(2000.0) }
    pub fn has(&self, breakthrough: &str) -> bool { self.done.contains_key(breakthrough) }
    pub fn effect(&self, key: &str) -> f64 { self.effects.get(key).copied().unwrap_or(1.0) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct First { pub country: CountryId, pub date: Date }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub ready: bool,
    pub frontier: BTreeMap<String, f64>,
    pub leader: BTreeMap<String, CountryId>,
    pub top: BTreeMap<String, f64>,
    pub firsts: BTreeMap<String, First>,
    pub races: BTreeMap<String, First>,
    pub ranking: Vec<(CountryId, f64)>,
    pub work: BTreeMap<String, Vec<(CountryId, f64)>>,
}

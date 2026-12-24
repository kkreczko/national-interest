use super::{Args, Date};
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Deed {
    pub id: u32, pub date: Date, pub power: String, pub params: serde_json::Value,
    pub regions: Vec<RegionId>, pub states: Vec<CountryId>, pub subject: Option<EntityRef>,
    pub until: Option<Date>, pub ended: Option<Date>, pub cause: CauseId, pub out: Args,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spell {
    pub deed: u32, pub kind: String, pub until: Option<Date>,
    pub regions: Vec<RegionId>, pub states: Vec<CountryId>, pub values: BTreeMap<String, f64>, pub what: String,
}
impl Spell { pub fn value(&self, k: &str) -> f64 { self.values.get(k).copied().unwrap_or(0.0) } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct God { pub next: u32, pub list: Vec<Deed>, pub spells: Vec<Spell> }
impl God { pub fn is_empty(&self) -> bool { self.next == 0 && self.list.is_empty() && self.spells.is_empty() } }

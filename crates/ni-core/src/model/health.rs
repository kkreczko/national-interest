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
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plagues { pub calm: bool, pub ready: bool, pub list: Vec<Plague>, pub norm: f64, pub built: f64, pub limit: f64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Response {
    pub borders: f64, pub lockdown: f64, pub testing: f64, pub masks: f64, pub mandate: f64, pub secrecy: f64,
    pub research: f64, pub orders: f64, pub orders_until: Date,
    pub stock: f64, pub dosed: f64,
    pub fatigue: f64, pub doubt: f64, pub fear: f64, pub load: f64, pub activity: f64, pub compliance: f64,
    pub cases: f64, pub dead: f64, pub dead_total: f64, pub cost: f64, pub base: f64,
    pub since: Option<Date>,
    pub told: BTreeMap<String, Date>,
}
impl Default for Response {
    fn default() -> Self {
        Response { borders: 0.0, lockdown: 0.0, testing: 0.0, masks: 0.0, mandate: 0.0, secrecy: 0.0, research: 0.0, orders: 0.0, orders_until: Date(0), stock: 0.0, dosed: 0.0, fatigue: 0.0, doubt: 0.0, fear: 0.0, load: 0.0, activity: 1.0, compliance: 0.7, cases: 0.0, dead: 0.0, dead_total: 0.0, cost: 0.0, base: 1.0, since: None, told: BTreeMap::new() }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ills { pub ready: bool, pub addiction: f64, pub drugs0: f64, pub jobs0: f64, pub mood0: f64, pub care0: f64, pub resistance: f64, pub resistance0: f64, pub nurses0: f64, pub age0: f64, pub elder: f64, pub tech0: f64, pub overdoses: f64, pub told: BTreeMap<String, Date> }

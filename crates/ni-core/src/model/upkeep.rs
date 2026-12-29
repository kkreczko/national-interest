use super::{Country, Date, Region};
use crate::data::GameData;
use crate::ids::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const WORKS: [&str; 5] = ["roads", "rail", "grid", "water", "buildings"];
pub const ROADS: usize = 0;
pub const RAIL: usize = 1;
pub const GRID: usize = 2;
pub const WATER: usize = 3;
pub const BUILDINGS: usize = 4;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpkeepRules {
    pub sources: serde_json::Value,
    pub share: [f64; 5],
    pub spread: [f64; 2],
    pub ages: [f64; 2],
    pub life: [f64; 5],
    pub restore: f64,
    pub dear: f64,
    pub timely: f64,
    pub first: f64,
    pub scrap: f64,
    pub load: [f64; 5],
    pub smooth: f64,
    pub heat: [f64; 5],
    pub flood: [f64; 5],
    pub haul: [f64; 3],
    pub freight: [f64; 2],
    pub loss: [f64; 2],
    pub dark: f64,
    pub dark_top: f64,
    pub extend: [f64; 2],
    pub fail: [f64; 5],
    pub risk: [f64; 3],
    pub hit: [f64; 5],
    pub hit_top: f64,
    pub mend: [f64; 5],
    pub bill: [f64; 5],
    pub dead: [f64; 5],
    pub hurt: [f64; 5],
    pub deadly: f64,
    pub news: [f64; 2],
    pub felt: [f64; 2],
    pub issue: [f64; 3],
    pub skill: f64,
    pub agenda: [f64; 5],
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct UpkeepStart {
    pub fields: Vec<String>,
    pub filled: BTreeMap<String, Vec<String>>,
    pub starts: BTreeMap<String, BTreeMap<String, [f64; 4]>>,
}

pub fn upkeep_rules(d: &GameData) -> &'static UpkeepRules { d.table(|d| serde_json::from_value(d.extra("economy/upkeep_rules.json").expect("data/economy/upkeep_rules.json")).expect("data/economy/upkeep_rules.json")) }
pub fn upkeep_start(d: &GameData) -> &'static UpkeepStart { d.table(|d| d.extra("economy/upkeep_start.json").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()) }

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Built { pub stock: f64, pub good: f64, pub fair: f64, pub broken: f64, pub start: f64 }
impl Built {
    pub fn poor(&self) -> f64 { (1.0 - self.good - self.fair).max(0.0) }
    pub fn condition(&self) -> f64 { self.good + 0.5 * self.fair }
    pub fn mix(&self, v: [f64; 3]) -> f64 { self.good * v[0] + self.fair * v[1] + self.poor() * v[2] }
    pub fn grow(&mut self, add: f64) {
        if add <= 0.0 { return; }
        let all = self.stock + add;
        self.good = (self.good * self.stock + add) / all;
        self.fair *= self.stock / all;
        self.stock = all;
    }
    pub fn backlog(&self, r: &UpkeepRules) -> f64 { self.stock * r.restore * (self.fair + r.dear * self.poor()) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Breakdown { pub date: Date, pub region: RegionId, pub kind: u8, pub dead: f64, pub hurt: f64, pub cost: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Upkeep {
    pub ready: bool,
    pub unit: f64,
    pub price: f64,
    pub plan: [f64; 5],
    pub money: f64,
    pub fresh0: f64,
    pub fresh: f64,
    pub bought: f64,
    pub paid: f64,
    pub timely: f64,
    pub late: f64,
    pub built: f64,
    pub bill: f64,
    pub urgent: f64,
    pub used: [f64; 5],
    pub used0: [f64; 5],
    pub stock0: [f64; 5],
    pub dark0: f64,
    pub loss0: f64,
    pub haul0: f64,
    pub list: Vec<Breakdown>,
}

impl Upkeep {
    pub fn strain(&self, k: usize, stock: f64, r: &UpkeepRules) -> f64 {
        if self.used0[k] <= 0.0 || self.stock0[k] <= 0.0 { return 1.0; }
        let use_ = (self.used[k] / self.used0[k] / (stock / self.stock0[k]).max(0.05)).clamp(0.2, 4.0);
        1.0 - r.load[k] + r.load[k] * use_
    }
    pub fn loss(&self, x: &Built, r: &UpkeepRules) -> f64 { (self.loss0 + (r.loss[1] - r.loss[0]) * (x.start - x.condition())).clamp(0.005, 0.6) }
    pub fn dark(&self, x: &Built, r: &UpkeepRules) -> f64 { (self.dark0 * (r.dark * (self.loss(x, r) - self.loss0)).exp()).min(r.dark_top) }
    pub fn wired(&self, x: &Built, r: &UpkeepRules) -> f64 { (1.0 - self.loss(x, r)) * (1.0 - self.dark(x, r)) / ((1.0 - self.loss0) * (1.0 - self.dark0)) * (1.0 - x.broken) }
}

pub fn hauled(x: &[Built; 5], r: &UpkeepRules) -> f64 { r.freight.iter().zip([ROADS, RAIL]).map(|(s, k)| s * x[k].mix(r.haul) / (1.0 - x[k].broken).max(0.2)).sum() }

impl Country {
    pub fn asset(&self, k: usize) -> Built {
        let all: f64 = self.regions.iter().map(|x| x.econ.assets[k].stock).sum();
        let mean = |f: fn(&Built) -> f64| self.regions.iter().map(|x| f(&x.econ.assets[k]) * x.econ.assets[k].stock).sum::<f64>() / all.max(1e-12);
        Built { stock: all, good: mean(|x| x.good), fair: mean(|x| x.fair), broken: mean(|x| x.broken), start: mean(|x| x.start) }
    }
    pub fn backlog(&self, r: &UpkeepRules) -> f64 { self.regions.iter().flat_map(|x| &x.econ.assets).map(|x| x.backlog(r)).sum() }
    pub fn darkness(&self, r: &UpkeepRules) -> f64 {
        if !self.econ.x.upkeep.ready { return 0.0; }
        self.regions.iter().map(|x| { let g = &x.econ.assets[GRID]; (1.0 - (1.0 - self.econ.x.upkeep.dark(g, r)) * (1.0 - g.broken)) * x.pop.total() }).sum::<f64>() / self.population().max(1e-9)
    }
    pub fn neglect(&self, x: &Region) -> [f64; 2] {
        let u = &self.econ.x.upkeep;
        if !u.ready { return [0.0; 2]; }
        let fall = x.econ.assets.iter().map(|a| a.start - a.condition()).sum::<f64>() / 5.0;
        [fall, x.econ.assets.iter().map(|x| x.broken).sum::<f64>()]
    }
    pub fn haulage(&self, r: &UpkeepRules) -> f64 { self.regions.iter().map(|z| hauled(&z.econ.assets, r)).sum::<f64>() / self.regions.len().max(1) as f64 / self.econ.x.upkeep.haul0.max(0.1) }
    pub fn neglected(&self) -> [f64; 2] {
        let n = self.population().max(1e-9);
        self.regions.iter().map(|x| (self.neglect(x), x.pop.total() / n)).fold([0.0; 2], |a, (v, s)| [a[0] + v[0] * s, a[1] + v[1] * s])
    }
}

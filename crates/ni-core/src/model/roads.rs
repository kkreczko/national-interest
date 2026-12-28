use super::Date;
use crate::data::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const ROAD_RISKS: [&str; 7] = ["traffic", "speed", "drink", "safety", "fleet", "roads", "walkers"];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoadRules {
    pub usual: f64,
    pub traffic: f64,
    pub traffic_long: f64,
    pub thrift: f64,
    pub obeyed: [f64; 2],
    pub checks: f64,
    pub money: [f64; 2],
    pub honest: [f64; 2],
    pub law: [f64; 2],
    pub slower: f64,
    pub speed_power: f64,
    pub drink: f64,
    pub litres: f64,
    pub sober: f64,
    pub safety: f64,
    pub renewal: [f64; 2],
    pub renewal_income: f64,
    pub renewal_bound: [f64; 2],
    pub renewal_usual: f64,
    pub renewal_cars: f64,
    pub renewal_rules: [f64; 2],
    pub roads: f64,
    pub ruin: f64,
    pub walkers: f64,
    pub share: [f64; 2],
    pub bound: [f64; 2],
    pub injured: f64,
    pub hours: f64,
    pub crash: f64,
    pub crash_dead: [f64; 2],
    pub crash_hurt: f64,
    pub news: [f64; 2],
}

pub fn road_rules(d: &GameData) -> &'static RoadRules {
    d.table(|d| {
        let mut v = d.extra("society/road_rules.json").unwrap_or_default();
        if let Some(m) = v.as_object_mut() { m.remove("sources"); }
        serde_json::from_value(v).expect("society/road_rules.json")
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Roads {
    pub ready: bool,
    pub base: f64,
    pub share: f64,
    pub years: f64,
    pub fleet: f64,
    pub bought: f64,
    pub fuel: f64,
    pub ratio: f64,
    pub rate: f64,
    pub killed: f64,
    pub injured: f64,
    pub hours: f64,
    pub parts: [f64; 7],
    pub start: BTreeMap<String, f64>,
    pub crash: Option<Date>,
}
impl Roads {
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn detection(&self) -> f64 { if self.hours > 0.0 { self.hours } else { 1.0 } }
}

use crate::{data::GameData, model::*};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolRules {
    pub contact: f64,
    pub usual_share: f64,
    pub remote: f64,
    pub term: f64,
    pub caught_up: f64,
    pub recorded: f64,
    pub wage: f64,
    pub carers: f64,
    pub carers_ratio: f64,
    pub stay: f64,
    pub carers_health: f64,
    pub tired: f64,
    pub mood: [f64; 2],
    pub own_way: f64,
    pub own_load: [f64; 2],
}
pub fn school_rules(d: &GameData) -> &'static SchoolRules {
    d.table(|d| {
        let mut v = d.extra("society/school_rules.json").expect("data/society/school_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/society/school_rules.json does not hold every rule of the schools")
    })
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Closures { pub years: BTreeMap<String, BTreeMap<i32, f64>>, pub open_2022: BTreeMap<String, f64> }
pub fn closures(d: &GameData) -> &'static Closures { d.table(|d| d.extra("society/closures.json").and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()) }

pub const FIRST_CLASS: usize = 7;
pub const LAST_CLASS: usize = 18;

impl Folk {
    pub fn enrolled(&self, k: usize) -> f64 {
        if !(FIRST_CLASS..=LAST_CLASS).contains(&k) { return 0.0; }
        let low = 0.6 + 0.4 * self.girls;
        if k <= 12 { low } else { low + (self.girls - low) * (k - 12) as f64 / 6.0 }.clamp(0.0, 1.0)
    }
    pub fn adults_missed(&self) -> f64 {
        if !self.ready() || self.missed.len() != COHORTS { return 0.0; }
        let (n, lost) = (LAST_CLASS + 1..=65).fold((1e-12, 0.0), |a, k| { let n = self.men[k] + self.women[k]; (a.0 + n, a.1 + n * self.missed[k]) });
        lost / n
    }
    pub fn pupils_missed(&self) -> f64 {
        if !self.ready() || self.missed.len() != COHORTS { return 0.0; }
        let (n, lost) = (FIRST_CLASS..=LAST_CLASS).fold((1e-12, 0.0), |a, k| { let n = self.men[k] + self.women[k]; (a.0 + n, a.1 + n * self.missed[k]) });
        lost / n
    }
    pub fn taught_output(&self, d: &GameData) -> f64 { (-school_rules(d).wage * (self.adults_missed() - self.at("missed"))).exp().clamp(0.7, 1.1) }
}
impl Response {
    pub fn schools_in(&self, r: crate::ids::RegionId) -> f64 { self.shut.get(&r).copied().unwrap_or(self.schools) }
}

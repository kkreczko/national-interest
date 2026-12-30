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
    pub own_ill: f64,
    pub own_open: f64,
    pub classes: [usize; 3],
    pub enrolled: [f64; 2],
    pub last_work_year: usize,
    pub output: [f64; 2],
    pub mixing_ages: [usize; 2],
    pub home_ages: [usize; 2],
    pub adult_ages: [usize; 2],
    pub holidays: [[i32; 2]; 2],
    pub contact_most: f64,
    pub lockdown_left: f64,
    pub home_most: f64,
    pub away_most: f64,
    pub order: SchoolOrder,
    pub shut: SchoolWish,
    pub open: SchoolWish,
    pub hard_lockdown: f64,
    pub ease_lost: f64,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolOrder { pub capital: f64, pub step: f64, pub anger: f64, pub quiet: f64, pub loud: f64, pub loud_region: f64 }
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchoolWish { pub level: f64, pub danger: f64, pub lost: f64, pub growth: [f64; 2], pub stability: f64, pub survival: f64, pub power: f64 }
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

impl Folk {
    pub fn enrolled(&self, k: usize, r: &SchoolRules) -> f64 {
        let [first, primary, last] = r.classes;
        if !(first..=last).contains(&k) { return 0.0; }
        let low = r.enrolled[0] + r.enrolled[1] * self.girls;
        if k <= primary { low } else { low + (self.girls - low) * (k - primary) as f64 / (last - primary) as f64 }.clamp(0.0, 1.0)
    }
    pub fn adults_missed(&self, r: &SchoolRules) -> f64 {
        if !self.ready() || self.missed.len() != COHORTS { return 0.0; }
        let (n, lost) = (r.classes[2] + 1..=r.last_work_year).fold((1e-12, 0.0), |a, k| { let n = self.men[k] + self.women[k]; (a.0 + n, a.1 + n * self.missed[k]) });
        lost / n
    }
    pub fn pupils_missed(&self, r: &SchoolRules) -> f64 {
        if !self.ready() || self.missed.len() != COHORTS { return 0.0; }
        let (n, lost) = (r.classes[0]..=r.classes[2]).fold((1e-12, 0.0), |a, k| { let n = self.men[k] + self.women[k]; (a.0 + n, a.1 + n * self.missed[k]) });
        lost / n
    }
    pub fn taught_output(&self, d: &GameData) -> f64 { let r = school_rules(d); (-r.wage * (self.adults_missed(r) - self.at("missed"))).exp().clamp(r.output[0], r.output[1]) }
}
impl Response {
    pub fn schools_in(&self, r: crate::ids::RegionId) -> f64 { self.shut.get(&r).copied().unwrap_or(self.schools) }
}

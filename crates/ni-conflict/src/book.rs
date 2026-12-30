use crate::rules::rules;
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Past { pub end: Option<String>, pub country: String, pub kind: String, pub since: i32, pub until: Option<i32>, pub fighters: Vec<(i32, f64)>, pub hold: Vec<(i32, f64)>, pub regions: Vec<String>, pub patrons: Vec<(String, i32, Option<i32>)>, pub foe: Option<String>, pub frozen: Option<i32>, pub state: Option<String> }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Old { pub by: String, pub holder: String, pub weight: f64, pub kind: String, pub region: Option<String>, pub since: Option<i32>, pub until: Option<i32> }
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct History { pub movements: Vec<Past>, pub disputes: Vec<Old>, pub exclusion: BTreeMap<String, Vec<(i32, f64)>> }
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Odds { pub constant: f64, pub weak: f64, pub poor: f64, pub people: f64, pub excluded: f64, pub sunni: f64 }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Model { pub insurgency: Odds, pub separatist: Odds, pub jihadist: Odds, pub cartel: Odds, pub unlisted: f64, pub selection: f64 }
#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct Hazard { pub floor: f64, pub surge: f64, pub decay: f64 }
impl Hazard { pub fn at(&self, years: f64) -> f64 { self.floor + self.surge * (-years / self.decay).exp() } }
#[derive(Clone, Debug, Default, Deserialize)]
pub struct Recurrence { pub fading: Hazard, pub agreement: Hazard, pub government: Hazard, pub rebels: Hazard }
#[derive(Clone, Debug, Default)]
pub struct Book { pub history: History, pub names: BTreeMap<String, Vec<String>>, pub model: Model, pub again: Recurrence, pub ground: BTreeMap<String, f64> }

pub fn book(d: &GameData) -> &'static Book {
    d.table(|d| {
        fn get<T: serde::de::DeserializeOwned>(d: &GameData, p: &str) -> T { serde_json::from_value(d.extra(p).unwrap_or_else(|| panic!("missing or broken file data/{p}"))).unwrap_or_else(|e| panic!("data/{p}: {e}")) }
        let land: Value = get(d, "military/terrain.json");
        let rule = rules(d);
        let ground = land["regions"].as_array().into_iter().flatten().filter_map(|r| Some((r["id"].as_str()?.to_string(), rule.book.rough[0] * r["hills"].as_f64()? + rule.book.rough[1] * r["forest"].as_f64()?))).collect();
        Book { history: get(d, "conflict/history.json"), names: get(d, "conflict/names.json"), model: get(d, "conflict/onset.json"), again: get(d, "conflict/recurrence.json"), ground }
    })
}
impl Book {
    pub fn odds(&self, k: usize) -> &Odds { let m = &self.model; [&m.insurgency, &m.separatist, &m.jihadist, &m.cartel][k] }
    pub fn rough(&self, d: &GameData, r: RegionId) -> f64 { let rule = rules(d); self.ground.get(&d.regions[r.i()].id).copied().unwrap_or(rule.book.rough_none) }
    pub fn excluded(&self, iso: &str, year: i32) -> f64 { self.history.exclusion.get(iso).map_or(0.0, |v| level(v, year)) }
}
pub fn level(v: &[(i32, f64)], year: i32) -> f64 {
    let Some(first) = v.first() else { return 0.0 };
    if year <= first.0 { return first.1; }
    for p in v.windows(2) { let (a, b) = (p[0], p[1]); if year < b.0 { return a.1 + (b.1 - a.1) * f64::from(year - a.0) / f64::from((b.0 - a.0).max(1)); } }
    v[v.len() - 1].1
}

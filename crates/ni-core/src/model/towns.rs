use super::Date;
use crate::data::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Towns { pub since: Option<Date>, pub excess: f64, pub spend: f64, pub wealth: f64, pub moved: f64, pub why: BTreeMap<String, f64> }

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TownRules {
    pub usual: [f64; 2], pub own_years: f64, pub own_bound: f64, pub wage: f64, pub wage_years: f64, pub jobs: f64, pub hunger: f64, pub damage: f64, pub homes: f64, pub push_bound: f64, pub move_most: f64,
    pub lean: Vec<f64>, pub country_births: f64, pub slum_fall: [f64; 2], pub slum_money: f64, pub slum_homes: f64, pub slum_ill: f64, pub slum_plague: f64, pub slum_world: f64, pub slum_crime: f64, pub town_crime: f64, pub slum_mood: f64,
}
pub fn town_rules(d: &GameData) -> &'static TownRules {
    d.table(|d| serde_json::from_value(d.extra("society/towns_rules.json").expect("data/society/towns_rules.json is missing")).expect("data/society/towns_rules.json does not hold every rule of towns"))
}
pub fn town_book(d: &GameData) -> &'static TownBook {
    d.table(|d| serde_json::from_value(d.extra("society/towns.json").expect("data/society/towns.json is missing")).expect("data/society/towns.json"))
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct TownBook { pub starts: BTreeMap<String, BTreeMap<String, [f64; 3]>> }

pub fn logit(p: f64) -> f64 { let p = p.clamp(0.02, 0.99); (p / (1.0 - p)).ln() }
pub fn share(x: f64) -> f64 { 1.0 / (1.0 + (-x).exp()) }

impl TownBook {
    pub fn of(&self, iso: &str, year: i32) -> Option<[f64; 3]> {
        let near = self.starts.keys().min_by_key(|k| k.parse::<i32>().map_or(i32::MAX, |y| (y - year).abs()))?;
        self.starts[near].get(iso).copied()
    }
    pub fn spread(towns: &BTreeMap<String, f64>, regions: &mut [RegionDef]) {
        let mut states: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (i, r) in regions.iter().enumerate() { states.entry(r.iso3.clone()).or_default().push(i); }
        for (iso, list) in states {
            let Some(&town) = towns.get(&iso) else { continue };
            let people: Vec<f64> = list.iter().map(|i| regions[*i].population.max(1.0)).collect();
            let all: f64 = people.iter().sum();
            let least: Vec<f64> = list.iter().zip(&people).map(|(i, n)| if list.len() > 1 { (regions[*i].city_pop / n).min(0.98) } else { 0.0 }).collect();
            let shares = |t: f64| list.iter().zip(&least).map(|(i, l)| share(logit(regions[*i].urban) + t).max(*l)).collect::<Vec<f64>>();
            let (mut lo, mut hi) = (-12.0, 12.0);
            for _ in 0..60 {
                let mid = 0.5 * (lo + hi);
                if shares(mid).iter().zip(&people).map(|(s, n)| s * n).sum::<f64>() / all < town { lo = mid; } else { hi = mid; }
            }
            let found = shares(lo);
            for (i, s) in list.iter().zip(found) { regions[*i].urban = s; }
        }
    }
}

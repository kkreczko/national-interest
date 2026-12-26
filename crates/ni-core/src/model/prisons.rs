use super::Date;
use crate::data::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const HELD: [&str; 5] = ["violent", "property", "drugs", "other", "political"];
pub const FREED: [&str; 7] = ["all", "violent", "property", "drugs", "other", "political", "remand"];
const POLITICAL: usize = 4;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrisonRules {
    pub harm: [f64;5],
    pub spared_first: f64,
    pub spared_reach: f64,
    pub crowding_push: [f64;2],
    pub longest_mean: f64,
    pub weight: [f64;4],
    pub longer: f64,
    pub oftener: f64,
    pub caught: f64,
    pub watched: f64,
    pub again: [f64;3],
    pub again_bound: [f64;2],
    pub jobs: f64,
    pub jobs_bound: [f64;2],
    pub severity: f64,
    pub crime_bound: [f64;2],
    pub usual: [f64;9],
    pub solved_money: f64,
    pub solved_floor: f64,
    pub solved_service: f64,
    pub solved_service_bound: [f64;2],
    pub solved_powers: [f64;2],
    pub solved_honesty: [f64;2],
    pub solved_gangs: f64,
    pub political_most: f64,
    pub political_weights: [f64;3],
    pub political_from: f64,
    pub political_power: i32,
    pub political_unrest: [f64;2],
    pub political_months: [f64;2],
    pub ratio_crime: [f64;2],
    pub ratio_solved: [f64;2],
    pub ratio_drugs: [f64;2],
    pub failing_below: f64,
    pub failing_months: f64,
    pub fixed: f64,
    pub place_price: f64,
    pub budget_cap: [f64;2],
    pub build_year: f64,
    pub build_full: f64,
    pub broke: [f64;2],
    pub close_year: f64,
    pub close_below: f64,
    pub unpaid_push: f64,
    pub strain_pace: f64,
    pub strain_start: f64,
    pub strain_after: f64,
    pub riot_dead: f64,
    pub riot_crowd: [f64;2],
    pub riot_fled: f64,
    pub riot_rooms: f64,
    pub riot_trust: f64,
    pub riot_unrest: f64,
    pub germs: f64,
    pub labour: f64,
    pub unfit_bound: [f64;2],
    pub pardon_most: f64,
    pub pardon_pause: i32,
    pub pardon_capital: [f64;2],
    pub fear_crime: f64,
    pub fear_violent: f64,
    pub fear_most: f64,
    pub glad: f64,
    pub fear_groups: [f64;10],
    pub glad_groups: [f64;10],
    pub glad_from: f64,
    pub offer_worth: [f64;3],
    pub offer_crowded: [f64;5],
    pub offer_months: i32,
    pub offer_political: [f64;5],
    pub views_political: [f64;4],
    pub views_other: [f64;4],
    pub views_share: f64,
    pub size: [f64;2],
    pub agenda: [f64;3],
    pub named_share: f64,
    pub news_amnesty: [f64;2],
    pub news_riot: [f64;2],
    pub news_crowded: [f64;3],
    pub news_boom: [f64;3],
}
pub fn prison_rules(d: &GameData) -> &'static PrisonRules {
    d.table(|d| {
        let mut v = d.extra("society/prison_rules.json").expect("data/society/prison_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/society/prison_rules.json does not hold every rule of the prisons")
    })
}
impl PrisonRules {
    pub fn spared(&self, rate: f64) -> f64 { self.spared_first * self.spared_reach * (1.0 - (-rate.max(0.0) / self.spared_reach).exp()) }
    pub fn feeling(&self, x: &Prisons, more: f64, freed: &[f64; 5]) -> (f64, f64) {
        (-(self.fear_crime * more + self.fear_violent * freed[0] / x.held[0].max(1e-9)).min(self.fear_most), if x.held[POLITICAL] > self.glad_from { self.glad * freed[POLITICAL] / x.held[POLITICAL] } else { 0.0 })
    }
    pub fn risky(&self, held: &[f64; 5], wait: &[f64; 5]) -> f64 { (0..5).map(|k| (held[k] + wait[k]) * self.harm[k]).sum() }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prisons {
    pub ready: bool,
    pub held: [f64; 5],
    pub wait: [f64; 5],
    pub term: [f64; 5],
    pub first: [f64; 5],
    pub term0: [f64; 5],
    pub stay: f64,
    pub loose: f64,
    pub room: f64,
    pub price: f64,
    pub bite: f64,
    pub strain: f64,
    pub entered: f64,
    pub left: f64,
    pub back: f64,
    pub due: f64,
    pub extra: f64,
    pub start: BTreeMap<String, f64>,
    pub freed: f64,
    pub amnesty: Option<Date>,
    pub riot: Option<Date>,
    pub riots: u32,
    pub told: BTreeMap<String, Date>,
}
impl Prisons {
    pub fn total(&self) -> f64 { self.held.iter().chain(&self.wait).sum() }
    pub fn cause(&self, k: usize) -> f64 { self.held[k] + self.wait[k] }
    pub fn remand(&self) -> f64 { self.wait.iter().sum() }
    pub fn crowd(&self) -> f64 { if self.room > 1e-9 { self.total() / self.room } else { 0.0 } }
    pub fn tension(&self, r: &PrisonRules) -> f64 { r.crowding_push[0] * (self.crowd() - 1.0).max(0.0) + r.crowding_push[1] * (self.crowd() - self.at("crowd").max(1.0)).max(0.0) }
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn dangerous(&self, r: &PrisonRules) -> f64 { (0..5).map(|k| self.cause(k) * r.harm[k]).sum() }
    pub fn blend(&mut self, o: &Prisons, k: f64) {
        let mix = |x: &mut f64, y: f64| *x += (y - *x) * k;
        for (x, y) in [(&mut self.held, &o.held), (&mut self.wait, &o.wait), (&mut self.term, &o.term), (&mut self.first, &o.first), (&mut self.term0, &o.term0)] { for (x, y) in x.iter_mut().zip(y) { mix(x, *y); } }
        for (x, y) in [(&mut self.stay, o.stay), (&mut self.loose, o.loose), (&mut self.room, o.room), (&mut self.price, o.price), (&mut self.bite, o.bite), (&mut self.strain, o.strain), (&mut self.entered, o.entered), (&mut self.left, o.left), (&mut self.back, o.back)] { mix(x, y); }
        for (key, x) in &mut self.start { if let Some(y) = o.start.get(key) { mix(x, *y); } }
    }
    fn below(&self, k: usize, months: f64) -> f64 { let x = months / self.term[k].max(0.1); 1.0 - (-x).exp() * (1.0 + x) }
    pub fn touched(&self, who: &str, share: f64, months: i32) -> ([f64; 5], [f64; 5]) {
        let share = share.clamp(0.0, 1.0);
        let named = |k: usize| who == "all" || HELD[k] == who;
        let held = std::array::from_fn(|k| if !named(k) { 0.0 } else { self.held[k] * share * if months == 0 || who == "political" { 1.0 } else if k == POLITICAL { 0.0 } else { self.below(k, months as f64) } });
        let wait = std::array::from_fn(|k| if who == "remand" || named(k) && months == 0 { self.wait[k] * share } else { 0.0 });
        (held, wait)
    }
    pub fn free(&mut self, r: &PrisonRules, who: &str, share: f64, months: i32, now: Date) -> f64 {
        let (held, wait) = self.touched(who, share, months);
        let mut out = 0.0;
        for k in 0..5 {
            let gone = held[k] + wait[k];
            if months > 0 && k != POLITICAL && self.held[k] - held[k] > 1e-9 { let t = self.term[k].max(0.1); let x = months as f64 / t; self.term[k] = (t * (1.0 - share.clamp(0.0, 1.0) * (1.0 - (-x).exp() * (1.0 + x + 0.5 * x * x))) * self.held[k] / (self.held[k] - held[k])).clamp(t, r.longest_mean * t); }
            self.held[k] -= held[k];
            self.wait[k] -= wait[k];
            if k != POLITICAL { self.loose += gone; }
            out += gone;
        }
        if out > 1e-9 { self.freed = out; self.amnesty = Some(now); }
        out
    }
}

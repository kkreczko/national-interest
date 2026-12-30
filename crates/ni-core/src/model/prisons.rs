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
    pub long_share: f64,
    pub long_times: f64,
    pub weight: [f64;4],
    pub longer: f64,
    pub oftener: f64,
    pub caught: f64,
    pub watched: f64,
    pub again: [f64;3],
    pub again_by: [f64;4],
    pub again_steps: [f64;3],
    pub again_served: [f64;4],
    pub court_brought: f64,
    pub court_pending: f64,
    pub court_money: f64,
    pub court_service: f64,
    pub court_bound: [f64;2],
    pub remand_backlog: f64,
    pub deaths: f64,
    pub deaths_crowded: f64,
    pub deaths_bound: [f64;2],
    pub ruling_crowd: f64,
    pub ruling_law: f64,
    pub ruling_months: f64,
    pub ruling_pause: i32,
    pub ruling_pay: f64,
    pub ruling_cut: f64,
    pub ruling_build: f64,
    pub ruling_trust: f64,
    pub work_worth: f64,
    pub possession: f64,
    pub agenda_spare: f64,
    pub again_bound: [f64;2],
    pub jobs: f64,
    pub jobs_bound: [f64;2],
    pub severity: f64,
    pub crime_bound: [f64;2],
    pub usual: BTreeMap<String, f64>,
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
    pub staff_pay: f64,
    pub keep: f64,
    pub crew_pace: f64,
    pub crew_push: f64,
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
    pub news_ruling: f64,
    pub again_ages: [usize;4],
    pub labour_ages: [usize;2],
    pub term_least: f64,
    pub queue_least: [f64;2],
    pub freed_least: f64,
    pub feeling_shown: f64,
    pub warn_crime: f64,
    pub returns_months: i32,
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
    pub fn jump(&self, x: &Prisons, who: &str, share: f64, months: i32) -> f64 {
        let stays = |x: &Prisons, k: usize| x.wait[k] + x.held[k] - if k == POLITICAL { 0.0 } else { x.leaving(self, k, 0.0).iter().sum::<f64>() };
        let mut after = x.clone();
        after.free(self, who, share, months, Date(0));
        let less: f64 = (0..5).map(|k| (stays(x, k) - stays(&after, k) - if k == POLITICAL { 0.0 } else { (after.out[k] - x.out[k]) * x.returning(self, k) }) * self.harm[k]).sum();
        self.spared(x.dangerous(self)) - self.spared((x.dangerous(self) - less.max(0.0)).max(0.0))
    }
    pub fn long_entries(&self) -> f64 { self.long_share / self.long_times }
    pub fn brief_times(&self) -> f64 { (1.0 - self.long_share) / (1.0 - self.long_entries()) }
    pub fn served(&self, term: f64) -> f64 {
        let past = |m: f64| (-m / term.max(0.1)).exp();
        let edges = [1.0, past(self.again_steps[0]), past(self.again_steps[1]), past(self.again_steps[2]), 0.0];
        (0..4).map(|i| self.again_served[i] * (edges[i] - edges[i + 1])).sum()
    }
}

fn below(months: f64, term: f64) -> f64 { let x = months / term.max(0.1); 1.0 - (-x).exp() * (1.0 + x) }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prisons {
    pub ready: bool,
    pub opening: bool,
    pub held: [f64; 5],
    pub long: [f64; 4],
    pub wait: [f64; 5],
    pub term: [f64; 5],
    pub first: [f64; 5],
    pub term0: [f64; 5],
    pub stay: f64,
    pub loose: f64,
    pub out: [f64; 4],
    pub crew: f64,
    pub queue: f64,
    pub judged: f64,
    pub cramped: f64,
    pub ruling: Option<Date>,
    pub rulings: u32,
    pub redress: f64,
    pub died: f64,
    pub filled: Vec<String>,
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
    pub fn needless(&self, crime: f64) -> f64 { if crime < self.at("crime") { (self.total() / self.at("total").max(1e-9)).max(1.0).ln() } else { 0.0 } }
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn cost(&self, r: &PrisonRules) -> f64 { (r.staff_pay * self.crew + r.keep * self.total()) * 1e-5 }
    pub fn crew_needed(&self) -> f64 { self.at("crew") * self.room / self.at("room").max(1e-9) }
    pub fn short_of_staff(&self) -> f64 { (1.0 - self.crew / self.crew_needed().max(1e-9)).clamp(0.0, 1.0) }
    pub fn backlog(&self) -> f64 { self.queue / self.judged.max(1e-9) }
    pub fn returning(&self, r: &PrisonRules, k: usize) -> f64 { r.caught * r.again_by[k] * r.served(self.term[k]) / r.served(self.term0[k]).max(1e-9) }
    pub fn dangerous(&self, r: &PrisonRules) -> f64 { (0..5).map(|k| self.cause(k) * r.harm[k]).sum() }
    pub fn blend(&mut self, o: &Prisons, k: f64) {
        let mix = |x: &mut f64, y: f64| *x += (y - *x) * k;
        for (x, y) in [(&mut self.held, &o.held), (&mut self.wait, &o.wait), (&mut self.term, &o.term), (&mut self.first, &o.first), (&mut self.term0, &o.term0)] { for (x, y) in x.iter_mut().zip(y) { mix(x, *y); } }
        for (x, y) in [(&mut self.stay, o.stay), (&mut self.loose, o.loose), (&mut self.crew, o.crew), (&mut self.queue, o.queue), (&mut self.judged, o.judged), (&mut self.cramped, o.cramped), (&mut self.redress, o.redress), (&mut self.died, o.died), (&mut self.room, o.room), (&mut self.price, o.price), (&mut self.bite, o.bite), (&mut self.strain, o.strain), (&mut self.entered, o.entered), (&mut self.left, o.left), (&mut self.back, o.back)] { mix(x, y); }
        for (x, y) in self.long.iter_mut().zip(&o.long) { mix(x, *y); }
        for (x, y) in self.out.iter_mut().zip(&o.out) { mix(x, *y); }
        for (key, x) in &mut self.start { if let Some(y) = o.start.get(key) { mix(x, *y); } }
    }
    pub fn passed(stock: f64, into: f64, stay: f64) -> f64 { if stay >= 1.0 { stock / stay } else { stock + into * (1.0 - stay.max(0.0)) } }
    pub fn leaving(&self, r: &PrisonRules, k: usize, into: f64) -> [f64; 2] {
        let brief = (self.held[k] - self.long[k]).max(0.0);
        [Prisons::passed(brief, into * (1.0 - r.long_entries()), r.brief_times() * self.term[k]), Prisons::passed(self.long[k], into * r.long_entries(), r.long_times * self.term[k])]
    }
    pub fn touched(&self, r: &PrisonRules, who: &str, share: f64, months: i32) -> ([f64; 5], [f64; 5]) {
        let share = share.clamp(0.0, 1.0);
        let named = |k: usize| who == "all" || HELD[k] == who;
        let held = std::array::from_fn(|k| if !named(k) { 0.0 } else { self.held[k] * share * if months == 0 || who == "political" { 1.0 } else if k == POLITICAL { 0.0 } else { let (m, long) = (months as f64, self.long[k] / self.held[k].max(1e-9)); (1.0 - long) * below(m, r.brief_times() * self.term[k]) + long * below(m, r.long_times * self.term[k]) } });
        let wait = std::array::from_fn(|k| if who == "remand" || named(k) && months == 0 { self.wait[k] * share } else { 0.0 });
        (held, wait)
    }
    pub fn free(&mut self, r: &PrisonRules, who: &str, share: f64, months: i32, now: Date) -> f64 {
        let (held, wait) = self.touched(r, who, share, months);
        let mut out = 0.0;
        for k in 0..5 {
            let gone = held[k] + wait[k];
            if k != POLITICAL && self.held[k] > 1e-9 { self.long[k] -= if months == 0 { self.long[k] * held[k] / self.held[k] } else { self.long[k] * share.clamp(0.0, 1.0) * if held[k] > 0.0 { below(months as f64, r.long_times * self.term[k]) } else { 0.0 } }; }
            self.held[k] -= held[k];
            self.wait[k] -= wait[k];
            if k != POLITICAL { self.loose += gone; self.out[k] += gone; }
            out += gone;
        }
        if out > 1e-9 { self.freed = out; self.amnesty = Some(now); }
        out
    }
}

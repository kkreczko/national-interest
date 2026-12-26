use super::Date;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const HELD: [&str; 5] = ["violent", "property", "drugs", "other", "political"];
pub const FREED: [&str; 7] = ["all", "violent", "property", "drugs", "other", "political", "remand"];
pub const HARM: [f64; 5] = [0.94, 1.08, 1.01, 0.97, 0.0];
const POLITICAL: usize = 4;
const FIRST: f64 = 0.00444;
const REACH: f64 = 174.0;
pub fn spared(rate: f64) -> f64 { FIRST * REACH * (1.0 - (-rate.max(0.0) / REACH).exp()) }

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
    pub fn tension(&self) -> f64 { 2.0 * (self.crowd() - 1.0).max(0.0) + 4.0 * (self.crowd() - self.at("crowd").max(1.0)).max(0.0) }
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn dangerous(&self) -> f64 { (0..5).map(|k| self.cause(k) * HARM[k]).sum() }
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
    pub fn free(&mut self, who: &str, share: f64, months: i32, now: Date) -> f64 {
        let (held, wait) = self.touched(who, share, months);
        let mut out = 0.0;
        for k in 0..5 {
            let gone = held[k] + wait[k];
            if months > 0 && k != POLITICAL && self.held[k] - held[k] > 1e-9 { let t = self.term[k].max(0.1); let x = months as f64 / t; self.term[k] = (t * (1.0 - share.clamp(0.0, 1.0) * (1.0 - (-x).exp() * (1.0 + x + 0.5 * x * x))) * self.held[k] / (self.held[k] - held[k])).clamp(t, 6.0 * t); }
            self.held[k] -= held[k];
            self.wait[k] -= wait[k];
            if k != POLITICAL { self.loose += gone; }
            out += gone;
        }
        if out > 1e-9 { self.freed = out; self.amnesty = Some(now); }
        out
    }
}

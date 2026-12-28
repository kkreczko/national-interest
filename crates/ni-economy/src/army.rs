use crate::stat::Stat;
use ni_core::prelude::*;

#[derive(Default)]
pub struct Basket { pub keep: Vec<(usize, f64)>, pub build: Vec<(usize, f64)> }

impl Basket {
    pub fn all(&self) -> impl Iterator<Item = &(usize, f64)> { self.keep.iter().chain(&self.build) }
}

pub fn initial(st: &Stat, d: &GameData, _country: CountryId, policies: &[f64]) -> Basket { usual(st, policies[d.policy("spend_military").i()]) }

pub fn usual(st: &Stat, share: f64) -> Basket {
    let (build, keep) = st.army.iter().map(|(g, w)| (*g, share * w)).partition(|v| st.lasting[v.0]);
    Basket { keep, build }
}

pub fn ordered(army: &Army) -> bool { !army.keep.want.is_empty() || !army.build.want.is_empty() }

pub fn paid(army: &Army) -> f64 { army.keep.paid + army.build.paid + army.rest.paid }

pub fn open(army: &mut Army, goods: usize) {
    for o in army.orders() {
        o.got.clear();
        o.got.resize(goods, 0.0);
        o.paid = 0.0;
    }
}

pub fn plan(st: &Stat, army: &mut Army, price: &[f64], funding: f64, week: f64) {
    let granted = funding * army.granted.clamp(0.0, 1.0);
    for o in [&mut army.keep, &mut army.build] { o.plan = price.iter().enumerate().map(|(g, p)| o.want.get(g).copied().unwrap_or(0.0).max(0.0) / 4.0 * p * granted).collect(); }
    army.rest.plan = vec![0.0; price.len()];
    let left = army.unlisted.max(0.0) * week * funding;
    if army.mix.len() == price.len() { for (p, k) in army.rest.plan.iter_mut().zip(&army.mix) { *p = k * left; } }
    else { for (g, v) in usual(st, left).all() { army.rest.plan[*g] += v; } }
}

pub fn follow(army: &mut Army, goods: usize, basket: &Basket, worth: impl Fn(usize) -> f64) {
    for (o, b) in [(&mut army.keep, &basket.keep), (&mut army.build, &basket.build)] {
        o.plan = vec![0.0; goods];
        for (g, v) in b { o.plan[*g] += v * worth(*g); }
    }
    army.rest.plan = vec![0.0; goods];
}

pub fn receive(army: &mut Army, g: usize, planned: f64, paid: f64, units: f64) {
    for o in army.orders() {
        let part = o.plan.get(g).copied().unwrap_or(0.0) / planned;
        if !(part > 0.0) || o.got.len() <= g { continue; }
        o.got[g] += units * part;
        o.paid += paid * part;
    }
}

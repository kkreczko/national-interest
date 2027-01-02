use crate::rules::{Rules, rules};
use ni_core::prelude::*;
use std::collections::BTreeSet;

pub const SUNNI: usize = 4;
pub fn cref(c: CountryId) -> EntityRef { EntityRef::Country(c) }
pub fn usd(c: &Country, local: f64) -> f64 { local / c.econ.m.fx.max(1e-9) }
pub fn mean(c: &Country, f: impl Fn(&Region, &Group) -> f64) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for r in &c.regions { for g in &r.groups { s += f(r, g) * g.size; n += g.size; } }
    s / f64::max(n, 1e-9)
}
fn heat(rule: &Rules, c: &Country, near: f64) -> [f64; 7] {
    let p = &c.politics;
    let n = c.population().max(1e-9);
    [p.stability, p.legitimacy, mean(c, |_, g| g.radicalism), c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / n, mean(c, |_, g| (rule.facts.content - g.approval).max(0.0)), c.econ.m.gdp_real / n, near]
}

#[derive(Clone, Debug, Default)]
pub struct Facts {
    pub iso: String, pub alive: bool, pub weak: f64, pub poor: f64, pub people: f64, pub excluded: f64, pub sunni: f64, pub muslims: f64, pub shock: f64, pub shocks: Vec<(&'static str, f64)>,
    pub income: f64, pub fx: f64, pub men: f64, pub quality: f64, pub will: f64, pub police: f64, pub effort: f64, pub near: f64,
}
impl Facts {
    pub fn army(&self) -> f64 { self.men * self.quality * self.will }
}

pub fn neighbours(w: &World) -> Vec<BTreeSet<CountryId>> {
    let mut out = vec![BTreeSet::new(); w.countries.len()];
    let n = w.network.regions;
    for e in &w.network.edges {
        if e.a >= n || e.b >= n || !matches!(e.mode, Mode::Road | Mode::Rail) { continue; }
        let (a, b) = (w.region_loc[e.a as usize].0, w.region_loc[e.b as usize].0);
        if a != b { out[a.i()].insert(b); out[b.i()].insert(a); }
    }
    out
}
pub fn blaze(rule: &Rules, w: &World, c: CountryId) -> f64 {
    let war = w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)) && x.losses.iter().sum::<f64>() > rule.fight.war);
    ((1.0 + w.conflict.intensity(c)).log10() / rule.facts.blaze).max(if war { rule.facts.blaze_war } else { 0.0 }).min(1.0)
}

pub fn effort(rule: &Rules, s: &Counter) -> f64 { rule.facts.effort.of(s.approach) + rule.facts.effort_more * s.effort }
pub fn learn(w: &World, d: &GameData, near: &[BTreeSet<CountryId>]) -> Vec<Facts> {
    let rule = rules(d);
    let mut hit = vec![[false; 2]; w.countries.len()];
    for e in w.events.iter().rev().take_while(|e| w.date.months_since(e.date) < rule.facts.shock_months) { let k = match e.key.as_str() { "politics.crackdown" => 0, "politics.coup" => 1, _ => continue }; if let Some(c) = e.countries.first() { hit[c.i()][k] = true; } }
    w.countries.iter().map(|c| one(w, d, near, c, hit[c.id.i()])).collect()
}
fn one(w: &World, d: &GameData, near: &[BTreeSet<CountryId>], c: &Country, hit: [bool; 2]) -> Facts {
    let rule = rules(d);
    if !c.alive() { return Facts::default(); }
    let def = &d.countries[c.id.i()];
    let i = |k: &str| def.ind(k);
    let near_now = near[c.id.i()].iter().map(|x| blaze(rule, w, *x)).fold(0.0, f64::max);
    let now = heat(rule, c, near_now);
    let was = w.conflict.origin.get(&c.id).copied().unwrap_or(now);
    let n = c.population().max(1e-9);
    let cap = rule.facts.capacity[0] * c.able() + rule.facts.capacity[1] * i("stability") + rule.facts.capacity[2] * c.fair() + rule.facts.capacity[3] * c.clean() + rule.facts.capacity[4] * (now[0] - was[0]) + rule.facts.capacity[5] * (now[1] - was[1]);
    let rich = i("gdp_pc_ppp").max(rule.facts.income_least) * (now[5] / was[5].max(1e-12)).clamp(rule.facts.income_change[0], rule.facts.income_change[1]);
    let shocks: Vec<(&'static str, f64)> = vec![
        ("why.conflict.radical", rule.facts.shock_by[0] * (now[2] - was[2])), ("why.conflict.unrest", rule.facts.shock_by[1] * (now[3] - was[3])), ("why.conflict.anger", rule.facts.shock_by[2] * (now[4] - was[4])),
        ("why.conflict.crackdown", if hit[0] { rule.facts.shock_by[3] } else { 0.0 }), ("why.conflict.coup", if hit[1] { rule.facts.shock_by[4] } else { 0.0 }),
        ("why.conflict.neighbour", rule.facts.shock_by[5] * (now[6] - was[6])),
    ];
    let shock = shocks.iter().map(|x| x.1).sum::<f64>().clamp(rule.facts.shock[0], rule.facts.shock[1]);
    let m = &c.military;
    let front: f64 = c.forces.units.iter().filter(|u| matches!(u.duty, Duty::Front | Duty::Moving | Duty::Forming)).map(|u| u.men).sum();
    let gear = m.equipment / m.personnel.max(1.0) * 1000.0;
    let lost = (now[1] - was[1]).min(0.0);
    let held = w.conflict.movements.iter().filter(|x| x.alive() && x.home == c.id && x.band != Band::Militia).map(|x| x.held).sum::<f64>().min(1.0);
    let will = ((rule.facts.will_morale[0] + rule.facts.will_morale[1] * m.morale) * (rule.facts.will_loyal[0] + rule.facts.will_loyal[1] * c.politics.pillars[0]) * rule.facts.will_scale * (1.0 - rule.facts.will_held * held) + rule.facts.will_lost * lost).clamp(rule.facts.will[0], rule.facts.will[1]);
    let s = w.conflict.stances.get(&c.id).copied().unwrap_or_default();
    Facts {
        iso: c.iso3.clone(), alive: true, weak: (1.0 - cap).clamp(0.0, 1.0), poor: 1.0 - ((rich / 1000.0).ln() / rule.facts.poor_span.ln()).clamp(0.0, 1.0), people: (n / 10_000.0).max(1e-6).ln(),
        excluded: w.conflict.excluded.get(&c.id).copied().unwrap_or(0.0), sunni: c.regions.iter().map(|r| r.pop.faith.share[SUNNI] * r.pop.total()).sum::<f64>() / n, muslims: c.regions.iter().map(|r| r.pop.faith.share[SUNNI..SUNNI + 3].iter().sum::<f64>() * r.pop.total()).sum::<f64>(), shock, shocks,
        income: c.econ.m.gdp / (n * 1000.0).max(1.0), fx: c.econ.m.fx.max(1e-9), men: (m.personnel - front).max(rule.facts.men_left * m.personnel),
        quality: ((gear / rule.facts.gear).clamp(rule.facts.gear_range[0], rule.facts.gear_range[1])).powf(rule.facts.gear_power) * (rule.facts.trained[0] + rule.facts.trained[1] * m.training) * (rule.facts.supplied[0] + rule.facts.supplied[1] * m.supplies), will,
        police: n * 1000.0 * rule.facts.police * (c.policy(d.policy("spend_police")) / d.policies[d.policy("spend_police").i()].default.max(1e-6)).clamp(rule.facts.police_paid[0], rule.facts.police_paid[1]) * (rule.facts.police_able[0] + rule.facts.police_able[1] * cap.clamp(0.0, 1.0)),
        effort: effort(rule, &s), near: near_now,
    }
}
pub fn remember(rule: &Rules, w: &mut World, near: &[BTreeSet<CountryId>]) {
    for c in w.country_ids().collect::<Vec<_>>() { if !w.conflict.origin.contains_key(&c) { let v = heat(rule, w.country(c), near[c.i()].iter().map(|x| blaze(rule, w, *x)).fold(0.0, f64::max)); w.conflict.origin.insert(c, v); } }
    let ease = |a: &mut f64, b: f64| *a += (b - *a) / rule.facts.forget;
    for c in w.country_ids().collect::<Vec<_>>() { let v = heat(rule, w.country(c), 0.0); if let Some(o) = w.conflict.origin.get_mut(&c) { for i in 2..5 { ease(&mut o[i], v[i]); } } }
}

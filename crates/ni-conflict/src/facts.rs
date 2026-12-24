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
fn heat(c: &Country, near: f64) -> [f64; 7] {
    let p = &c.politics;
    let n = c.population().max(1e-9);
    [p.stability, p.legitimacy, mean(c, |_, g| g.radicalism), c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / n, mean(c, |_, g| (0.4 - g.approval).max(0.0)), c.econ.m.gdp_real / n, near]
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
pub fn blaze(w: &World, c: CountryId) -> f64 {
    let war = w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&c) || x.defenders.contains(&c)) && x.losses.iter().sum::<f64>() > 1000.0);
    ((1.0 + w.conflict.intensity(c)).log10() / 4.5).max(if war { 0.7 } else { 0.0 }).min(1.0)
}

pub fn learn(w: &World, d: &GameData, near: &[BTreeSet<CountryId>]) -> Vec<Facts> {
    let mut hit = vec![[false; 2]; w.countries.len()];
    for e in w.events.iter().rev().take_while(|e| w.date.months_since(e.date) < 12) { let k = match e.key.as_str() { "politics.crackdown" => 0, "politics.coup" => 1, _ => continue }; if let Some(c) = e.countries.first() { hit[c.i()][k] = true; } }
    w.countries.iter().map(|c| one(w, d, near, c, hit[c.id.i()])).collect()
}
fn one(w: &World, d: &GameData, near: &[BTreeSet<CountryId>], c: &Country, hit: [bool; 2]) -> Facts {
    if !c.alive() { return Facts::default(); }
    let def = &d.countries[c.id.i()];
    let i = |k: &str| def.ind(k);
    let near_now = near[c.id.i()].iter().map(|x| blaze(w, *x)).fold(0.0, f64::max);
    let now = heat(c, near_now);
    let was = w.conflict.origin.get(&c.id).copied().unwrap_or(now);
    let n = c.population().max(1e-9);
    let cap = 0.45 * i("gov_eff") + 0.2 * i("stability") + 0.2 * i("rule_of_law") + 0.15 * i("corruption") + 0.3 * (now[0] - was[0]) + 0.15 * (now[1] - was[1]);
    let rich = i("gdp_pc_ppp").max(300.0) * (now[5] / was[5].max(1e-12)).clamp(0.2, 5.0);
    let shocks: Vec<(&'static str, f64)> = vec![
        ("why.conflict.radical", 2.0 * (now[2] - was[2])), ("why.conflict.unrest", 1.2 * (now[3] - was[3])), ("why.conflict.anger", 2.0 * (now[4] - was[4])),
        ("why.conflict.crackdown", if hit[0] { 0.6 } else { 0.0 }), ("why.conflict.coup", if hit[1] { 0.4 } else { 0.0 }),
        ("why.conflict.neighbour", 0.7 * (now[6] - was[6])),
    ];
    let shock = shocks.iter().map(|x| x.1).sum::<f64>().clamp(-1.5, 2.0);
    let m = &c.military;
    let front: f64 = c.forces.units.iter().filter(|u| matches!(u.duty, Duty::Front | Duty::Moving | Duty::Forming)).map(|u| u.men).sum();
    let gear = m.equipment / m.personnel.max(1.0) * 1000.0;
    let lost = (now[1] - was[1]).min(0.0);
    let held = w.conflict.movements.iter().filter(|x| x.alive() && x.home == c.id && x.band != Band::Militia).map(|x| x.held).sum::<f64>().min(1.0);
    let will = ((0.25 + 0.75 * m.morale) * (0.35 + 0.65 * c.politics.pillars[0]) * 1.35 * (1.0 - 0.6 * held) + 0.3 * lost).clamp(0.1, 1.1);
    let s = w.conflict.stances.get(&c.id).copied().unwrap_or_default();
    Facts {
        iso: c.iso3.clone(), alive: true, weak: (1.0 - cap).clamp(0.0, 1.0), poor: 1.0 - ((rich / 1000.0).ln() / 60f64.ln()).clamp(0.0, 1.0), people: (n / 10_000.0).max(1e-6).ln(),
        excluded: w.conflict.excluded.get(&c.id).copied().unwrap_or(0.0), sunni: c.regions.iter().map(|r| r.pop.faith.share[SUNNI] * r.pop.total()).sum::<f64>() / n, muslims: c.regions.iter().map(|r| r.pop.faith.share[SUNNI..SUNNI + 3].iter().sum::<f64>() * r.pop.total()).sum::<f64>(), shock, shocks,
        income: c.econ.m.gdp / (n * 1000.0).max(1.0), fx: c.econ.m.fx.max(1e-9), men: (m.personnel - front).max(0.1 * m.personnel),
        quality: ((gear / 30.0).clamp(0.02, 12.0)).powf(0.2) * (0.5 + 0.5 * m.training) * (0.6 + 0.4 * m.supplies), will,
        police: n * 1000.0 * 0.0022 * (c.policy(d.policy("spend_police")) / d.policies[d.policy("spend_police").i()].default.max(1e-6)).clamp(0.3, 2.0) * (0.4 + 0.6 * cap.clamp(0.0, 1.0)),
        effort: match s.approach { Approach::Contain => 0.15, Approach::Hearts => 0.28, Approach::Force => 0.38 } + 0.3 * s.effort, near: near_now,
    }
}
pub fn remember(w: &mut World, near: &[BTreeSet<CountryId>]) {
    for c in w.country_ids().collect::<Vec<_>>() { if !w.conflict.origin.contains_key(&c) { let v = heat(w.country(c), near[c.i()].iter().map(|x| blaze(w, *x)).fold(0.0, f64::max)); w.conflict.origin.insert(c, v); } }
    let ease = |a: &mut f64, b: f64| *a += (b - *a) / 180.0;
    for c in w.country_ids().collect::<Vec<_>>() { let v = heat(w.country(c), 0.0); if let Some(o) = w.conflict.origin.get_mut(&c) { for i in 2..5 { ease(&mut o[i], v[i]); } } }
}

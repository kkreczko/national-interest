use crate::stat::Stat;
use ni_core::prelude::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Cash { share: f64, to: BTreeMap<String, f64> }
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Poor { line: f64, spread: f64 }
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Works { share: f64, pay: f64, pool: f64, build: f64, pace: f64, to: BTreeMap<String, f64> }
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Settle { months: f64, gap: f64, boost: f64, course: f64, able: f64 }
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Programmes { goods: BTreeMap<String, BTreeMap<String, f64>>, cash: BTreeMap<String, Cash>, poor: Poor, works: Works, settle: Settle }

pub fn budget(c: &Country, kind: &str) -> f64 { c.measures.iter().map(|m| match &m.op { LawOp::Program { kind: k, budget, .. } if k == kind => *budget, _ => 0.0 }).sum() }

fn below(x: f64) -> f64 { 1.0 / (1.0 + (-1.702 * x).exp()) }

impl Works { fn part(&self, k: usize) -> f64 { self.to.get(GroupKind::ALL[k].id()).copied().unwrap_or(0.0) } }

impl Programmes {
    pub fn load(d: &GameData) -> Self { serde_json::from_value(d.extra("economy/programmes.json").expect("data/economy/programmes.json")).expect("data/economy/programmes.json") }
    pub fn goods(&self, kind: &str) -> impl Iterator<Item = (&str, f64)> { self.goods.get(kind).unwrap_or(&self.goods["*"]).iter().map(|(k, v)| (k.as_str(), *v)) }
    pub fn reach(&self, c: &Country, kind: &str) -> (f64, [f64; 10]) {
        let heads: [f64; 10] = std::array::from_fn(|k| c.regions.iter().map(|r| r.groups[k].size).sum::<f64>().max(1e-9));
        match self.cash.get(kind) {
            Some(x) if x.to.is_empty() => (x.share, self.need(c)),
            Some(x) => (x.share, std::array::from_fn(|k| x.to.get(GroupKind::ALL[k].id()).copied().unwrap_or(0.0) / heads[k])),
            None if kind == "jobs" => (self.works.share, std::array::from_fn(|k| self.works.part(k) / heads[k])),
            None => (0.0, [0.0; 10]),
        }
    }
    pub fn need(&self, c: &Country) -> [f64; 10] {
        let mut v: Vec<(f64, f64)> = c.regions.iter().flat_map(|r| &r.groups).filter(|g| g.size > 0.0).map(|g| (g.income.max(1e-6), g.size)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        let half = v.iter().map(|x| x.1).sum::<f64>() / 2.0;
        let mut sum = 0.0;
        let line = self.poor.line * v.iter().find(|x| { sum += x.1; sum >= half }).map_or(0.0, |x| x.0);
        std::array::from_fn(|k| {
            let (n, y) = c.regions.iter().fold((0.0, 0.0), |a, r| (a.0 + r.groups[k].size, a.1 + r.groups[k].size * r.groups[k].income.max(0.0)));
            if n <= 0.0 || line <= 0.0 { return 0.0; }
            let y = (y / n).max(1e-6);
            let (s, z) = (self.poor.spread, ((line / y).ln() + 0.5 * self.poor.spread * self.poor.spread) / self.poor.spread);
            (line * below(z) - y * below(z - s)).max(0.0) / line
        })
    }
}

pub fn pay(st: &Stat, c: &Country, y: f64) -> Vec<(usize, usize, f64, Flow)> {
    let t = &st.programmes;
    let mut out = vec![];
    let free = |r: &Region| r.occupied_by.is_none();
    for (kind, cash) in &t.cash {
        let sum = budget(c, kind) * cash.share * y;
        if sum <= 0.0 { continue; }
        let weights: [f64; 10] = if cash.to.is_empty() { t.need(c) } else { std::array::from_fn(|k| cash.to.get(GroupKind::ALL[k].id()).copied().unwrap_or(0.0)) };
        let heads: [f64; 10] = if cash.to.is_empty() { [1.0; 10] } else { std::array::from_fn(|k| 1.0 / c.regions.iter().filter(|r| free(r)).map(|r| r.groups[k].size).sum::<f64>().max(1e-9)) };
        let all: f64 = c.regions.iter().filter(|r| free(r)).flat_map(|r| (0..10).map(|k| r.groups[k].size * heads[k] * weights[k])).sum();
        if all <= 0.0 { continue; }
        for (i, r) in c.regions.iter().enumerate().filter(|x| free(x.1)) { for k in 0..10 { let v = sum * r.groups[k].size * heads[k] * weights[k] / all; if v > 0.0 { out.push((i, k, v, Flow::Program)); } } }
    }
    let wage = c.econ.x.month_wages * t.works.pay;
    for (i, r) in c.regions.iter().enumerate().filter(|x| free(x.1)) { if r.econ.works > 0.0 { let v = r.econ.works * wage; for k in 0..10 { let v = v * t.works.part(k); if v > 0.0 { out.push((i, k, v, Flow::PublicWages)); } } } }
    out
}

pub fn hire(st: &Stat, c: &mut Country) {
    let t = &st.programmes.works;
    let money = budget(c, "jobs") * t.share * c.econ.m.gdp / 12.0 * crate::fiscal::paid(&c.econ.x);
    let places = money / (c.econ.x.month_wages * t.pay).max(1e-12);
    let idle: Vec<f64> = c.regions.iter().map(|r| if r.occupied_by.is_none() { (r.econ.labor - r.econ.employed + r.econ.works).max(0.0) } else { 0.0 }).collect();
    let all: f64 = idle.iter().sum::<f64>().max(1e-9);
    for (r, n) in c.regions.iter_mut().zip(idle) {
        let goal = (places * n / all).min(t.pool * n);
        r.econ.works = if goal > 0.0 { r.econ.works.min(n) + (goal - r.econ.works.min(n)) * t.pace } else { 0.0 };
    }
}
pub fn roads(st: &Stat, c: &Country) -> f64 { budget(c, "jobs") * st.programmes.works.build }

pub fn cover(st: &Stat, c: &Country) -> f64 {
    let t = &st.programmes.settle;
    let each = t.course * c.econ.m.gdp / c.population().max(1e-9);
    (c.policies[st.p.integration_programs] + budget(c, "integration") * c.econ.m.gdp / (c.econ.x.newcomers * each).max(1e-9)).clamp(0.0, 1.0)
}
pub fn settle(st: &Stat, c: &mut Country) {
    let t = &st.programmes.settle;
    let come = (c.society.folk.kin.iter().map(|k| k.came).sum::<f64>() + c.society.refuge.came_y) / 12.0;
    if !c.econ.x.settled { c.econ.x.settled = true; c.econ.x.newcomers = come * t.months; c.econ.x.newcomers = come * t.months / (1.0 + t.boost * cover(st, c)); c.econ.x.newcomers0 = c.econ.x.newcomers; return; }
    let speed = (1.0 + t.boost * cover(st, c)) / t.months;
    c.econ.x.newcomers += come - c.econ.x.newcomers * speed;
}
pub fn apart(st: &Stat, c: &Country) -> f64 { let t = &st.programmes.settle; t.gap * t.able * (c.econ.x.newcomers0 - c.econ.x.newcomers) }

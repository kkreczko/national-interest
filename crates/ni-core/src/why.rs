use crate::{ids::CauseId, model::{Country, Date}};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

pub const REST: &str = "why.rest";
pub const KEEP: usize = 24;
pub const YEAR: usize = 13;
const LEAST: f64 = 1e-12;

#[derive(Clone, Debug, PartialEq)]
pub struct Step { pub key: String, pub cause: Option<CauseId>, pub value: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Month { pub at: Date, pub value: f64, pub steps: Vec<(u16, f32)> }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Trail {
    pub keys: Vec<(String, Option<CauseId>)>,
    pub now: Vec<f64>,
    pub level: Vec<f64>,
    pub value: Option<f64>,
    pub said: Option<f64>,
    pub months: VecDeque<Month>,
}

#[derive(Clone, Debug, Default)]
pub struct Change { pub from: f64, pub to: f64, pub months: usize, pub since: Option<Date>, pub steps: Vec<Step> }
impl Change {
    pub fn rest(&self) -> f64 { self.steps.iter().filter(|s| s.key == REST).map(|s| s.value).sum() }
    pub fn moved(&self) -> f64 { self.steps.iter().map(|s| s.value.abs()).sum() }
}

impl Trail {
    fn at(&mut self, key: &str, cause: Option<CauseId>) -> usize {
        if let Some(i) = self.keys.iter().position(|k| k.1 == cause && k.0 == key) { return i; }
        self.keys.push((key.to_string(), cause));
        self.keys.len() - 1
    }
    pub fn add(&mut self, key: &str, cause: Option<CauseId>, value: f64) {
        if !value.is_finite() || value == 0.0 { return; }
        let i = self.at(key, cause);
        if self.now.len() <= i { self.now.resize(i + 1, 0.0); }
        self.now[i] += value;
    }
    pub fn levels<'a>(&mut self, list: impl IntoIterator<Item = (&'a str, f64)>) {
        let fresh = self.level.is_empty();
        let mut next = vec![0.0; self.level.len()];
        for (key, v) in list {
            if !v.is_finite() { continue; }
            let i = self.at(key, None);
            if next.len() <= i { next.resize(i + 1, 0.0); }
            next[i] += v;
        }
        if !fresh {
            if self.now.len() < next.len() { self.now.resize(next.len(), 0.0); }
            for (i, v) in next.iter().enumerate() { self.now[i] += v - self.level.get(i).copied().unwrap_or(0.0); }
        }
        self.level = next;
    }
    pub fn follow<'a>(&mut self, list: impl IntoIterator<Item = (&'a str, f64)>, pace: f64, scale: f64) {
        let fresh = self.level.is_empty();
        for (key, v) in list {
            if !v.is_finite() { continue; }
            let i = self.at(key, None);
            if self.level.len() <= i { self.level.resize(i + 1, 0.0); }
            let step = if fresh { v } else { (v - self.level[i]) * pace };
            self.level[i] += step;
            if fresh { continue; }
            if self.now.len() <= i { self.now.resize(i + 1, 0.0); }
            self.now[i] += step * scale;
        }
    }
    pub fn stock<'a>(&mut self, list: impl IntoIterator<Item = (&'a str, f64)>, leaving: f64) {
        for (key, v) in list {
            let i = self.at(key, None);
            if self.level.len() <= i { self.level.resize(i + 1, 0.0); }
            let step = v - self.level[i] * leaving;
            if !step.is_finite() { continue; }
            self.level[i] += step;
            if self.now.len() <= i { self.now.resize(i + 1, 0.0); }
            self.now[i] += step;
        }
    }
    pub fn close(&mut self, at: Date, value: f64, keep: usize) {
        let now = std::mem::take(&mut self.now);
        let Some(old) = self.value.replace(value) else { return };
        if !value.is_finite() || !old.is_finite() { return; }
        let mut steps: Vec<(u16, f32)> = now.iter().enumerate().filter(|x| x.1.abs() > LEAST).map(|(i, v)| (i as u16, *v as f32)).collect();
        let rest = value - old - steps.iter().map(|s| s.1 as f64).sum::<f64>();
        if rest.abs() > LEAST { let i = self.at(REST, None) as u16; match steps.iter_mut().find(|s| s.0 == i) { Some(s) => s.1 += rest as f32, None => steps.push((i, rest as f32)) } }
        self.months.push_back(Month { at, value, steps });
        while self.months.len() > keep { self.months.pop_front(); }
        if self.keys.len() > 4 * KEEP { self.shed(); }
    }
    fn shed(&mut self) {
        let used: Vec<bool> = (0..self.keys.len()).map(|i| self.keys[i].1.is_none() || self.months.iter().any(|m| m.steps.iter().any(|s| s.0 as usize == i))).collect();
        let place: Vec<u16> = used.iter().scan(0u16, |n, u| { let i = *n; *n += u16::from(*u); Some(i) }).collect();
        let mut i = 0;
        self.keys.retain(|_| { i += 1; used[i - 1] });
        let mut level = vec![0.0; self.keys.len()];
        for (i, v) in self.level.iter().enumerate().filter(|x| used[x.0]) { level[place[i] as usize] = *v; }
        if !self.level.is_empty() { self.level = level; }
        for m in &mut self.months { for s in &mut m.steps { s.0 = place[s.0 as usize]; } }
    }
    pub fn change(&self, months: usize) -> Option<Change> {
        let n = months.min(self.months.len());
        if n == 0 { return None; }
        let list: Vec<&Month> = self.months.iter().skip(self.months.len() - n).collect();
        let mut sum = vec![0.0; self.keys.len()];
        for m in &list { for (i, v) in &m.steps { sum[*i as usize] += *v as f64; } }
        let to = list[n - 1].value;
        let from = if n < self.months.len() { self.months[self.months.len() - n - 1].value } else { list[0].value - list[0].steps.iter().map(|s| s.1 as f64).sum::<f64>() };
        let mut steps: Vec<Step> = self.keys.iter().zip(&sum).filter(|x| x.1.abs() > LEAST && x.0.0 != REST).map(|((k, c), v)| Step { key: k.clone(), cause: *c, value: *v }).collect();
        let rest = to - from - steps.iter().map(|s| s.value).sum::<f64>();
        if rest.abs() > LEAST { steps.push(Step { key: REST.into(), cause: None, value: rest }); }
        steps.sort_by(|a, b| (a.key == REST).cmp(&(b.key == REST)).then(b.value.abs().total_cmp(&a.value.abs())).then(a.key.cmp(&b.key)).then(a.cause.cmp(&b.cause)));
        Some(Change { from, to, months: n, since: Some(list[0].at), steps })
    }
    pub fn course(&self, key: &str, cause: Option<CauseId>) -> Vec<(Date, f64)> {
        let Some(i) = self.keys.iter().position(|k| k.0 == key && k.1 == cause) else { return vec![] };
        self.months.iter().filter_map(|m| m.steps.iter().find(|s| s.0 as usize == i).map(|s| (m.at, s.1 as f64))).collect()
    }
    fn scale(&mut self, k: f64) {
        for v in self.now.iter_mut().chain(&mut self.level).chain(&mut self.value).chain(&mut self.said) { *v *= k; }
        for m in &mut self.months { m.value *= k; for s in &mut m.steps { s.1 = (s.1 as f64 * k) as f32; } }
    }
}

pub const SOURCES: usize = 13;
pub type Mix = [f64; SOURCES];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bill { pub energy: f64, pub goods: f64, pub carbon: f64, pub wage: f64, pub skill: f64, pub margin: f64, pub levy: f64, pub thrift: f64, pub ground: f64, pub rule: f64 }

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shelf { pub home: f64, pub inland: f64, pub share: f64, pub lift: f64, pub rule: f64, pub mark: f64, pub goal: f64, pub fade: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prices {
    pub bills: Vec<Bill>,
    pub cost: Vec<Mix>,
    pub base: Vec<Mix>,
    pub unit: Vec<[f64; 5]>,
    pub abroad: Vec<[f64; 5]>,
    pub landed: Vec<[f64; 5]>,
    pub shelf: Vec<Shelf>,
    pub goal: Vec<Mix>,
    pub price: Vec<Mix>,
    pub was: Vec<Mix>,
    pub seen: Vec<Mix>,
    pub then: Vec<Mix>,
    pub shop: Vec<[f64; 4]>,
    pub till: Vec<[f64; 4]>,
    pub year: VecDeque<Mix>,
    pub goods: VecDeque<Vec<f64>>,
    pub from: Vec<BTreeMap<u16, f64>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Rival { pub live: bool, pub views: [f64; 4], pub blame: f64, pub pulls: BTreeMap<String, f64>, pub local: Vec<f64> }
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ballot { pub party: u8, pub known: bool, pub cells: Vec<[f64; 8]>, pub sides: Vec<Rival>, pub goal: BTreeMap<String, f64>, pub share: BTreeMap<String, f64>, pub decided: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub made: [f64; 7],
    pub real: VecDeque<[f64; 7]>,
    pub uses: VecDeque<[f64; 6]>,
    pub basket: Vec<[f64; 2]>,
    pub shelf: Vec<[f64; 2]>,
    pub rises: VecDeque<[f64; 7]>,
    pub level: f64,
    pub jobs: Vec<f64>,
    pub hands: [f64; 2],
    pub pay: [f64; 8],
    pub wages: Vec<[f64; 2]>,
    pub raise: [f64; 6],
    pub office: f64,
    pub struck: BTreeMap<String, f64>,
    pub held: Option<f64>,
    pub flows: Vec<[f64; 2]>,
    pub trade: Vec<[f64; 2]>,
    pub owed: [f64; 8],
    pub scale: [f64; 3],
    pub spread: Vec<f64>,
    pub yields: Vec<f64>,
    pub coin: Vec<(String, f64)>,
    pub felt: Vec<(CauseId, f64, f64)>,
    pub groups: Vec<[f64; 2]>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Why {
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub off: bool,
    pub trails: BTreeMap<String, Trail>,
    pub book: Book,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prices: Option<Box<Prices>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ballot: Option<Box<Ballot>>,
}

const MONEY: [&str; 4] = ["balance", "debt", "fx", "wage"];

impl Why {
    pub fn on(&self) -> bool { !self.off }
    pub fn trail(&mut self, name: &str) -> &mut Trail {
        if !self.trails.contains_key(name) { self.trails.insert(name.to_string(), Trail::default()); }
        self.trails.get_mut(name).expect("a trail that was just put in")
    }
    pub fn add(&mut self, name: &str, key: &str, cause: Option<CauseId>, value: f64) { if self.on() && value != 0.0 { self.trail(name).add(key, cause, value); } }
    pub fn strike(&mut self, name: &str, key: &str, cause: Option<CauseId>, value: f64) {
        if !self.on() || value == 0.0 { return; }
        self.add(name, key, cause, value);
        *self.book.struck.entry(name.to_string()).or_default() += value;
    }
    pub fn struck(&mut self, name: &str) -> f64 { self.book.struck.remove(name).unwrap_or(0.0) }
    pub fn levels<'a>(&mut self, name: &str, list: impl IntoIterator<Item = (&'a str, f64)>) { if self.on() { self.trail(name).levels(list); } }
    pub fn follow<'a>(&mut self, name: &str, list: impl IntoIterator<Item = (&'a str, f64)>, pace: f64, scale: f64) { if self.on() { self.trail(name).follow(list, pace, scale); } }
    pub fn stock<'a>(&mut self, name: &str, list: impl IntoIterator<Item = (&'a str, f64)>, leaving: f64) { if self.on() { self.trail(name).stock(list, leaving); } }
    pub fn say(&mut self, name: &str, value: f64) { if self.on() { self.trail(name).said = Some(value); } }
    pub fn told(&self, name: &str) -> f64 { self.trails.get(name).map_or(0.0, |t| t.now.iter().sum()) }
    pub fn change(&self, name: &str, months: usize) -> Option<Change> { self.trails.get(name)?.change(months) }
    pub fn reform(&mut self, k: f64) {
        for (name, t) in &mut self.trails { if MONEY.contains(&name.split(':').next().unwrap_or(name)) || name.starts_with("good.") { t.scale(1.0 / k); } }
        let b = &mut self.book;
        b.level /= k;
        for v in b.basket.iter_mut().chain(&mut b.shelf) { v[1] /= k; }
        for v in b.rises.iter_mut().flatten() { *v /= k; }
        for v in b.pay.iter_mut().chain(b.wages.iter_mut().map(|w| &mut w[1])).chain(b.trade.iter_mut().flatten()).chain(b.flows.iter_mut().flatten()).chain(&mut b.owed) { *v /= k; }
        for i in [0, 2] { b.scale[i] /= k; }
        let Some(p) = &mut self.prices else { return };
        for v in p.goal.iter_mut().chain(&mut p.price).chain(&mut p.was).chain(&mut p.seen).chain(&mut p.then).flatten().chain(p.abroad.iter_mut().chain(&mut p.landed).flatten()) { *v /= k; }
        for v in p.unit.iter_mut() { for i in 1..5 { v[i] /= k; } }
        for s in &mut p.shelf { for v in [&mut s.home, &mut s.inland, &mut s.goal] { *v /= k; } }
        for v in p.year.iter_mut().flatten().chain(p.goods.iter_mut().flatten()) { *v /= k; }
        for s in p.shop.iter_mut().chain(&mut p.till) { s[2] /= k; s[3] /= k; }
        for b in &mut p.bills { for v in [&mut b.energy, &mut b.goods, &mut b.carbon] { *v /= k; } }
    }
}

pub fn figure(c: &Country, name: &str) -> Option<f64> {
    let (m, p) = (&c.econ.m, &c.politics);
    let y = m.gdp.max(1e-9);
    Some(match name.split(':').next().unwrap_or(name) {
        "growth" => m.growth, "inflation" => m.inflation, "unemployment" => m.unemployment,
        "balance" => m.revenue - m.spending, "balance_gdp" => (m.revenue - m.spending) / y,
        "debt" => m.debt, "debt_gdp" => m.debt / y, "bond_yield" => m.bond_yield, "policy_rate" => m.policy_rate,
        "approval" => p.approval, "stability" => p.stability, "fx" => m.fx, "wage" => m.wage, "trade.balance" => (m.exports - m.imports) / m.fx.max(1e-12),
        "crime" => c.society.crime, "education" => c.society.education, "investment" => c.econ.x.wish, "crime_toll" => c.econ.x.toll[0] + c.econ.x.toll[1], "home.price" => { let (v, n) = c.regions.iter().filter(|r| r.econ.home.count > 0.0).fold((0.0, 1e-12), |a, r| { let h = &r.econ.home; (a.0 + h.count * h.price * h.base, a.1 + h.count) }); v / n } "prison_cost" => c.society.prisons.due / y,
        "trust" => c.society.trust, "births_per_woman" => c.society.folk.period, "net_migration" => c.society.migration, "business" => m.business_confidence, "productivity" => c.econ.x.tfp_trend, "capital_inflow" => c.econ.x.capital_in / m.fx.max(1e-12) * 12.0,
        "prisoners" => c.society.prisons.total(),
        "polls" => p.parties.get(*p.government.coalition.first()? as usize)?.polls,
        _ => return None,
    })
}

pub fn close(c: &mut Country, at: Date) {
    if c.why.off { return; }
    let keep = if c.human() { KEEP } else { YEAR };
    if c.why.ballot.as_ref().is_some_and(|b| c.politics.government.coalition.first() != Some(&b.party)) { c.why.ballot = None; c.why.trails.remove("polls"); }
    let mut trails = std::mem::take(&mut c.why.trails);
    for (name, t) in &mut trails {
        if let Some(v) = figure(c, name).or_else(|| t.said.take()) { t.close(at, v, keep); }
    }
    c.why.trails = trails;
}

pub fn mean(a: f64, b: f64) -> f64 {
    if a <= 0.0 || b <= 0.0 { return 0.0; }
    let k = (b / a).ln();
    if k.abs() < 1e-9 { 0.5 * (a + b) } else { (b - a) / k }
}

use super::*;
use crate::{data::*, ids::*};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const LIFE_AGES: usize = 22;
pub const COHORTS: usize = 102;
pub type LifeAges = [f64; LIFE_AGES];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kin { pub from: CountryId, pub people: f64, pub yearly: f64, pub first: f64, pub came: f64, pub back: f64 }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Folk {
    pub year: i32,
    pub men: Vec<f64>,
    pub women: Vec<f64>,
    pub schooled: Vec<f64>,
    pub missed: Vec<f64>,
    pub dying: [Vec<f64>; 2],
    pub best: [Vec<f64>; 2],
    pub now: [Vec<f64>; 2],
    pub curve: [f64; 7],
    pub sons: f64,
    pub children: f64,
    pub period: f64,
    pub girls: f64,
    pub girls0: f64,
    pub planned: f64,
    pub late: f64,
    pub learnt: f64,
    pub taught: f64,
    pub family: f64,
    pub start: BTreeMap<String, f64>,
    pub why: BTreeMap<String, f64>,
    pub kin: Vec<Kin>,
    pub came: f64,
    pub left: f64,
    pub fallen: Vec<f64>,
    #[serde(default)]
    pub door: Door,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Door { pub ready: bool, pub used: f64, pub working: f64, pub short: f64, pub missing: f64, pub case: f64, #[serde(default)] pub worry: f64 }

impl Folk {
    pub fn passed(&self, now: Date) -> f64 { if self.year != 0 && now.year() > self.year { 1.0 } else { (now.month() - 1) as f64 / 12.0 } }
    pub fn at(&self, k: &str) -> f64 { self.start.get(k).copied().unwrap_or(0.0) }
    pub fn ready(&self) -> bool { self.men.len() == COHORTS && self.women.len() == COHORTS }
    pub fn part(k: usize, passed: f64) -> [(usize, f64); 2] {
        let top = AGE_BANDS - 1;
        if k == 0 { return [(0, 1.0), (0, 0.0)]; }
        let (low, high) = (((k - 1) / 5).min(top), (k / 5).min(top));
        [(low, 1.0 - passed), (high, passed)]
    }
    pub fn age(k: usize, passed: f64) -> [(usize, f64); 2] {
        let of = |a: usize| match a { 0 => 0, 1..=4 => 1, _ => (a / 5 + 1).min(LIFE_AGES - 1) };
        if k == 0 { [(0, 1.0), (0, 0.0)] } else { [(of(k - 1), 1.0 - passed), (of(k), passed)] }
    }
    pub fn bands(&self, passed: f64) -> [[f64; 2]; AGE_BANDS] {
        let mut out = [[0.0; 2]; AGE_BANDS];
        for k in 0..self.men.len() { for (b, x) in Self::part(k, passed) { out[b][0] += self.men[k] * x; out[b][1] += self.women[k] * x; } }
        out
    }
    pub fn fighters(&self) -> f64 { self.aged(18, 35, 0.5)[0] / self.total().max(1e-9) }
    pub fn ranks(&self) -> f64 { let was = self.at("fighters"); if self.ready() && was > 1e-6 { (self.fighters() / was).clamp(0.2, 4.0) } else { 1.0 } }
    pub fn total(&self) -> f64 { self.men.iter().chain(&self.women).sum() }
    pub fn aged(&self, lo: usize, hi: usize, passed: f64) -> [f64; 2] {
        let mut out = [0.0; 2];
        for k in 0..self.men.len() {
            let (from, to) = if k == 0 { (0.0, passed.max(1e-9)) } else { (k as f64 - 1.0 + passed, k as f64 + passed) };
            let share = ((to.min(hi as f64) - from.max(lo as f64)) / (to - from)).clamp(0.0, 1.0);
            out[0] += self.men[k] * share;
            out[1] += self.women[k] * share;
        }
        out
    }
    pub fn median(&self, passed: f64) -> f64 {
        let half = self.total() / 2.0;
        let mut sum = 0.0;
        for k in 0..self.men.len() {
            let n = self.men[k] + self.women[k];
            if n > 0.0 && sum + n >= half { return (if k == 0 { 0.0 } else { k as f64 - 1.0 + passed } + (half - sum) / n).max(0.0); }
            sum += n;
        }
        0.0
    }
    pub fn agree(&mut self, real: &[f64; AGE_BANDS], passed: f64) {
        let mine = self.bands(passed);
        let k: [f64; AGE_BANDS] = std::array::from_fn(|b| { let n = mine[b][0] + mine[b][1]; if n > 1e-12 { real[b] / n } else { 1.0 } });
        for i in 0..self.men.len() {
            let by = Self::part(i, passed).iter().map(|(b, x)| k[*b] * x).sum::<f64>();
            self.men[i] *= by;
            self.women[i] *= by;
        }
    }
    pub fn turn(&mut self) {
        for v in [&mut self.men, &mut self.women] {
            let last = v.pop().unwrap_or(0.0);
            if let Some(x) = v.last_mut() { *x += last; }
            v.insert(0, 0.0);
        }
        self.schooled.pop();
        self.schooled.insert(0, 0.0);
        if self.missed.pop().is_some() { self.missed.insert(0, 0.0); }
    }
    pub fn lose_men(&mut self, passed: f64, dead: &[f64], women: f64) {
        if !self.ready() || dead.is_empty() { return; }
        let mine = self.bands(passed);
        let cut = |sex: usize, part: f64| -> [f64; AGE_BANDS] { std::array::from_fn(|b| (dead.get(b).copied().unwrap_or(0.0) * part / mine[b][sex].max(1e-12)).min(0.9)) };
        let (m, w) = (cut(0, 1.0 - women), cut(1, women));
        for k in 0..self.men.len() {
            let of = |v: &[f64; AGE_BANDS]| Self::part(k, passed).iter().map(|(b, x)| v[*b] * x).sum::<f64>();
            self.men[k] *= 1.0 - of(&m);
            self.women[k] *= 1.0 - of(&w);
        }
    }
}

pub fn life_table(m: &LifeAges) -> f64 {
    let (mut alive, mut years) = (1.0, 0.0);
    for (i, x) in m[..LIFE_AGES - 1].iter().enumerate() {
        let width = match i { 0 => 1.0, 1 => 4.0, _ => 5.0 };
        let left = (-width * x).exp();
        years += alive * if *x > 1e-9 { (1.0 - left) / x } else { width };
        alive *= left;
    }
    years + alive / m[LIFE_AGES - 1].max(0.02)
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct FolkRules {
    pub pace: Vec<f64>, pub spread: Vec<f64>, pub reach: f64, pub field: f64, pub finds: f64, pub habits: f64, pub fade: Vec<f64>, pub richer: f64,
    pub wish: [f64; 5], pub wish_faith: f64, pub floor: f64, pub least: f64, pub rearing: [f64; 4], pub planned_full: f64, pub planned_pace: f64, pub planned_care: f64, pub planned_abortion: f64,
    pub girls: [f64; 2], pub girls_money: f64, pub girls_equal: f64, pub girls_years: f64, pub girls_top: f64, pub later: Vec<[f64; 2]>, pub latest: f64, pub late_room: f64,
    pub cash_child: f64, pub family_lasting: f64, pub family_early: f64, pub family_memory: f64, pub homes: f64, pub slump: f64, pub slump_chosen: [f64; 2], pub mood: f64, pub uprooted: f64, pub hunger: f64, pub birth_bound: [f64; 2], pub son_bound: [f64; 2], pub youth_crime: f64, pub fallen_women: f64,
    pub kin_new: f64, pub kin_home: f64, pub kin_dead: f64, pub kin_years: f64, pub kin_own: f64, pub kin_crowd: f64, pub kin_least: f64, pub guests: BTreeMap<String, f64>, pub kin_bound: [f64; 2], pub kin_pull: f64,
    pub faith_leave: f64, pub worry: [f64; 3], pub worry_most: f64, pub worry_memory: f64, pub hands: f64, pub hands_ages: [usize; 2], pub hands_memory: [f64; 2], pub hands_owners: [f64; 2], pub hands_least: f64, pub hands_step: f64, pub hands_dislike: f64, pub wage_there: f64, pub wage_here: f64, pub wage_afford: [f64; 2], pub jobs_there: f64, pub jobs_here: f64, pub door: [f64; 2], pub guard: [f64; 2], pub change_bound: [f64; 2], pub leave_most: f64, pub flee_hunger: f64, pub flee_near: f64, pub movers: Vec<f64>, pub returners: Vec<f64>,
}
pub fn folk_rules(d: &GameData) -> &'static FolkRules {
    d.table(|d| {
        let mut v = d.extra("society/people_rules.json").expect("data/society/people_rules.json is missing");
        if let Some(o) = v.as_object_mut() { o.remove("sources"); }
        serde_json::from_value(v).expect("data/society/people_rules.json does not hold every rule of the population")
    })
}

#[derive(Clone, Debug, Deserialize)]
pub struct FolkStart(pub Vec<f64>, pub Vec<f64>, pub Vec<f64>, pub Vec<f64>, pub Vec<f64>, pub f64, pub Vec<f64>, pub f64, pub f64);
pub struct FolkBook { pub best: BTreeMap<i32, [Vec<f64>; 2]>, pub starts: BTreeMap<i32, BTreeMap<String, FolkStart>>, pub kin: BTreeMap<i32, BTreeMap<String, BTreeMap<String, [f64; 2]>>> }
pub fn folk_book(d: &GameData) -> &'static FolkBook {
    d.table(|d| {
        let v = d.extra("society/people.json").expect("data/society/people.json is missing");
        let k = d.extra("society/kin.json").expect("data/society/kin.json is missing");
        let read = |x: &serde_json::Value| serde_json::from_value(x.clone());
        FolkBook { best: serde_json::from_value(v["best"].clone()).expect("data/society/people.json: best"), starts: serde_json::from_value(v["starts"].clone()).expect("data/society/people.json: starts"), kin: read(&k["starts"]).map(|x: BTreeMap<i32, _>| x).expect("data/society/kin.json: starts") }
    })
}
impl FolkBook {
    pub fn near(&self, year: i32) -> i32 { self.starts.keys().copied().min_by_key(|y| ((y - year).abs(), -y)).unwrap_or(year) }
    pub fn of(&self, iso: &str, year: i32) -> Option<&FolkStart> { self.starts.get(&self.near(year))?.get(iso) }
}
impl FolkStart {
    pub fn single(&self, sex: usize) -> Vec<f64> {
        let v = if sex == 0 { &self.0 } else { &self.1 };
        let at = |i: isize| v.get(i.max(0) as usize).copied().unwrap_or(0.0);
        let mut out = vec![];
        for i in 0..20isize {
            let n = at(i);
            let lean = if n > 0.0 { ((at(i + 1) - if i == 0 { 2.0 * n - at(1) } else { at(i - 1) }) / (10.0 * n)).clamp(-0.18, 0.18) } else { 0.0 };
            out.extend((0..5).map(|a| n / 5.0 * (1.0 + lean * (a as f64 - 2.0))));
        }
        out.push(at(20));
        out
    }
    pub fn bands(&self) -> [f64; AGE_BANDS] { std::array::from_fn(|b| if b < AGE_BANDS - 1 { self.0[b] + self.1[b] } else { self.0[b..].iter().chain(&self.1[b..]).sum() }) }
}

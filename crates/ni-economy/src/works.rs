use crate::{calib, stat::Stat};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const LINES: [&str; 4] = ["infrastructure", "education", "health", "housing"];

#[derive(Debug, serde::Deserialize)]
pub struct Rules { pub lines: BTreeMap<String, String>, pub research: BTreeMap<String, f64> }

pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| crate::tables::read(d, "works")) }

pub fn line(d: &GameData, kind: ProjectKind) -> Option<usize> { let l = rules(d).lines.get(crate::act::kind_id(kind))?; LINES.iter().position(|x| x == l) }

pub struct Keep { pub lines: [f64; 4], pub research: f64, pub gear: f64, pub rest: f64, pub study: f64 }

fn left(all: f64, taken: f64) -> f64 { if all > 0.0 { (1.0 - taken / all).clamp(0.0, 1.0) } else { 1.0 } }

pub fn free(st: &Stat, d: &GameData, c: &Country) -> [f64; 4] {
    let p = |k: usize| c.policies[k];
    [p(st.p.spend_infrastructure) * (1.0 - p(d.policy("upkeep_share").i()).clamp(0.0, 1.0)), p(d.policy("spend_education").i()) * calib::SITES, p(d.policy("spend_health").i()) * calib::SITES, p(st.p.spend_housing)]
}

pub fn share(st: &Stat, d: &GameData, c: &mut Country, basket: &crate::army::Basket, wages: f64) -> Keep {
    let r = rules(d);
    let free = free(st, d, c);
    let research = c.policies[d.policy("spend_research").i()] * wages;
    let projects = research * r.research.get(&c.iso3).unwrap_or(&r.research["*"]);
    let sum = |v: &[(usize, f64)], f: &dyn Fn(usize) -> bool| v.iter().filter(|x| f(x.0)).map(|x| x.1).sum::<f64>();
    let sites = st.id.construction;
    let gear = sum(&basket.build, &|g| g != sites);
    let study = sum(&basket.keep, &|g| g == st.id.research) * wages;
    let rest = sum(&basket.keep, &|g| g != st.id.research) + sum(&basket.build, &|g| g == sites);
    let spare = crate::arms::spare(d, c);
    let n = &mut c.econ.x.named;
    n.taken = std::array::from_fn(|k| n.works[k].min(free[k]));
    n.room = std::array::from_fn(|k| free[k] - n.taken[k]);
    n.projects = [projects - n.science.min(projects), study - n.weapons.min(study)];
    let arms = n.arms.min(spare.max(gear).min(gear + rest));
    let site = |k: usize| left(free[k], n.taken[k]);
    let whole = c.policies[st.p.spend_infrastructure];
    Keep { lines: [left(whole, n.taken[0]), site(1), site(2), site(3)], research: left(research, n.science.min(projects)), gear: left(gear, arms.min(gear)), rest: left(rest, (arms - gear).max(0.0)), study: left(study, n.weapons.min(study)) }
}

impl Keep {
    pub fn of(&self, st: &Stat, basket: &crate::army::Basket, key: &str, g: usize) -> f64 {
        match key {
            "infrastructure" => self.lines[0],
            "education" if g == st.id.construction => self.lines[1],
            "health" if g == st.id.construction => self.lines[2],
            "housing" => self.lines[3],
            "research" => self.research,
            "military" if g == st.id.research => self.study,
            "military" if g != st.id.construction && basket.build.iter().any(|x| x.0 == g) => self.gear,
            "military" => self.rest,
            _ => 1.0,
        }
    }
}

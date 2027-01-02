use crate::{firms::Env, stat::*};
use ni_core::prelude::*;

const KEYS: [&str; 6] = ["energy.efficiency", "energy.nuclear", "energy.renewable", "agri.yield", "transport.cost", "energy.emissions"];
#[derive(Clone, Copy)]
pub enum Gain { Thrift, Atom, Green, Yield, Haul, Clean }

pub fn gain(x: &EconX, k: Gain) -> f64 { x.adopt.get(k as usize).copied().unwrap_or(1.0) }
pub fn boost(st: &Stat, x: &EconX, i: usize) -> f64 {
    if st.sec[i] == Sec::Agr { gain(x, Gain::Yield) } else if i == st.id.power[2] { gain(x, Gain::Atom).sqrt() } else if i == st.id.power[3] { gain(x, Gain::Green).sqrt() } else { 1.0 }
}
pub fn adopt(c: &mut Country) {
    let to: [f64; 6] = std::array::from_fn(|k| c.tech.effect(KEYS[k]) * if k == 1 { c.tech.effect("energy.fusion") } else { 1.0 });
    let x = &mut c.econ.x;
    if x.adopt.len() != 6 { x.adopt = vec![1.0; 6]; }
    for (v, t) in x.adopt.iter_mut().zip(to) { *v += (t.clamp(0.3, 4.0) - *v) * 0.03; }
}

pub fn learned(c: &Country) -> f64 {
    const CIVIL: [&str; 8] = ["energy", "materials", "machinery", "electronics", "computing", "biotech", "agriculture", "transport"];
    CIVIL.iter().map(|f| c.tech.year(f)).sum::<f64>() / 8.0
}
pub fn frontier(d: &GameData, w: &World) -> (f64, f64) {
    let level = |c: &Country| if c.econ.x.chase.known { c.econ.x.chase.level } else { d.countries[c.id.i()].ind("gdp_pc_ppp") };
    let big = || w.countries.iter().filter(|c| c.population() > 25_000.0);
    (big().map(level).fold(1.0, f64::max), big().map(learned).fold(0.0, f64::max))
}

fn trade_share(c: &Country) -> f64 { (c.econ.m.exports + c.econ.m.imports) / c.econ.m.gdp.max(1e-9) }
fn invest_share(c: &Country) -> f64 { let v = &c.econ.x.final_year; v.iter().map(|q| q[2]).sum::<f64>() / v.len().max(1) as f64 * 12.0 / c.econ.m.gdp.max(1e-9) }
fn farm_share(st: &Stat, c: &Country) -> f64 { let (mut a, mut b) = (0.0, 1e-9); for r in &c.regions { let v = r.econ.own.people; a += v[0]; b += v[0] + v[1]; } for p in &c.econ.plants { if st.sec[p.industry.i()] == Sec::Agr { a += p.workers; } b += p.workers; } a / b }
fn ruin(c: &Country) -> f64 {
    let all = c.population().max(1e-9);
    c.regions.iter().map(|r| r.pop.total() * if r.occupied_by.is_some() { 1.0 } else { (r.damage - r.econ.damage0).max(0.0) }).sum::<f64>() / all
}

pub fn potential(st: &Stat, d: &GameData, c: &mut Country, env: &Env) -> f64 {
    let def = &d.countries[c.id.i()];
    let (invest, trade, farm, school, skill) = (invest_share(c), trade_share(c), farm_share(st, c), c.society.education, learned(c));
    let pc = c.econ.m.gdp_real / c.population().max(1e-9);
    let (wide, stable, access, hurt) = ((c.policies[st.p.foreign_ownership] - crate::laws::read(st, d, c, env.date).wary).max(0.0), c.politics.stability, c.econ.x.access.max(0.0), ruin(c));
    let order = c.order(d, def.ind("reg_quality"));
    let rules = (c.able() + order + def.ind("stability") + c.fair()) / 4.0;
    let k = &mut c.econ.x.chase;
    if !k.known {
        *k = Chase { under: k.under, worth: k.worth, known: true, level0: def.ind("gdp_pc_ppp").max(100.0), real0: pc.max(1e-9), invest0: invest.max(0.01), farm0: farm.max(1e-4), school0: school, lag0: (env.edge - skill).max(0.5), trade0: trade.max(0.01), stable0: stable, wide0: wide, ..Default::default() };
    }
    k.level = k.level0 * (pc / k.real0).clamp(0.05, 50.0);
    k.gap = (env.frontier / k.level).ln().clamp(0.0, 3.5);
    let lag = ((env.edge - skill).max(0.0) / k.lag0).clamp(0.3, 1.5);
    let far = 1.6 * (k.gap - 0.3).max(0.0).powf(0.6) * (0.75 + 0.25 * lag);
    let inv = def.ind("invest") * (invest / k.invest0).clamp(0.4, 1.35);
    let open = (def.ind("exports_gdp") + def.ind("imports_gdp")) * (trade / k.trade0).clamp(0.2, 2.5);
    let reach = (open * (def.ind("population") / 5e7).max(1e-4).powf(0.17) * (1.0 + 0.5 * (wide - k.wide0)) * (1.0 - 2.0 * access).max(0.0)).min(1.2);
    let able = (def.ind("secondary") + 0.6 * (school - k.school0)).clamp(0.0, 1.0);
    let inst = (rules + 0.5 * (stable - k.stable0)).clamp(0.0, 1.0);
    let farms = (def.ind("emp_agr") * (farm / k.farm0)).min(0.5);
    k.parts = [far * 0.0015, far * 0.075 * if inv < 0.22 { 0.35 * (inv - 0.22) } else { (inv - 0.22).min(0.12) + 0.4 * (inv - 0.34).max(0.0) }, far * 0.0055 * reach, far * 0.0055 * able, far * 0.008 * (inst - 0.35).max(-0.1), far * 0.005 * farms];
    let sum: f64 = k.parts.iter().sum();
    let gate = ((0.5 * inst + 0.5 * order) / 0.42).clamp(0.12, 1.05).powf(1.5);
    k.catchup = if sum > 0.0 { sum * gate * (1.0 - 2.0 * hurt).max(0.0) } else { sum };
    let plain = rules.clamp(0.0, 1.0);
    let still = ((0.5 * plain + 0.5 * order) / 0.42).clamp(0.12, 1.05).powf(1.5) * (1.0 - 2.0 * hurt).max(0.0);
    let without = (sum - k.parts[4] + far * 0.008 * (plain - 0.35).max(-0.1)) * if sum > 0.0 { still } else { 1.0 };
    let taught = far * 0.0055 * (able - def.ind("secondary").clamp(0.0, 1.0)) * still;
    let (built, opened) = (k.parts[1] * still, k.parts[2] * still);
    k.due = [without - built - opened - taught, built, opened, taught, k.catchup - without];
    0.0105 + k.catchup
}

pub fn undervalued(d: &GameData, w: &mut World) {
    let line: Vec<(f64, f64, f64)> = d.countries.iter().filter(|c| c.ind("population") > 3e6 && c.ind("gdp_pc_ppp") > 0.0 && c.ind("gdp_musd") > 0.0).map(|c| (c.ind("gdp_pc_ppp").ln(), cheap(c), c.ind("population").sqrt())).collect();
    let all: f64 = line.iter().map(|p| p.2).sum::<f64>().max(1e-9);
    let (x, y) = line.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0 * p.2 / all, a.1 + p.1 * p.2 / all));
    let (up, down) = line.iter().fold((0.0, 1e-9), |a, p| (a.0 + p.2 * (p.0 - x) * (p.1 - y), a.1 + p.2 * (p.0 - x).powi(2)));
    for c in &mut w.countries {
        let q = &d.countries[c.id.i()];
        if q.ind("gdp_pc_ppp") <= 0.0 || q.ind("gdp_musd") <= 0.0 { continue; }
        c.econ.x.chase.under = (y + up / down * (q.ind("gdp_pc_ppp").ln() - x) - cheap(q) - 0.3).clamp(0.0, 0.6);
    }
}
fn cheap(c: &CountryDef) -> f64 { (c.ind("gdp_musd") * 1e6 / (c.ind("gdp_pc_ppp") * c.ind("population")).max(1.0)).max(1e-6).ln() }
pub fn revalue(c: &mut Country, world: f64) {
    let x = &mut c.econ.x;
    let level = (c.econ.m.cpi / x.ext_value.max(1e-12)).ln() - world;
    x.chase.worth += (level.clamp(0.0, x.chase.under) - x.chase.worth) * 0.25;
}

pub fn epoch(d: &GameData, st: &Stat, x: &mut EconX) {
    let Some(v) = d.extra("economy/epochs.json") else { return };
    let list = &v[d.start.to_string()];
    if !list.is_object() { return; }
    x.legacy = (0..st.ni).map(|i| list[&d.industries[i].id].as_f64().unwrap_or(1.0).clamp(0.2, 4.0)).collect();
    x.ground = vec![1.0; st.ni];
}
pub fn ground(x: &EconX, i: usize) -> f64 { x.ground.get(i).copied().unwrap_or(1.0) }
fn gap(x: &EconX, i: usize) -> f64 { match (x.legacy.get(i), x.ground.get(i)) { (Some(l), Some(g)) if *l != 1.0 => -(l * g).ln().clamp(-1.5, 1.5), _ => 0.0 } }
pub fn wells(x: &EconX, i: usize) -> f64 { -0.045 * gap(x, i) }
pub fn deplete(x: &mut EconX) { for i in 0..x.ground.len() { x.ground[i] *= (gap(x, i) / 48.0).exp(); } }

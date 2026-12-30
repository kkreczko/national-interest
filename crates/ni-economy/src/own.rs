use crate::{calib::Solved, growth::{self, Gain}, stat::*};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const FARM: usize = 0;
pub const TRADE: usize = 1;
pub const WHO: [usize; 2] = [1, 2];

#[derive(serde::Deserialize)]
struct Farm { industries: Vec<String>, output: f64, labour: f64, clear: f64, inputs: f64, most: f64, progress: f64 }
#[derive(serde::Deserialize)]
struct Trade { mix: BTreeMap<String, f64>, output: f64, most: f64, stretch: f64, switch: f64, crowd: f64, progress: f64 }
#[derive(serde::Deserialize)]
struct Choice { response: f64, pace: f64, family: f64, school: [f64; 3], leave: f64, look: f64, found: f64 }
#[derive(serde::Deserialize)]
struct Table { engel: f64, swap: f64, least: f64 }
#[derive(serde::Deserialize)]
struct Book { farm: Farm, trade: Trade, choice: Choice, drawn: f64, table: Table, starts: BTreeMap<String, BTreeMap<String, [f64; 3]>> }

pub struct Rule { pub fields: Vec<usize>, pub crafts: Vec<(usize, f64)>, book: Book }

pub fn rule(d: &GameData) -> &'static Rule {
    d.table(|d| {
        let book: Book = crate::tables::read(d, "own_work");
        Rule { fields: book.farm.industries.iter().map(|k| d.industry(k).i()).collect(), crafts: book.trade.mix.iter().map(|(k, v)| (d.industry(k).i(), *v)).collect(), book }
    })
}

pub struct Start { pub farm: f64, pub trade: f64, pub loose: f64, pub part: Vec<f64>, pub unit: Vec<f64> }

pub fn start(st: &Stat, d: &GameData, iso: &str, s: &Solved, shares: [f64; 3], jobs: f64) -> Start {
    let r = rule(d);
    let b = &r.book;
    let [agr, ind, srv] = shares;
    let [farm, trade, loose] = b.starts.get(&d.start.to_string()).and_then(|t| t.get(iso)).copied().unwrap_or([0.0, 0.0, 0.05]);
    let (farm, trade) = (farm.min(0.98 * agr), trade.min(0.85 * (ind + srv)));
    let mut part = vec![0.0; st.ni];
    let mut unit = vec![0.0; st.ni];
    let a = farm / agr.max(1e-9);
    let share = (b.farm.output * a / (b.farm.output * a + 1.0 - a)).min(b.farm.most);
    if farm * jobs > 1e-9 { for i in &r.fields { part[*i] = share; unit[*i] = s.x[*i] * share / WEEKS_PER_YEAR / (farm * jobs); } }
    let worth = |i: usize| 1.0 - d.industries[i].inputs.iter().map(|v| v.1).sum::<f64>();
    let formal: f64 = (0..st.ni).filter(|i| !matches!(st.sec[*i], Sec::Agr | Sec::Illegal)).map(|i| s.x[i] * worth(i)).sum();
    let goal = b.trade.output * trade / (b.trade.output * trade + ind + srv - trade).max(1e-9) * formal;
    let mut left = goal;
    let mut open: Vec<(usize, f64)> = r.crafts.iter().copied().filter(|v| s.x[v.0] > 1e-9).collect();
    while left > 1e-9 * goal && !open.is_empty() {
        let all: f64 = open.iter().map(|v| v.1).sum::<f64>().max(1e-12);
        let spread = left;
        open.retain(|(i, w)| {
            let room = (b.trade.most - part[*i]) * s.x[*i] * worth(*i);
            let take = (spread * w / all).min(room);
            part[*i] += take / s.x[*i] / worth(*i);
            left -= take;
            take < room
        });
    }
    if trade * jobs > 1e-9 { for (i, _) in &r.crafts { unit[*i] = s.x[*i] * part[*i] / WEEKS_PER_YEAR / (trade * jobs); } }
    Start { farm: farm * jobs, trade: trade * jobs, loose, part, unit }
}

pub fn settle_people(st: &Stat, d: &GameData, c: &mut Country, farm: f64, trade: f64) {
    let Country { regions, econ, .. } = c;
    let (mut land, mut town) = (vec![0.0; regions.len()], vec![0.0; regions.len()]);
    for p in &econ.plants { let w = p.capacity * d.industries[p.industry.i()].labor; match st.sec[p.industry.i()] { Sec::Agr => land[p.region as usize] += w, Sec::Illegal => {} _ => town[p.region as usize] += w } }
    let (all_land, all_town) = (land.iter().sum::<f64>(), town.iter().sum::<f64>());
    let heads: f64 = regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.total()).sum::<f64>().max(1e-9);
    for (n, r) in regions.iter_mut().enumerate() {
        if r.occupied_by.is_some() { r.econ.own.land = farm * r.pop.total() / heads; continue; }
        let even = r.pop.total() / heads;
        r.econ.own.people = [farm * if all_land > 0.0 { land[n] / all_land } else { even }, trade * if all_town > 0.0 { town[n] / all_town } else { even }];
        r.econ.own.land = r.econ.own.people[FARM];
    }
}

pub struct Work { pub made: Vec<f64>, pub out: Vec<f64> }

fn scaled(r: &Region, i: usize) -> f64 { r.econ.own.scaled.get(&(i as u16)).copied().unwrap_or(1.0) }
fn whole(r: &Region) -> f64 { if r.occupied_by.is_some() || r.econ.eff <= 0.0 { 0.0 } else { (1.0 - 0.8 * r.damage) / (1.0 - 0.8 * r.econ.damage0) * (1.0 - r.econ.cut) } }

pub fn plan(st: &Stat, d: &GameData, x: &EconX, regions: &[Region], need: &[f64], cap: &[f64], open: &[f64], crop: &dyn Fn(usize, usize) -> f64, frozen: bool) -> Work {
    let r = rule(d);
    let b = &r.book;
    let ni = st.ni;
    let mut made = vec![0.0; regions.len() * ni];
    let mut out = vec![0.0; st.ng];
    if x.own.unit.len() != ni { return Work { made, out }; }
    let [fields, skill] = [b.farm.progress, b.trade.progress].map(|k| x.tfp_index.max(if x.tfp_index <= 0.0 { 1.0 } else { 0.0 }).powf(k));
    let sold: Vec<f64> = if frozen || x.own.room.len() != st.ng { vec![] } else {
        (0..st.ng).map(|g| {
            let out = x.own.out.get(g).copied().unwrap_or(0.0);
            if x.own.room[g] <= 1e-9 || out <= 1e-12 { return 1.0; }
            let kept = (regions.iter().map(|q| q.econ.own.eaten.get(g).copied().unwrap_or(0.0)).sum::<f64>() / out).clamp(0.0, 1.0);
            kept + (1.0 - kept) * (x.load[g].min(1.0) / x.own.room[g].min(1.0)).clamp(0.2, 1.0)
        }).collect()
    };
    let sale = |i: usize| {
        if sold.is_empty() { return 1.0; }
        let (a, b) = d.industries[i].outputs.iter().enumerate().fold((0.0, 0.0), |a, (o, (g, _))| (a.0 + x.mix[i][o] * sold[g.i()], a.1 + x.mix[i][o]));
        if b > 0.0 { a / b } else { 1.0 }
    };
    let feed = |i: usize| x.own.feed.get(i).copied().unwrap_or(1.0);
    for (n, reg) in regions.iter().enumerate() {
        let o = &reg.econ.own;
        if o.people[FARM] <= 1e-12 || o.land <= 1e-12 { continue; }
        let hands = o.land * (o.people[FARM] * (1.0 - x.own.away) / o.land).powf(b.farm.labour);
        for i in &r.fields { made[n * ni + i] = x.own.unit[*i] * hands * whole(reg) * scaled(reg, *i) * if frozen { 1.0 } else { fields * growth::gain(x, Gain::Yield) * feed(*i) * crop(n, *i) * sale(*i) }; }
    }
    let grown = |g: usize| match x.own.market.get(g) { Some(v) if *v > 1e-12 => need[g].max(0.0) / v, _ => 1.0 };
    let sellers: Vec<f64> = regions.iter().map(|q| q.econ.own.people[TRADE] * whole(q)).collect();
    let all: f64 = sellers.iter().sum();
    if all > 1e-12 {
        for (i, _) in &r.crafts {
            let able: Vec<f64> = sellers.iter().zip(regions).map(|(s, q)| s * scaled(q, *i)).collect();
            let fit: f64 = able.iter().sum();
            let usual = x.own.unit[*i] * fit;
            if usual <= 0.0 { continue; }
            let y = if frozen { usual } else {
                let g = d.industries[*i].outputs[0].0.i();
                let pull = x.own.weight.get(*i).copied().unwrap_or(1.0) * usual * (all / x.own.sellers.max(1e-12)).powf(b.trade.crowd - 1.0) * grown(g) * (b.trade.switch * x.own.edge.clamp(-0.5, 0.5)).exp();
                let ready = usual * skill * b.trade.stretch * open[*i] * feed(*i);
                (need[g].max(0.0) * pull / (pull + cap[g]).max(1e-12)).min(ready)
            };
            for (n, q) in able.iter().enumerate() { made[n * ni + i] = y * q / fit; }
        }
    }
    for n in 0..regions.len() { for i in r.fields.iter().chain(r.crafts.iter().map(|v| &v.0)) { let y = made[n * ni + i]; if y > 0.0 { for (o, (g, _)) in d.industries[*i].outputs.iter().enumerate() { out[g.i()] += y * x.mix[*i][o]; } } } }
    Work { made, out }
}

pub fn list(d: &GameData) -> impl Iterator<Item = (usize, usize)> { let r = rule(d); r.fields.iter().map(|i| (FARM, *i)).chain(r.crafts.iter().map(|v| (TRADE, v.0))) }
pub fn inputs(d: &GameData, i: usize) -> f64 { let r = rule(d); if r.fields.contains(&i) { r.book.farm.inputs } else { 1.0 } }
pub fn swap(d: &GameData) -> [f64; 2] { let t = &rule(d).book.table; [t.swap, t.least] }

pub fn hire(d: &GameData, r: &Region, wage: f64) -> [f64; 2] {
    let q = &rule(d).book.choice;
    let stay = [(r.econ.own.lean[1] - r.econ.own.lean[0]).exp(), 1.0];
    std::array::from_fn(|k| { let p = r.econ.own.pay[k]; q.look * if p > 0.0 && wage > 0.0 { 1.0 / (1.0 + stay[k] * (p / wage).powf(q.response)) } else { 1.0 } })
}

pub fn hires(d: &GameData, r: &Region, wage: f64, want: f64, jobless: f64, ready: f64) -> [f64; 3] {
    let willing = hire(d, r, wage);
    let people = r.econ.own.people;
    let weight = [jobless.max(0.0), people[0] * willing[0], people[1] * willing[1]];
    let yearly = rule(d).book.choice.found;
    let room = [ready.max(0.0), weight[1] * yearly / WEEKS_PER_YEAR, weight[2] * yearly / WEEKS_PER_YEAR];
    let mut got = [0.0; 3];
    for _ in 0..3 {
        let left = want - got.iter().sum::<f64>();
        let sum: f64 = (0..3).filter(|k| got[*k] < room[*k]).map(|k| weight[k]).sum();
        if left <= 1e-12 || sum <= 1e-12 { break; }
        for k in 0..3 { if got[k] < room[k] { got[k] = (got[k] + left * weight[k] / sum).min(room[k]); } }
    }
    got
}

pub fn wait(c: &mut Country) {
    let now = hidden(&c.econ.plants, &c.regions, &c.econ.x);
    let q = &mut c.econ.x.own.idle;
    q[0] = now;
    q[1] += (0.35 * now - q[1]) / 60.0;
}
pub fn slack(x: &EconX) -> f64 { x.own.idle[0] - x.own.idle[1] }

pub fn fit(c: &mut Country) {
    let x = &mut c.econ.x;
    let ng = x.dem.len();
    let old = std::mem::replace(&mut x.own.table, vec![0.0; ng]);
    for g in 0..ng {
        let eaten: f64 = c.regions.iter().map(|r| r.econ.own.eaten.get(g).copied().unwrap_or(0.0)).sum();
        let k = eaten / (eaten + x.dem[g] + x.dem_ex[g]).max(1e-12);
        let was = old.get(g).copied().unwrap_or(0.0);
        if x.mu[g] > 0.0 && x.mu[g] < 0.999 { x.mu[g] = (x.mu[g] * (1.0 - was) / (1.0 - k).max(1e-6)).min(0.98); x.mu0[g] = x.mu[g]; }
        x.own.table[g] = k;
    }
}

pub fn spending(c: &Country) -> f64 {
    let (all, n) = c.regions.iter().filter(|r| r.occupied_by.is_none()).fold((0.0, 0.0), |a, r| (a.0 + r.econ.plan.iter().sum::<f64>(), a.1 + r.groups.iter().map(|g| g.size).sum::<f64>()));
    all / n.max(1e-9) / c.econ.m.cpi.max(1e-9)
}
pub fn tastes(st: &Stat, d: &GameData, x: &EconX) -> Vec<f64> {
    let [first, now] = x.own.plate;
    let y = if first > 1e-12 { (now / first).clamp(1.0, 60.0) } else { 1.0 };
    let food = |g: &usize| st.food[*g];
    let (mut kept, mut eaten, mut must) = (0.0, 0.0, 0.0);
    for g in 0..st.ng { let must_g = x.gamma[g] * (1.0 + st.margin[g]); let all = must_g / st.need[g].max(0.05); must += must_g; if food(&g) { kept += must_g; eaten += all; } }
    let basket: f64 = (0..st.ng).map(|g| x.gamma[g] * (1.0 + st.margin[g]) / st.need[g].max(0.05)).sum();
    if y <= 1.0 || basket <= 1e-12 || eaten <= 1e-12 { return x.beta.clone(); }
    let (floor, base) = (kept / eaten, (must / basket).min(0.95));
    let part = ((y.powf(1.0 - rule(d).book.table.engel) - floor) / (1.0 - floor).max(1e-6) * (1.0 - base) / (y - base)).clamp(0.0, 1.0);
    let sum: f64 = (0..st.ng).filter(food).map(|g| x.beta[g]).sum();
    let rest = (1.0 - sum * part) / (1.0 - sum).max(1e-9);
    (0..st.ng).map(|g| x.beta[g] * if food(&g) { part } else { rest }).collect()
}

pub fn anchor(st: &Stat, d: &GameData, c: &mut Country) {
    let first = spending(c);
    c.econ.x.own.plate = [first; 2];
    let caps = crate::month::capacity(st, c);
    let r = rule(d);
    let Country { regions, econ, .. } = c;
    let x = &mut econ.x;
    x.own.weight = vec![1.0; st.ni];
    x.own.part = vec![0.0; st.ng];
    x.own.market = vec![0.0; st.ng];
    let all: f64 = regions.iter().map(|q| q.econ.own.people[TRADE] * whole(q)).sum();
    x.own.sellers = all;
    x.own.room = x.load.clone();
    x.own.path = held(&econ.plants, regions, x);
    for (i, _) in &r.crafts {
        let g = d.industries[*i].outputs[0].0.i();
        let (y, dem) = (x.own.unit[*i] * all, (x.dem[g] + x.dem_ex[g]) * (1.0 - x.mu[g]));
        if y <= 0.0 { continue; }
        x.own.weight[*i] = caps[g] / (dem - y).max(0.05 * dem).max(1e-12);
        x.own.market[g] = dem;
        x.own.part[g] = (y / dem.max(1e-12)).min(0.95);
    }
    x.own.part0 = x.own.part.clone();
    x.own.feed = vec![1.0; st.ni];
}

fn aid(st: &Stat, c: &Country) -> f64 { 0.6 * c.policies[st.p.unemployment_benefit] * 0.75 * c.econ.x.month_wages * c.econ.x.welfare_cov * crate::fiscal::paid(&c.econ.x) }

fn schooled(r: &Region, lean: &[f64; 3]) -> f64 {
    let (mut a, mut n) = (0.0, 0.0);
    for b in r.pop.ages.iter().take(13).skip(3) { for k in 0..3 { a += b[k] * lean[k].exp(); n += b[k]; } }
    if n > 1e-9 { (a / n).max(1e-6).ln() } else { 0.0 }
}

pub fn month(st: &Stat, d: &GameData, c: &mut Country, frozen: bool) {
    let r = rule(d);
    let q = &r.book.choice;
    c.econ.x.own.away = (c.society.refuge.displaced / c.population().max(1e-9)).clamp(0.0, 1.0);
    let now = spending(c);
    let plate = &mut c.econ.x.own.plate;
    if frozen || plate[0] <= 0.0 { *plate = [now; 2]; } else { plate[1] += (now - plate[1]) * 0.1; }
    let benefit = aid(st, c) / c.econ.m.cpi;
    let wage = c.econ.x.month_wages / c.econ.m.cpi;
    let away = { let [first, now] = c.econ.x.own.plate; if first > 1e-12 && now > 1e-12 { q.leave * (now / first).ln().clamp(-3.0, 4.0) } else { 0.0 } };
    let cpi = c.econ.m.cpi;
    let Country { regions, econ, .. } = c;
    let x = &mut econ.x;
    let (mut works, mut hands) = (vec![0.0; regions.len()], vec![0.0; regions.len()]);
    for p in &econ.plants { works[p.region as usize] += p.workers; if st.sec[p.industry.i()] == Sec::Agr { hands[p.region as usize] += p.workers; } }
    let mut value = [0.0; 2];
    for reg in regions.iter() { value[0] += reg.econ.own.cash[FARM]; value[1] += reg.econ.own.cash[TRADE]; }
    for k in 0..2 { x.own.value[k] = value[k]; if frozen || x.own.year[k] == 0.0 { x.own.year[k] = value[k] * 12.0; } else { x.own.year[k] += value[k] - x.own.year[k] / 12.0; } }
    let fresh = regions.iter().all(|q| q.econ.own.odds == [0.0; 2]);
    let mean = { let (mut a, mut b) = ([0.0; 2], [1e-12; 2]); for reg in regions.iter() { let o = &reg.econ.own; for k in 0..2 { a[k] += o.cash[k] / cpi; b[k] += o.people[k]; } } [a[0] / b[0], a[1] / b[1]] };
    let mut usual = [[0.0; 2]; 2];
    for (reg, plant) in regions.iter_mut().zip(&works) {
        let lean = schooled(reg, &q.school) - away;
        let e = &mut reg.econ;
        for k in 0..2 {
            let now = if e.own.people[k] > 1e-9 { (e.own.cash[k] / e.own.people[k] / cpi).max(0.0) } else { mean[k] };
            e.own.pay[k] = if frozen || e.own.pay[k] <= 0.0 { now } else { e.own.pay[k] + (now - e.own.pay[k]) * 0.25 };
        }
        e.own.cash = [0.0; 3];
        if reg.occupied_by.is_some() { hold(&mut e.own); continue; }
        if e.own.kept != [0.0; 2] { for (n, k) in e.own.people.iter_mut().zip(std::mem::take(&mut e.own.kept)) { *n = n.max(k); } }
        if e.labor <= 0.0 { continue; }
        let crowd = plant + e.own.people[0] + e.own.people[1];
        let home = (plant * wage * e.wage_rel.max(0.1) + e.own.people[0] * e.own.pay[0] + e.own.people[1] * e.own.pay[1]) / crowd.max(1e-9);
        let rest = (benefit + q.family * home).max(1e-12);
        let idle = (e.labor - crowd - e.works).max(0.002 * e.labor);
        if frozen || fresh {
            e.own.lean = [lean; 2];
            for k in 0..2 { e.own.odds[k] = if e.own.people[k] > 1e-9 { (e.own.people[k] / idle).ln() - q.response * (e.own.pay[k].max(1e-9) / rest).ln() } else { -30.0 }; usual[k][0] += e.own.odds[k] * e.own.people[k]; usual[k][1] += e.own.people[k]; }
            continue;
        }
        let free = (e.labor - plant - e.works).max(0.0);
        if e.own.lean == [0.0; 2] { e.own.lean = [lean; 2]; }
        e.own.lean[1] = lean;
        let pull: [f64; 2] = std::array::from_fn(|k| (e.own.odds[k] + q.response * (e.own.pay[k].max(1e-9) / rest).ln()).clamp(-40.0, 40.0).exp());
        let all = free * (pull[0] + pull[1]) / (1.0 + pull[0] + pull[1]);
        let part = [pull[0] * (lean - e.own.lean[0]).exp(), pull[1]];
        for k in 0..2 { let to = all * part[k] / (part[0] + part[1]).max(1e-30); e.own.people[k] += (to - e.own.people[k]) * q.pace; }
        if e.own.land <= 0.0 && e.own.people[FARM] > 0.0 { e.own.land = e.own.people[FARM]; }
        if e.own.tilled <= 0.0 { e.own.tilled = e.own.land; }
        if e.own.tilled > 0.0 { e.own.land = e.own.land.max(e.own.tilled * (e.own.people[FARM] / e.own.tilled).powf(r.book.farm.clear)); }
    }
    for (reg, h) in regions.iter_mut().zip(&hands) { reg.econ.own.hands = h + reg.econ.own.people[FARM]; }
    if frozen || fresh { for reg in regions.iter_mut().filter(|q| q.occupied_by.is_some()) { for (k, u) in usual.iter().enumerate() { reg.econ.own.odds[k] = if u[1] > 0.0 { u[0] / u[1] } else { -30.0 }; } } }
}

pub fn hold(o: &mut OwnWork) { if o.people != [0.0; 2] { o.kept = std::mem::take(&mut o.people); } }

pub fn share(c: &Country) -> [f64; 2] {
    let all = c.econ.plants.iter().map(|p| p.workers).sum::<f64>();
    let (f, t) = c.regions.iter().fold((0.0, 0.0), |a, r| (a.0 + r.econ.own.people[0], a.1 + r.econ.own.people[1]));
    [f / (all + f + t).max(1e-9), t / (all + f + t).max(1e-9)]
}
fn held(plants: &[Plant], regions: &[Region], x: &EconX) -> [f64; 2] {
    let all = x.labor_force.max(1e-9);
    [plants.iter().map(|p| p.workers).sum::<f64>() / all, regions.iter().map(|r| r.econ.own.people[0] + r.econ.own.people[1]).sum::<f64>() / all]
}
fn hidden(plants: &[Plant], regions: &[Region], x: &EconX) -> f64 {
    let [jobs, own] = x.own.path;
    if jobs <= 0.0 { return 0.0; }
    held(plants, regions, x)[1] - (own - jobs * x.own.drawn.exp_m1()).max(0.0)
}
pub fn draw(d: &GameData, c: &Country) -> f64 { let s = share(c); rule(d).book.drawn * (s[0] + s[1]) }
pub fn informal(c: &Country) -> f64 { let s = share(c); let x = &c.econ.x; (s[0] + s[1] + (1.0 - s[0] - s[1]) * (x.own.loose * x.shadow.undeclared / x.shadow.undeclared0.max(1e-9)).min(1.0)).clamp(0.0, 1.0) }
pub fn gap(c: &Country) -> [f64; 2] {
    let x = &c.econ.x;
    let got = |keys: &[&str]| x.budget.revenue.iter().filter(|i| keys.contains(&i.key.as_str())).map(|i| i.year).sum::<f64>();
    let hidden = 0.7 * x.shadow.undeclared;
    let open = (c.econ.m.gdp - x.own.year[FARM] - x.own.year[TRADE]).max(1e-9);
    [got(&["income_tax", "social_contributions"]) * hidden / (1.0 - hidden).max(0.1), got(&["vat", "income_tax", "social_contributions"]) / open * x.own.year[TRADE].max(0.0)]
}
pub fn traders(c: &Country) -> f64 { c.econ.x.own.year[TRADE] / c.econ.m.gdp.max(1e-9) }

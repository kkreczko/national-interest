use crate::{firms::{Note, Out}, state::Quiet};
use ni_core::prelude::*;
use std::collections::BTreeMap;

const SETTLED: i32 = 18;

#[derive(Debug, serde::Deserialize)]
pub struct Habit { pub group: String, pub slopes: [f64; 3] }
#[derive(Debug, serde::Deserialize)]
pub struct Strained { pub funding: f64, pub inflation: f64, pub speed: f64 }
type Levels = BTreeMap<String, BTreeMap<String, f64>>;
#[derive(Debug, serde::Deserialize)]
pub struct Steering { pub groups: BTreeMap<String, [f64; 3]>, pub states: BTreeMap<String, Habit>, pub levels: Levels, pub starts: Levels, pub guesses: Levels, pub pace: [f64; 2], pub reach: [f64; 2], pub wild: f64, pub strained: Strained }

pub fn steering(d: &GameData) -> &'static Steering { d.table(|d| crate::tables::read(d, "steering")) }

pub fn group(c: &Country) -> &'static str {
    let shared = matches!(c.econ.x.cur.regime, FxRegime::Union | FxRegime::Adopted);
    match (c.in_bloc("EU"), shared) {
        (true, true) => "union_shared",
        (true, false) => "union_own",
        (false, true) => "shared",
        _ if c.politics.regime.democratic() => "free",
        _ => "unfree",
    }
}

impl Steering {
    pub fn slopes(&self, iso: &str, group: &str) -> [f64; 3] { self.states.get(iso).filter(|h| h.group == group).map_or_else(|| self.groups[group], |h| h.slopes) }
    pub fn level(&self, iso: &str, start: i32) -> Option<f64> { [&self.levels, &self.starts, &self.guesses].iter().find_map(|t| t.get(&start.to_string())?.get(iso)).copied() }
    pub fn rest(&self, slopes: [f64; 3], level: f64, debt: f64, idle: f64) -> f64 { (level + slopes[1] * debt + slopes[2] * idle.clamp(self.reach[0], self.reach[1])).clamp(-self.wild, self.wild) }
}

fn settle(r: &Steering, d: &GameData, iso: &str, now: &'static str, f: &mut Fiscal, debt: f64, balance: f64) -> [f64; 3] {
    let slopes = r.slopes(iso, now);
    if f.group.is_empty() { f.level = r.level(iso, d.start).unwrap_or(balance - slopes[1] * debt); }
    else if f.group != now { f.level += (r.slopes(iso, &f.group)[1] - slopes[1]) * debt; }
    if f.group != now { f.group = now.into(); }
    slopes
}

pub fn paid(x: &EconX) -> f64 { x.funding * (1.0 - x.fiscal.held) }

pub fn law(c: &Country) -> Option<(f64, Date, i32)> {
    c.measures.iter().rev().find_map(|m| match &m.op { LawOp::Limit { matter, min, max, on: true, months, .. } if matter == "deficit" => Some((max.or(*min).unwrap_or(0.0), m.since, (*months).max(0))), _ => None })
}

pub fn settled(date: Date, since: Date, months: i32) -> f64 { (f64::from(date.months_since(since)) / f64::from(SETTLED + months)).clamp(0.0, 1.0) }

pub fn month(st: &crate::stat::Stat, d: &GameData, c: &mut Country, date: Date, out: &mut Out) {
    let r = steering(d);
    let kind = group(c);
    let iso = c.iso3.clone();
    let law = law(c);
    let id = c.id;
    let own = c.steered("finance");
    let (m, x) = (&c.econ.m, &mut c.econ.x);
    let y = m.gdp.max(1e-9) / 12.0;
    let sum = |v: &[BudgetItem]| v.iter().map(|i| i.month).sum::<f64>();
    let grown = crate::state::indexed(&x.budget).month;
    let exp = sum(&x.budget.spending) - grown;
    let owed: f64 = x.budget.spending.iter().filter(|i| matches!(i.key.as_str(), "bond_interest" | "bond_interest_home" | "official_interest")).map(|i| i.month).sum::<f64>() / y;
    let fixed: f64 = x.budget.spending.iter().filter(|i| matches!(i.key.as_str(), "bond_interest" | "bond_interest_home" | "bailouts") || x.army.ordered && i.key == "military").map(|i| i.month).sum();
    let deficit = (exp - sum(&x.budget.revenue)) / y;
    let waiting = m.unemployment + crate::own::slack(x) - x.u_natural;
    let slack = waiting.clamp(0.0, 0.14);
    let fire = (m.inflation.min(x.expected.max(0.0) * 2.0 + 0.02) - x.cur.path - 0.04).clamp(0.0, 0.2) * if x.cur.pact > 0 { 1.5 } else { 1.0 };
    let dug = crate::firms::digging(st, x, m.gdp);
    let f = &mut x.fiscal;
    if !f.known { f.now = deficit; f.known = true; }
    let slopes = settle(r, d, &iso, kind, f, m.debt / m.gdp.max(1e-9), owed - deficit);
    f.now += (deficit - f.now) * 0.25;
    f.by_law = law.is_some();
    let step = match law {
        Some((max, since, months)) => {
            if f.since != Some(since) { f.since = Some(since); f.from = f.now; }
            let part = settled(date, since, months);
            f.limit = f.from.max(max) + (max - f.from.max(max)) * part;
            (0.35 * (f.now - f.limit)).clamp(-0.004, 0.012 + 0.01 * part)
        }
        None => {
            f.since = None;
            let debt = m.debt / m.gdp.max(1e-9);
            let saved = if x.ore > 0.08 { (0.3 * (dug - x.ore)).clamp(0.0, 0.06) } else { 0.0 };
            let drain = if crate::money::fixed(x.cur.regime) { 0.05 * (0.9 - x.cur.cover).clamp(0.0, 0.9) * f64::from(u8::from(x.cur.cover > 0.0)) + 0.12 * x.cur.gap.clamp(0.0, 0.25) } else { 0.0 };
            let rest = r.rest(slopes, f.level, debt, waiting);
            f.limit = owed - rest - saved - 0.4 * fire - drain + x.army.stake.max(0.0) - f.procedure.as_ref().map_or(0.0, |p| p.stake);
            let strained = x.funding < r.strained.funding || fire > r.strained.inflation || x.cur.yields > 0;
            let usual = 1.0 - (1.0 - slopes[0]).powf(1.0 / 12.0);
            let speed = if strained { usual.max(r.strained.speed) } else { usual };
            let ease = if strained { 0.0 } else { r.pace[0] / 12.0 };
            if own { (speed * (f.now - f.limit)).clamp(-ease, r.pace[1] / 12.0) } else { -0.004 }
        }
    };
    let base = ((exp - fixed) / y / (1.0 - f.held)).max(0.02);
    let open = own && (law.is_none() || f.now < f.limit - 0.005 && slack > 0.01);
    let floor = if open { -base * if f.now < -0.03 { 1.5 } else { (0.25 + 2.0 * (slack - 0.04).max(0.0)).max(-f.cut / base) } } else if f.cut < 0.0 { (f.cut + 0.0015).min(0.0) } else { 0.0 };
    f.cut = (f.cut + if open { 0.6 * step } else { step }).clamp(floor, (if law.is_some() { 0.55 } else { 0.32 } * base).max((base - 0.4).min(0.75 * base)));
    f.held = f.cut / base;
    let taxes = m.revenue / m.gdp.max(1e-9);
    let relief = if open { (f.relief - 0.4 * step / taxes.max(0.05)).clamp(-0.12, 0.2) } else { f.relief - f.relief.clamp(-0.004, 0.004) };
    if relief != f.relief {
        if f.effort0 <= 0.0 { f.effort0 = x.tax_effort; }
        f.relief = relief;
        x.tax_effort = f.effort0 * (1.0 - relief);
    }
    let busy = slack > 0.015;
    let (cut, held) = (f.cut, f.held);
    if held < -0.02 && busy && x.quiet_ok("fiscal_stimulus", date) {
        x.quiet.push(("fiscal_stimulus".into(), date.plus(18)));
        let k = (-held * 2.0).min(0.3);
        out.notes.push(Note { key: "cause.fiscal_stimulus".into(), own: true, event: Some(Event::new("fiscal_stimulus", 34.0).country(id).args(args! {"country" => EntityRef::Country(id), "gdp" => (-cut * 1000.0).round() / 10.0, "jobless" => (m.unemployment * 1000.0).round() / 10.0})), impacts: vec![(EntityRef::Group(id, 9), k, 0.0), (EntityRef::Group(id, 5), 0.6 * k, 0.0), (EntityRef::Group(id, 0), 0.4 * k, 0.0)], ..Default::default() });
    }
    if held > 0.05 && x.quiet_ok("spending_cuts", date) {
        x.quiet.push(("spending_cuts".into(), date.plus(18)));
        let k = -(held * 2.0).min(0.6);
        out.notes.push(Note { key: "cause.spending_cuts".into(), own: true, event: Some(Event::new("spending_cuts", 34.0 + 60.0 * held.min(0.4)).country(id).args(args! {"country" => EntityRef::Country(id), "part" => (held * 100.0).round() as i64, "gdp" => (cut * 1000.0).round() / 10.0})), impacts: vec![(EntityRef::Group(id, 5), k, 0.0), (EntityRef::Group(id, 8), 0.7 * k, 0.0), (EntityRef::Group(id, 9), 0.8 * k, 0.0), (EntityRef::Group(id, 7), 0.4 * k, 0.0)], ..Default::default() });
    }
}

pub fn union(d: &GameData, w: &mut World) {
    let member = |c: &Country| c.in_bloc("EU");
    let first = |c: &Country| d.countries[c.id.i()].blocs.iter().any(|b| b == "EU");
    let gdp = |c: &Country| c.econ.m.gdp / c.econ.m.fx.max(1e-9);
    let (mut a, mut n) = (0.0, 0.0);
    for c in w.countries.iter().filter(|c| member(c)) { a += gdp(c); n += c.population(); }
    let mean = a / n.max(1e-9);
    if mean <= 0.0 { return; }
    let mut goal: Vec<f64> = w.countries.iter().map(|c| {
        let net = (0.04 * (0.9 - gdp(c) / c.population().max(1e-9) / mean)).clamp(-0.004, 0.03);
        match (first(c), member(c)) { (true, false) => -net, (false, true) => net, _ => 0.0 }
    }).collect();
    let sum: f64 = w.countries.iter().zip(&goal).map(|(c, g)| gdp(c) * g).sum();
    if a > 0.0 { for (c, g) in w.countries.iter().zip(goal.iter_mut()) { if member(c) { *g -= sum / a; } } }
    for (c, g) in w.countries.iter_mut().zip(goal) { c.econ.x.union += (g - c.econ.x.union) / 18.0; }
}

pub fn access(d: &GameData, w: &mut World) {
    let bans = crate::trade::Bans::new(d, w);
    let n = w.countries.len();
    let v: Vec<f64> = (0..n).map(|c| {
        let (mut a, mut b) = (0.0, 1e-9);
        for k in 0..n { let q = (w.trade.flow[c][k] + w.trade.flow[k][c]) as f64; a += q * bans.friction(c, k); b += q; }
        a / b
    }).collect();
    for (c, v) in w.countries.iter_mut().zip(v) { c.econ.x.access += (v - c.econ.x.access) * 0.3; }
}

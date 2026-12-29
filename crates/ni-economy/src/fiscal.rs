use crate::{firms::{Note, Out}, state::Quiet};
use ni_core::prelude::*;
use std::collections::BTreeMap;

const WIDEST: f64 = 0.2;

#[derive(Debug, serde::Deserialize)]
pub struct Fade { pub years: f64, pub stays: f64, #[serde(default)] pub record: f64, pub level: f64 }
#[derive(Debug, serde::Deserialize)]
pub struct Deficits { pub pooled: Fade, pub own: Fade, pub fewest: usize, pub pull: f64, pub pull_most: [f64; 2], pub record: BTreeMap<String, BTreeMap<String, f64>> }

pub fn deficits(d: &GameData) -> &'static Deficits {
    d.table(|d| serde_json::from_value(d.extra("economy/deficits.json").expect("data/economy/deficits.json is missing")).expect("data/economy/deficits.json does not hold every rule of deficits"))
}

impl Deficits {
    pub fn of(&self, iso: &str, start: i32) -> (&Fade, f64) {
        let past: Vec<f64> = self.record.get(iso).into_iter().flatten().filter(|(y, _)| y.parse::<i32>().is_ok_and(|y| y < start)).map(|(_, v)| v.clamp(-WIDEST, WIDEST)).collect();
        if past.len() < self.fewest { return (&self.pooled, 0.0); }
        (&self.own, past.iter().sum::<f64>() / past.len() as f64)
    }
}

fn fade(d: &GameData, iso: &str, f: &mut Fiscal) {
    let (rule, past) = deficits(d).of(iso, d.start);
    let first = f.habit;
    let rest = *f.rest.get_or_insert(rule.stays * first + rule.record * past + rule.level);
    f.habit += (rest - f.habit) * (1.0 - (-1.0 / (12.0 * rule.years)).exp());
}

pub fn paid(x: &EconX) -> f64 { x.funding * (1.0 - x.fiscal.held) }

pub fn law(c: &Country) -> Option<(f64, Date, i32)> {
    c.measures.iter().rev().find_map(|m| match &m.op { LawOp::Limit { matter, min, max, on: true, months, .. } if matter == "deficit" => Some((max.or(*min).unwrap_or(0.0), m.since, (*months).max(0))), _ => None })
}

pub fn month(d: &GameData, c: &mut Country, date: Date, out: &mut Out) {
    let iso = c.iso3.clone();
    let pull = { let r = deficits(d); (r.pull, r.pull_most[0], r.pull_most[1]) };
    let law = law(c);
    let id = c.id;
    let own = c.steered("finance");
    let (m, x) = (&c.econ.m, &mut c.econ.x);
    let y = m.gdp.max(1e-9) / 12.0;
    let sum = |v: &[BudgetItem]| v.iter().map(|i| i.month).sum::<f64>();
    let grown = crate::state::indexed(&x.budget).month;
    let exp = sum(&x.budget.spending) - grown;
    let grown = grown / y;
    let fixed: f64 = x.budget.spending.iter().filter(|i| matches!(i.key.as_str(), "bond_interest" | "bond_interest_home" | "bailouts") || x.army.ordered && i.key == "military").map(|i| i.month).sum();
    let deficit = (exp - sum(&x.budget.revenue)) / y;
    let waiting = m.unemployment + crate::own::slack(x) - x.u_natural;
    let slack = waiting.clamp(0.0, 0.14);
    let hot = (-waiting - 0.004).clamp(0.0, 0.03);
    let fire = (m.inflation.min(x.expected.max(0.0) * 2.0 + 0.02) - x.cur.path - 0.04).clamp(0.0, 0.2) * if x.cur.pact > 0 { 1.5 } else { 1.0 };
    let f = &mut x.fiscal;
    if !f.known { f.now = deficit; f.habit = deficit.clamp(-0.02, 0.09); f.known = true; }
    fade(d, &iso, f);
    f.now += (deficit - f.now) * 0.25;
    f.by_law = law.is_some();
    let step = match law {
        Some((max, since, months)) => {
            if f.since != Some(since) { f.since = Some(since); f.from = f.now; }
            let part = (date.months_since(since) as f64 / (18 + months) as f64).clamp(0.0, 1.0);
            f.limit = f.from.max(max) + (max - f.from.max(max)) * part;
            (0.35 * (f.now - f.limit)).clamp(-0.004, 0.012 + 0.01 * part)
        }
        None => {
            f.since = None;
            let debt = m.debt / m.gdp.max(1e-9);
            let goal = x.debt_ref.clamp(0.4, 1.25);
            let nominal = x.expected.clamp(0.0, 0.06) + x.tfp_trend.clamp(0.0, 0.07);
            let easy = if x.funding > 0.95 { 0.5 + 0.3 * ((nominal + 0.01 - x.avg_yield) / 0.02).clamp(0.0, 1.0) } else { 0.5 };
            let usual = easy * f.habit + (1.0 - easy) * (goal * nominal - grown);
            let saved = (0.3 * x.ore).min(0.06) * f64::from(u8::from(x.ore > 0.08));
            let drain = if crate::money::fixed(x.cur.regime) { 0.05 * (0.9 - x.cur.cover).clamp(0.0, 0.9) * f64::from(u8::from(x.cur.cover > 0.0)) + 0.12 * x.cur.gap.clamp(0.0, 0.25) } else { 0.0 };
            f.limit = (usual + (pull.0 * (goal - debt)).clamp(-pull.1, pull.2) - saved).clamp(-0.06, 0.09) + 0.6 * slack.min(0.06) + 0.35 * (slack - 0.06).max(0.0) - 1.2 * hot - 0.4 * fire - drain + x.army.stake.max(0.0);
            let shut = x.funding < 0.9;
            let steady = debt < goal + 0.05 && f.now + grown < debt * nominal + 0.01 && x.funding > 0.95 && fire <= 0.02 && drain <= 0.0 && hot <= 0.005;
            let calm = if steady { 0.0 } else if x.funding < 0.75 { 0.008 + (0.15 * (f.now - 0.1)).clamp(0.0, 0.05) } else if shut { 0.004 } else if fire > 0.02 { 0.0025 + 0.03 * fire } else if x.cur.yields > 0 { 0.003 } else if m.unemployment > x.u_natural + 0.015 { if f.now > f.limit + 0.03 && debt > goal + 0.3 && slack < 0.04 { 0.0015 } else { 0.0 } } else { 0.001 };
            let ease = if fire > 0.02 { 0.0 } else if f.now < -0.04 && slack > 0.01 { 0.012 } else if x.funding < 0.95 { 0.0 } else if slack > 0.04 { 0.006 } else if slack > 0.015 { 0.003 } else if hot > 0.005 { 0.0003 } else { 0.001 };
            let speed = if x.funding > 0.95 && fire <= 0.02 { 0.03 } else { 0.05 };
            if own { ((speed + if f.now < f.limit { slack } else { 0.0 }) * (f.now - f.limit)).clamp(-ease, calm) } else { -0.004 }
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

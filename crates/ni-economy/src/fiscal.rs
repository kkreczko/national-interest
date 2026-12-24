use crate::{firms::{Note, Out}, state::Quiet};
use ni_core::prelude::*;

pub fn paid(x: &EconX) -> f64 { x.funding * (1.0 - x.fiscal.held) }

pub fn law(c: &Country) -> Option<(f64, Date, i32)> {
    c.measures.iter().rev().find_map(|m| match &m.op { LawOp::Limit { matter, min, max, on: true, months, .. } if matter == "deficit" => Some((max.or(*min).unwrap_or(0.0), m.since, (*months).max(0))), _ => None })
}

pub fn month(c: &mut Country, date: Date, out: &mut Out) {
    let law = law(c);
    let id = c.id;
    let own = matches!(c.controller, Controller::Algorithm);
    let (m, x) = (&c.econ.m, &mut c.econ.x);
    let y = m.gdp.max(1e-9) / 12.0;
    let sum = |v: &[BudgetItem]| v.iter().map(|i| i.month).sum::<f64>();
    let exp = sum(&x.budget.spending);
    let fixed: f64 = x.budget.spending.iter().filter(|i| matches!(i.key.as_str(), "bond_interest" | "bond_interest_home" | "bailouts")).map(|i| i.month).sum();
    let deficit = (exp - sum(&x.budget.revenue)) / y;
    let slack = (m.unemployment - x.u_natural).clamp(0.0, 0.06);
    let steady = (m.debt / m.gdp.max(1e-9) * (x.expected.max(0.0) + x.tfp_trend.max(0.0))).clamp(0.0, 0.08);
    let f = &mut x.fiscal;
    let mut relief = false;
    let mut rich = false;
    if !f.known { f.now = deficit; f.known = true; }
    f.now += (deficit - f.now) * 0.25;
    f.by_law = law.is_some();
    let step = match law {
        Some((max, since, months)) => {
            if f.since != Some(since) { f.since = Some(since); f.from = f.now; }
            let part = (date.months_since(since) as f64 / (18 + months) as f64).clamp(0.0, 1.0);
            f.limit = f.from.max(max) + (max - f.from.max(max)) * part;
            (0.22 * (f.now - f.limit)).clamp(-0.004, 0.012)
        }
        None => {
            f.since = None;
            let debt = m.debt / m.gdp.max(1e-9);
            let heavy = (debt - x.debt_ref.max(0.9) - 0.05).max(0.0) * (1.0 - slack / 0.015).max(0.0);
            f.limit = steady.clamp(0.03, 0.06) + 0.5 * slack - (0.08 * heavy).min(0.04);
            let light = debt < 0.6 || debt < f.debt || f.now < 0.0;
            f.debt = if f.debt > 0.0 { f.debt + (debt - f.debt) / 12.0 } else { debt };
            let calm = if m.unemployment > x.u_natural + 0.015 { 0.0 } else { 0.0005 + (0.002 * heavy).min(0.001) };
            relief = own && (x.funding > 0.95 || f.now < 0.0) && light && slack >= if f.now < 0.0 { 0.015 } else { 0.03 } && f.now < 0.5 * slack + 0.01;
            rich = own && !relief && f.now < -0.01 && debt < 0.7;
            if own { if relief { if f.now < 0.0 { -0.004 } else { -0.0015 } } else if rich { -0.0008 } else { (0.05 * (f.now - f.limit)).clamp(-0.0015, calm) } } else { -0.004 }
        }
    };
    let base = ((exp - fixed) / y / (1.0 - f.held)).max(0.02);
    let floor = if relief { (if f.now < 0.0 { -0.3 } else { -0.08 } * base).min(f.cut) } else if rich { (-0.1 * base).min(f.cut) } else if f.cut < 0.0 { (f.cut + 0.0015).min(0.0) } else { 0.0 };
    f.cut = (f.cut + step).clamp(floor, 0.42 * base);
    f.held = f.cut / base;
    let (cut, held) = (f.cut, f.held);
    if held < -0.02 && x.quiet_ok("fiscal_stimulus", date) {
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

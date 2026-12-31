use crate::stat::Stat;
use crate::state::Benefit;
use ni_core::prelude::*;

pub const KINDS: [&str; 4] = ["pensions", "children", "social", "unemployment"];
pub const ACTION: &str = "economy.pay_ahead";

pub fn defs() -> Vec<ActionDef> {
    let num = |min: f64, max: f64, unit: &str| ParamKind::Number { min, max, unit: unit.into() };
    vec![action(ACTION, "finance", false, vec![param("kind", ParamKind::Choice { options: KINDS.iter().map(|k| k.to_string()).collect() }), param("part", num(0.01, 1.0, "share")), param("months", num(1.0, 12.0, "months"))])]
}

fn wage(c: &Country) -> f64 { c.econ.x.month_wages * 0.75 }
pub fn monthly(st: &Stat, c: &Country, kind: &str) -> ([f64; 10], f64) {
    let mut to = [0.0; 10];
    for b in crate::state::benefits(st, c, wage(c)).iter().filter(|b| b.key == kind) { to[b.group] += b.money * crate::fiscal::paid(&c.econ.x); }
    (to, to.iter().sum())
}

pub fn income(c: &Country, g: usize) -> f64 { c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.groups[g].income * r.groups[g].size).sum::<f64>() * c.econ.m.cpi / 1000.0 }

pub fn turn(x: &mut EconX, list: &mut [Benefit], funding: f64, frozen: bool) {
    if frozen || !x.ahead.runs() { return; }
    let all: f64 = list.iter().filter(|b| b.key == x.ahead.kind).map(|b| b.money * funding).sum();
    if all <= 0.0 { return; }
    let k = if x.ahead.left > 0 { x.ahead.part } else { -x.ahead.part.min(x.ahead.owed / all) };
    for b in list.iter_mut().filter(|b| b.key == x.ahead.kind) { b.money *= 1.0 + k; }
    x.ahead.owed = (x.ahead.owed + k * all).max(0.0);
    if x.ahead.owed < 1e-9 * all { x.ahead.owed = 0.0; }
    x.ahead.monthly = k * all;
}

pub fn month(w: &mut World) {
    for i in 0..w.countries.len() {
        let id = w.countries[i].id;
        let a = &mut w.countries[i].econ.x.ahead;
        if !a.runs() { if !a.kind.is_empty() { *a = Ahead::default(); } continue; }
        if a.left == 0 { continue; }
        a.left -= 1;
        if a.left > 0 { continue; }
        let (cause, args) = (a.cause, args! {"country" => EntityRef::Country(id), "kind" => format!("#budget.{}", a.kind), "money" => a.owed.round()});
        let mut e = Event::new("pay_ahead_ends", 36.0).country(id).args(args);
        if let Some(k) = cause { e = e.cause(k); }
        w.emit(e);
    }
}

fn asked(c: &Country, cmd: &Command) -> Result<(&'static str, f64, i32), String> {
    let kind = cmd.str("kind")?;
    let kind = KINDS.into_iter().find(|k| *k == kind).ok_or("unknown benefit")?;
    if c.econ.x.ahead.runs() { return Err("benefits are already being paid ahead or taken back".into()); }
    Ok((kind, cmd.num("part")?.clamp(0.01, 1.0), cmd.num("months")?.clamp(1.0, 12.0) as i32))
}
pub fn preview(st: &Stat, w: &World, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let (kind, part, months) = asked(c, cmd)?;
    let (to, all) = monthly(st, c, kind);
    if all <= 0.0 { return Err("the state pays no such benefit".into()); }
    let mut p = Preview::default();
    p.cost.capital = crate::act::effort(all * part * months as f64 / c.econ.m.gdp.max(1e-9));
    p.effects.insert("monthly".into(), all * part);
    p.effects.insert("cost".into(), all * part * months as f64);
    p.effects.insert("months".into(), months as f64);
    for (g, money) in to.into_iter().enumerate().filter(|x| x.1 > 0.0) {
        p.winners.push((EntityRef::Group(cmd.actor, g as u8), (part * money / income(c, g).max(1e-9)).min(1.0), "why.paid_ahead".into()));
    }
    p.warnings.push("warn.pay_ahead_back".into());
    if c.econ.x.funding < 0.95 { p.warnings.push("warn.no_credit".into()); }
    Ok(p)
}
pub fn apply(st: &Stat, w: &mut World, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let (kind, part, months) = asked(w.country(me), cmd)?;
    if monthly(st, w.country(me), kind).1 <= 0.0 { return Err("the state pays no such benefit".into()); }
    let a = args! {"country" => EntityRef::Country(me), "kind" => format!("#budget.{kind}"), "part" => (part * 100.0).round() as i64, "months" => months as i64};
    let cause = w.cause(Some(me), "cause.pay_ahead", a.clone(), false);
    w.country_mut(me).econ.x.ahead = Ahead { kind: kind.into(), part, left: months, cause: Some(cause), ..Default::default() };
    w.emit(Event::new("pay_ahead", 40.0).country(me).cause(cause).args(a.clone()));
    Ok(Outcome { cause: Some(cause), key: "result.pay_ahead".into(), args: a, ..Default::default() })
}

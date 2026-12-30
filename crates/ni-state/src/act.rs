use crate::{affairs, honest, staff};
use ni_core::prelude::*;
use EntityRef as E;

pub const GROUNDS: [&str; 2] = ["integrity", "loyalty"];
pub const WAYS: [&str; 2] = ["contest", "trusted"];

pub fn defs() -> Vec<ActionDef> {
    let choice = |o: &[&str]| ParamKind::Choice { options: o.iter().map(|s| s.to_string()).collect() };
    let bodies = |n: usize| param("body", choice(&DESKS[..n]));
    vec![
        action("state.inquiry", "security", false, vec![bodies(7)]),
        action("state.purge", "delivery", false, vec![param("body", ParamKind::Choice { options: DESKS[..staff::STAFFED].iter().chain(&["all"]).map(|s| s.to_string()).collect() }), param("share", ParamKind::number("share")), param("ground", choice(&GROUNDS))]),
        action("state.chiefs", "delivery", false, vec![bodies(staff::STAFFED), param("way", choice(&WAYS))]),
        action("state.freeze_pay", "labor", false, vec![param("months", ParamKind::number("months"))]),
    ]
}
pub fn body(cmd: &Command) -> Result<usize, String> { let k = cmd.str("body")?; DESKS.iter().position(|x| *x == k).ok_or("unknown body of the state".into()) }
fn staffed(cmd: &Command) -> Result<Vec<usize>, String> {
    if cmd.str("body")? == "all" { return Ok((0..staff::STAFFED).collect()); }
    let k = body(cmd)?;
    if k < staff::STAFFED { Ok(vec![k]) } else { Err("this body has no staff of its own".into()) }
}
fn desk(k: usize) -> String { format!("#desk.{}", DESKS[k]) }
fn named(list: &[usize]) -> String { if list.len() == 1 { desk(list[0]) } else { "#desk.all".into() } }

pub fn dismiss(w: &World, ctx: &Ctx, c: CountryId, list: &[usize], share: f64, clean: bool) -> Bureaus {
    let r = bureau_rules(ctx.data);
    let good = staff::merit(w.country(c), ctx.data);
    let mut b = w.country(c).bureaus.clone();
    for k in list { let aim = logit(honest::aim(w, ctx.data, c, *k)); staff::purge(&mut b, r, *k, share, clean, good, aim); }
    b
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let r = bureau_rules(ctx.data);
    let c = cmd.actor;
    let co = w.country(c);
    let servants = E::Group(c, GroupKind::PublicServants.i() as u8);
    let mut p = Preview::default();
    match cmd.action.as_str() {
        "state.inquiry" => {
            let k = body(cmd)?;
            let x = &co.bureaus.desks[k];
            if x.inquiry.is_some_and(|q| q > w.date) { return Err("an inquiry into this body is already under way".into()); }
            p.cost.capital = r.inquiry_cost;
            p.effects.insert("state_honest_before".into(), x.honest);
            p.effects.insert("state_honest_after".into(), logistic(logit(x.honest) + r.inquiry[0] * (1.0 - (-r.inquiry[1] / r.pace).exp())));
            if affairs::eyes(w, ctx.data, c, k).iter().sum::<f64>() * (1.0 - x.honest) > r.inquiry_loud { p.warnings.push("warn.state.scandal".into()); }
        }
        "state.purge" => {
            let list = staffed(cmd)?;
            let share = r.forms.held("purge", "share", cmd.num("share")?);
            let clean = match cmd.str("ground")? { "integrity" => true, "loyalty" => false, _ => return Err("unknown grounds for dismissal".into()) };
            if list.iter().any(|k| co.bureaus.desks[*k].swap > r.purge_again) { return Err("this body has not yet recovered from the last dismissals".into()); }
            let part = list.len() as f64 / staff::STAFFED as f64;
            p.cost.capital = r.purge_cost[0] + r.purge_cost[1] * share * part.sqrt() * if co.politics.regime.democratic() { 1.0 } else { r.purge_cost[2] };
            p.losers.push((servants, -(r.purge_anger + share * part), "why.state.purge".into()));
            let mut after = co.clone();
            after.bureaus = dismiss(w, ctx, c, &list, share, clean);
            let mean = |f: &dyn Fn(usize) -> f64| list.iter().map(|k| f(*k)).sum::<f64>() / list.len() as f64;
            p.effects.insert("state_honest_before".into(), mean(&|k| co.bureaus.desks[k].honest));
            p.effects.insert("state_honest_after".into(), mean(&|k| after.bureaus.desks[k].honest));
            p.effects.insert("state_able_before".into(), mean(&|k| co.bureaus.desks[k].able));
            p.effects.insert("state_able_after".into(), mean(&|k| staff::ability(&after, ctx.data, k)));
            p.warnings.push(if clean { "warn.state.slow" } else { "warn.state.loyal" }.into());
        }
        "state.chiefs" => {
            let k = staffed(cmd)?[0];
            if !WAYS.contains(&cmd.str("way")?) { return Err("unknown way of choosing the heads".into()); }
            if co.bureaus.desks[k].swap > r.chiefs_again { return Err("the heads of this body have just been changed".into()); }
            p.cost.capital = r.chiefs_cost;
            p.warnings.push(if cmd.str("way")? == "contest" { "warn.state.contest" } else { "warn.state.trusted" }.into());
        }
        "state.freeze_pay" => {
            let months = r.forms.held("freeze_pay", "months", cmd.num("months")?);
            if months < 1.0 { if co.bureaus.freeze.is_none() { return Err("pay in the public service is not frozen".into()); } p.cost.capital = r.thaw_cost; return Ok(p); }
            p.cost.capital = r.freeze_cost;
            let pace = (co.econ.m.inflation.max(0.0) + r.freeze_floor) * months / 12.0;
            p.losers.push((servants, -(r.freeze_anger[0] + r.freeze_anger[1] * pace).min(r.freeze_anger[2]), "why.state.freeze".into()));
            p.effects.insert("state_pay_after".into(), staff::wages(co, ctx.data) * (-pace).exp());
            p.warnings.push("warn.state.freeze".into());
        }
        _ => return Err("unknown action on the bodies of the state".into()),
    }
    Ok(p)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let r = bureau_rules(ctx.data);
    let check = preview(w, ctx, cmd)?;
    let c = cmd.actor;
    let home = E::Country(c);
    let kind = cmd.action.trim_start_matches("state.").to_string();
    let (a, loud): (Args, f64) = match kind.as_str() {
        "inquiry" => { let k = body(cmd)?; let until = w.date.plus(r.inquiry[1] as i32); w.country_mut(c).bureaus.desks[k].inquiry = Some(until); (args! {"country" => home, "body" => desk(k)}, r.loud_inquiry) }
        "purge" => {
            let list = staffed(cmd)?;
            let share = r.forms.held("purge", "share", cmd.num("share")?);
            let clean = cmd.str("ground")? == "integrity";
            let before: f64 = w.country(c).bureaus.desks.iter().map(|x| x.staff).sum();
            let b = dismiss(w, ctx, c, &list, share, clean);
            w.country_mut(c).bureaus = b;
            let gone = before - w.country(c).bureaus.desks.iter().map(|x| x.staff).sum::<f64>();
            (args! {"country" => home, "body" => named(&list), "ground" => format!("#state.ground.{}", if clean { "integrity" } else { "loyalty" }), "people" => gone.round()}, r.loud_purge[0] + r.loud_purge[1] * share * list.len() as f64 / staff::STAFFED as f64)
        }
        "chiefs" => {
            let k = staffed(cmd)?[0];
            let fair = cmd.str("way")? == "contest";
            let x = &mut w.country_mut(c).bureaus.desks[k];
            x.swap = (x.swap + if fair { r.chiefs_swap[0] } else { r.chiefs_swap[1] }).min(1.0);
            if fair { x.talent = (x.talent + r.chiefs_talent).min(r.talent_span[1]); } else { x.talent -= r.chiefs_talent; }
            (args! {"country" => home, "body" => desk(k)}, r.loud_chiefs)
        }
        _ => {
            let months = r.forms.held("freeze_pay", "months", cmd.num("months")?).round() as i32;
            let until = w.date.plus(months);
            w.country_mut(c).bureaus.freeze = (months > 0).then_some(until);
            (args! {"country" => home, "months" => months}, r.loud_freeze)
        }
    };
    let ended = kind == "freeze_pay" && w.country(c).bureaus.freeze.is_none();
    let key = if ended { "thaw".to_string() } else { kind.clone() };
    let cause = w.cause(Some(c), &format!("cause.state.{key}"), a.clone(), false);
    if kind == "inquiry" { w.impact(E::Group(c, GroupKind::PublicServants.i() as u8), r.inquiry_anger, 0.0, cause); }
    for (who, v, _) in check.losers { w.impact(who, v, 0.0, cause); }
    w.emit(Event::new(&format!("state.{key}"), loud).country(c).args(a.clone()).cause(cause));
    Ok(Outcome { cause: Some(cause), key: format!("result.state.{key}"), args: a, data: Value::Null })
}

pub fn candidates(w: &World, ctx: &Ctx, c: CountryId) -> Vec<Candidate> {
    let co = w.country(c);
    let b = &co.bureaus;
    let r = bureau_rules(ctx.data);
    let mut out = vec![];
    if b.months <= r.settle || (w.date.0 + 3 * c.0 as i32) % r.wish_every != 0 { return out; }
    let mut add = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("state.{action}"), params, key: format!("option.state.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let hot = co.services.pressure.scandal;
    let free = co.politics.regime.democratic();
    let turn = w.date.year();
    let ill = (0..7).filter(|k| b.desks[*k].inquiry.is_none_or(|q| w.date.months_since(q) > r.wish_rest)).min_by(|x, y| b.desks[*x].honest.total_cmp(&b.desks[*y].honest));
    if let Some(k) = ill {
        let need = r.wish_need[0] * hot + r.wish_need[1] * (logit(b.clean0) - logit(b.clean)).max(0.0) + r.wish_need[2] * (r.wish_need[3] - b.desks[k].honest).max(0.0);
        if need > r.wish_least { add("inquiry", json!({"body": DESKS[k], "_turn": turn}), "inquiry", args! {"body" => desk(k)}, &[("stability", r.wish_inquiry[0] * need), ("prestige", r.wish_inquiry[1] * need), ("wealth", r.wish_inquiry[2]), ("ideology", if free { r.wish_inquiry[3] * need } else { 0.0 })]); }
        let young = w.date.months_since(co.politics.government.since) < r.young;
        if k < staff::STAFFED && young && b.desks[k].honest < r.purge_if[0] && b.desks[k].swap < r.purge_if[1] && staff::merit(co, ctx.data) > r.purge_if[2] { add("purge", json!({"body": DESKS[k], "share": r.purge_share[0], "ground": "integrity", "_turn": turn}), "purge", args! {"body" => desk(k)}, &[("stability", r.wish_purge[0] * need), ("prestige", r.wish_purge[1]), ("ideology", if free { r.wish_purge[2] } else { 0.0 }), ("growth", r.wish_purge[3])]); }
    }
    let shaken = (r.shaken[0] - co.services.loyalty).max(0.0) + (r.shaken[1] - co.politics.legitimacy).max(0.0);
    if !free && shaken > r.shaken[2] && b.desks[POLICE].swap < r.shaken[3] { add("purge", json!({"body": "police", "share": r.purge_share[1], "ground": "loyalty", "_turn": turn}), "purge_loyal", args! {"body" => desk(POLICE)}, &[("survival", r.wish_loyal[0] * shaken), ("power", r.wish_loyal[1] * shaken), ("stability", r.wish_loyal[2])]); }
    let hole = (co.econ.m.spending - co.econ.m.revenue) / co.econ.m.gdp.max(1e-9);
    if b.freeze.is_none() && hole > r.hole[0] && b.strain < r.hole[1] && b.strike <= 0.0 { add("freeze_pay", json!({"months": r.freeze_months, "_turn": turn}), "freeze_pay", args! {}, &[("growth", r.wish_freeze[0] * (hole - r.hole[0])), ("stability", r.wish_freeze[1]), ("survival", if free { r.wish_freeze[2] } else { 0.0 })]); }
    if b.freeze.is_some() && b.strain > r.thaw_if { add("freeze_pay", json!({"months": 0, "_turn": turn}), "thaw", args! {}, &[("stability", r.wish_thaw[0] * b.strain), ("survival", r.wish_thaw[1])]); }
    out
}

use crate::{drive, overrun, rules::ActRules, start, stat::*, venture::*};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub const STRATEGIES: [&str; 7] = ["balanced", "industry", "digital", "health", "green", "space", "military"];

pub fn actions() -> Vec<ActionDef> {
    let num = |id: &str, unit: &str| param(id, ParamKind::number(unit));
    let fields = || param("field", ParamKind::Choice { options: TECH_FIELDS.iter().map(|s| s.to_string()).collect() });
    let act = |id: &str, secret: bool, p: Vec<ParamDef>| action(&format!("tech.{id}"), "tech", secret, p);
    vec![
        act("focus", false, vec![fields(), num("share", "share")]),
        act("strategy", false, vec![param("strategy", ParamKind::Choice { options: STRATEGIES.iter().map(|s| s.to_string()).collect() })]),
        act("program", false, vec![param("breakthrough", ParamKind::Text), num("budget", "gdp")]),
        act("project", false, vec![param("megaproject", ParamKind::Text), num("budget", "gdp")]),
        act("stop", false, vec![param("venture", ParamKind::Text)]),
        act("partner", false, vec![param("venture", ParamKind::Text), param("country", ParamKind::Country), num("share", "share")]),
        act("share", false, vec![param("country", ParamKind::Country), fields(), num("months", "months")]),
        act("license", false, vec![param("country", ParamKind::Country), fields(), num("months", "months")]),
        act("control", false, vec![param("country", ParamKind::Country), num("level", "level")]),
    ]
}

fn chosen(cmd: &Command) -> Result<usize, String> { field(cmd.str("field")?).ok_or("unknown field".into()) }
fn other(w: &World, d: &GameData, cmd: &Command) -> Result<CountryId, String> {
    let c = cmd.country(d, "country")?;
    if c == cmd.actor { return Err("choose another country".into()); }
    if at_war(w, cmd.actor, c) && cmd.action != "tech.control" { return Err("we are at war with this country".into()); }
    Ok(c)
}
pub fn at_war(w: &World, a: CountryId, b: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && ((x.attackers.contains(&a) && x.defenders.contains(&b)) || (x.attackers.contains(&b) && x.defenders.contains(&a)))) }
pub fn allied(w: &World, a: CountryId, b: CountryId) -> bool { [TreatyKind::Alliance, TreatyKind::DefensePact].into_iter().any(|k| w.diplomacy.treaty(a, b, k)) }
fn usd(c: &Country, x: f64) -> f64 { x / c.econ.m.fx.max(1e-9) }

fn wanted(w: &World, d: &GameData, cmd: &Command) -> Result<BTreeMap<String, f64>, String> {
    let c = w.country(cmd.actor);
    let mut now: Vec<f64> = TECH_FIELDS.iter().map(|k| c.tech.focus.get(*k).copied().unwrap_or(0.0)).collect();
    if let Some(o) = cmd.params.get("shares").and_then(Value::as_object) {
        for (k, x) in o { now[field(k).ok_or("unknown field")?] = x.as_f64().filter(|x| x.is_finite() && *x >= 0.0).ok_or("shares must be non-negative numbers")?; }
    } else if cmd.action == "tech.strategy" {
        let s = cmd.str("strategy")?;
        let st = crate::stat(d);
        let lean = st.r.act.strategies.get(s).ok_or("unknown strategy")?;
        now = { let f = start::focus(st, d, c); TECH_FIELDS.iter().map(|k| f[*k]).collect() };
        for (f, k) in &lean.0 { now[*f] *= k; }
    } else {
        let f = chosen(cmd)?;
        let x = crate::stat(d).r.forms.held("focus", "share", cmd.num("share")?);
        let rest: f64 = now.iter().sum::<f64>() - now[f];
        for (i, y) in now.iter_mut().enumerate() { *y = if i == f { x } else if rest > 1e-9 { *y / rest * (1.0 - x) } else { (1.0 - x) / (N - 1) as f64 }; }
    }
    let sum: f64 = now.iter().sum();
    if sum <= 1e-9 { return Err("at least one field must be funded".into()); }
    Ok(TECH_FIELDS.iter().zip(now).map(|(k, x)| (k.to_string(), x / sum)).collect())
}
fn moved(c: &Country, v: &BTreeMap<String, f64>) -> f64 { v.iter().map(|(k, x)| (x - c.tech.focus.get(k).copied().unwrap_or(0.0)).abs()).sum::<f64>() / 2.0 }
fn venture<'a>(c: &'a Country, id: &str) -> Result<&'a Venture, String> { c.tech.ventures.iter().find(|v| v.what == id).ok_or("we are not running such a programme".into()) }

fn stopped(rule: &ActRules, v: &Venture) -> f64 { rule.stop_feel[0] - rule.stop_feel[1] * v.progress }

pub fn agrees_partner(w: &World, d: &GameData, me: CountryId, to: CountryId, v: &Venture, share: f64) -> bool {
    let st = crate::stat(d);
    let rule = &st.r.act;
    let c = w.country(to);
    let yearly = usd(w.country(me), v.budget * w.country(me).econ.m.gdp) * share / (1.0 - share);
    let price = yearly / usd(c, c.econ.m.gdp).max(1e-9);
    let need = rule.partner_need[0] + rule.partner_need[1] * share + rule.partner_need[2] * price + if v.secret { rule.partner_need[3] } else { 0.0 } - if allied(w, me, to) { rule.partner_need[4] } else { 0.0 };
    let margin = terms(st, &v.what, v.mega).map_or(f64::MIN, |t| lead(c, &t.3));
    price < rule.partner_price && margin > rule.partner_lead && !c.tech.has(&v.what) && c.econ.x.funding >= rule.partner_funding && w.diplomacy.score(to, me) >= need
}
pub fn fee(w: &World, st: &Stat, seller: CountryId, buyer: CountryId, f: usize) -> f64 {
    let rule = &st.r.act;
    let gap = (w.country(seller).tech.year(TECH_FIELDS[f]) - w.country(buyer).tech.year(TECH_FIELDS[f])).max(0.0);
    let size = usd(w.country(buyer), w.country(buyer).econ.m.gdp);
    size * rule.fee * (gap / rule.fee_gap).sqrt().min(rule.fee_most) * (rule.fee_score[0] - rule.fee_score[1] * w.diplomacy.score(seller, buyer)).clamp(rule.fee_score[2], rule.fee_score[3]) * if MILITARY.contains(&f) { rule.fee_arms } else { 1.0 } / 12.0
}
pub fn agrees_license(w: &World, st: &Stat, seller: CountryId, buyer: CountryId, f: usize) -> bool {
    let rule = &st.r.act;
    let s = w.diplomacy.score(seller, buyer) + if allied(w, seller, buyer) { rule.license_ally } else { 0.0 };
    let need = if f == 13 { rule.license_need[0] } else if MILITARY.contains(&f) { rule.license_need[1] } else { rule.license_need[2] } + if w.progress.leader.get(TECH_FIELDS[f]) == Some(&seller) { rule.license_leader } else { 0.0 };
    s >= need && !w.country(seller).tech.controls.iter().any(|k| k.country == buyer && k.level > rule.license_control)
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let d = ctx.data;
    let st = crate::stat(d);
    let rule = &st.r.act;
    let me = cmd.actor;
    let c = w.country(me);
    if c.tech.level.is_empty() { return Err("no technology data".into()); }
    let mut p = Preview::default();
    let mut fx = |k: &str, v: f64| { p.effects.insert(k.into(), v); };
    match cmd.action.as_str() {
        "tech.focus" | "tech.strategy" => {
            let v = wanted(w, d, cmd)?;
            let m = moved(c, &v);
            if m < rule.focus_least { return Err("this allocation is already in force".into()); }
            fx("moved", m);
            p.cost.capital = rule.focus_capital[0] + rule.focus_capital[1] * m;
            if m > rule.warn_shake { p.warnings.push("warn.tech.shake_up".into()); }
            if c.policy(d.policy("spend_research")) < rule.warn_money { p.warnings.push("warn.tech.no_money".into()); }
        }
        "tech.program" | "tech.project" => {
            let mega = cmd.action == "tech.project";
            let id = cmd.str(if mega { "megaproject" } else { "breakthrough" })?;
            let budget = cmd.num("budget")?;
            if budget <= 0.0 { return Err("the amount must be positive".into()); }
            let budget = budget.min(st.r.forms.most("program", "budget"));
            let old = c.tech.ventures.iter().find(|v| v.what == id && v.mega == mega);
            if old.is_none() {
                if let Some(e) = blocked(w, d, me, id, mega) { return Err(e); }
                if c.tech.ventures.len() >= rule.ventures_most { return Err("we are already running as many programmes as we can oversee".into()); }
            }
            let (cost, months) = bill(w, d, me, id, mega).ok_or("unknown research programme")?;
            let (_, _, _, needs, prestige) = terms(st, id, mega).ok_or("unknown research programme")?;
            let margin = lead(c, &needs);
            let gdp = c.econ.m.gdp_real.max(1e-9);
            let done = old.map_or(0.0, |v| v.progress);
            let full = old.map_or(cost, |v| v.cost) * hurdle(&st.r.venture, margin);
            let time = ((1.0 - done) * full / (budget * gdp / 12.0)).max((1.0 - done) * months);
            fx("total", full * drive::deflator(c));
            fx("time_needed", time.ceil());
            if let Some(x) = st.overrun(id, mega).filter(|_| old.is_none()) {
                let shift = overrun::shift(st, c);
                fx("overrun_usual", x.mean(shift) - 1.0);
                fx("overrun_half", x.half_over(shift));
            }
            if margin.abs() * 12.0 >= rule.show_months { fx("margin", (margin * 12.0).round()); }
            fx("monthly", (budget * c.econ.m.gdp / 12.0).min(full / months * drive::deflator(c)));
            p.success = Some(odds(w, d, me, id, mega, old.map_or(0, |v| v.setbacks)));
            p.cost = Cost { capital: if old.is_some() { rule.program_capital[0] } else { rule.program_capital[1] + rule.program_capital[2] * prestige.min(rule.program_capital[3]) }, money: (budget * c.econ.m.gdp / 12.0).min(full / months * drive::deflator(c)), covert: 0.0 };
            if margin < 0.0 { p.warnings.push("warn.tech.too_early".into()); }
            if time > rule.warn_slow * months { p.warnings.push("warn.tech.too_slow".into()); }
            if budget > rule.warn_costly { p.warnings.push("warn.tech.costly".into()); }
            if !mega && w.country_ids().any(|o| o != me && w.country(o).tech.ventures.iter().any(|v| !v.mega && v.what == id && !v.secret)) { p.warnings.push("warn.tech.rivals".into()); }
            p.winners.push((E::Group(me, GroupKind::Professionals.i() as u8), rule.jobs_start, "why.tech.jobs".into()));
        }
        "tech.stop" => {
            let v = venture(c, cmd.str("venture")?)?;
            fx("spent", v.spent * drive::deflator(c));
            fx("progress", v.progress);
            p.cost.capital = rule.stop_capital[0] + rule.stop_capital[1] * v.progress;
            p.losers.push((E::Group(me, GroupKind::Professionals.i() as u8), stopped(rule, v), "why.tech.jobs".into()));
            for (o, _) in &v.partners { p.losers.push((E::Country(*o), rule.stop_score, "why.tech.partner_left".into())); }
            if v.progress > rule.warn_waste { p.warnings.push("warn.tech.waste".into()); }
        }
        "tech.partner" => {
            let v = venture(c, cmd.str("venture")?)?;
            let to = other(w, d, cmd)?;
            if v.partners.iter().any(|x| x.0 == to) { return Err("this country already takes part in the programme".into()); }
            let share = st.r.forms.held("partner", "share", cmd.num("share")?);
            if v.partners.iter().map(|x| x.1).sum::<f64>() + share > st.r.venture.help_most { return Err("partners already cover most of the cost".into()); }
            fx("share", share);
            p.success = Some(if agrees_partner(w, d, me, to, v, share) { 1.0 } else { 0.0 });
            p.cost.capital = rule.partner_capital;
            if v.secret && !allied(w, me, to) { p.warnings.push("warn.tech.leak".into()); }
        }
        "tech.share" => {
            let (to, f) = (other(w, d, cmd)?, chosen(cmd)?);
            let k = TECH_FIELDS[f];
            let gap = c.tech.year(k) - w.country(to).tech.year(k);
            if cmd.num("months")? > 0.0 && gap <= rule.gap_least { return Err("we have nothing to show them in this field".into()); }
            if gap.abs() * 12.0 >= rule.show_months { fx("gap", (gap * 12.0).round()); }
            p.cost.capital = if MILITARY.contains(&f) { rule.share_capital[0] } else { rule.share_capital[1] };
            if MILITARY.contains(&f) && !allied(w, me, to) { p.warnings.push("warn.tech.leak".into()); }
        }
        "tech.license" => {
            let (to, f) = (other(w, d, cmd)?, chosen(cmd)?);
            let k = TECH_FIELDS[f];
            let gap = w.country(to).tech.year(k) - c.tech.year(k);
            if gap <= rule.gap_least { return Err("they have no lead over us in this field".into()); }
            let monthly = fee(w, st, to, me, f) * c.econ.m.fx;
            if gap.abs() * 12.0 >= rule.show_months { fx("gap", (gap * 12.0).round()); }
            fx("monthly", monthly);
            p.success = Some(if agrees_license(w, st, to, me, f) { 1.0 } else { 0.0 });
            p.cost = Cost { capital: rule.license_capital, money: monthly, covert: 0.0 };
        }
        "tech.control" => {
            let to = other(w, d, cmd)?;
            let level = st.r.forms.held("control", "level", cmd.num("level")?);
            let now = c.tech.controls.iter().find(|k| k.country == to).map_or(0.0, |k| k.level);
            if (level - now).abs() < rule.control_step { return Err("this level of control is already in force".into()); }
            let before = drive::Ways::build(w, d).at(to, me);
            fx("access_before", before);
            fx("access_after", before * (1.0 - st.r.drive.control * level) / (1.0 - st.r.drive.control * now));
            p.cost.capital = rule.control_capital[0] + rule.control_capital[1] * (level - now).abs();
            if level > now {
                p.losers.push((E::Country(to), (now - level) * rule.control_score[0], "why.tech.control".into()));
                p.losers.push((E::Group(me, GroupKind::Entrepreneurs.i() as u8), rule.control_sales * (level - now), "why.tech.lost_sales".into()));
                if allied(w, me, to) { p.warnings.push("warn.tech.ally".into()); }
            }
        }
        _ => return Err(format!("unknown action {}", cmd.action)),
    }
    Ok(p)
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let d = ctx.data;
    let p = preview(w, ctx, cmd)?;
    let st = crate::stat(d);
    let rule = &st.r.act;
    let me = cmd.actor;
    let id = cmd.action.trim_start_matches("tech.");
    let date = w.date;
    let done = |key: &str, a: Args, cause: CauseId| Ok(Outcome { args: a, ..Outcome::ok(&format!("result.tech.{key}"), cause) });
    match id {
        "focus" | "strategy" => {
            let v = wanted(w, d, cmd)?;
            let m = moved(w.country(me), &v);
            let best = v.iter().max_by(|a, b| a.1.total_cmp(b.1)).map(|x| format!("#tech.field.{}", x.0)).unwrap_or_default();
            let a = args! {"country" => E::Country(me), "field" => best};
            w.country_mut(me).tech.focus = v;
            let cause = w.cause(Some(me), "cause.tech.focus", a.clone(), false);
            w.impact(E::Group(me, GroupKind::Professionals.i() as u8), rule.focus_feel * m, 0.0, cause);
            done("focus", a, cause)
        }
        "program" | "project" => {
            let mega = id == "project";
            let what = cmd.str(if mega { "megaproject" } else { "breakthrough" })?.to_string();
            let budget = cmd.num("budget")?.min(st.r.forms.most("program", "budget"));
            let a = args! {"country" => E::Country(me), "what" => title(&what, mega)};
            if let Some(v) = w.country_mut(me).tech.ventures.iter_mut().find(|v| v.what == what && v.mega == mega) {
                v.budget = budget;
                let secret = v.secret;
                let cause = w.cause(Some(me), "cause.tech.budget", a.clone(), secret);
                return done("budget", a, cause);
            }
            let secret = !mega && st.find(&what).is_some_and(|b| b.secret);
            let (_, _, _, _, prestige) = terms(st, &what, mega).ok_or("unknown research programme")?;
            let (cost, _) = bill(w, d, me, &what, mega).ok_or("unknown research programme")?;
            let mut rng = ctx.rng("tech.cost", me.0 as u64 * 1000 + w.country(me).tech.ventures.len() as u64);
            let hidden = cost * st.overrun(&what, mega).unwrap_or_default().at(rng.normal() + overrun::shift(st, w.country(me)));
            let cause = w.cause(Some(me), if mega { "cause.tech.project" } else { "cause.tech.program" }, a.clone(), secret);
            w.country_mut(me).tech.ventures.push(Venture { what, mega, since: date, budget, cost, hidden, spent: 0.0, progress: 0.0, monthly: 0.0, setbacks: 0, secret, partners: vec![], cause });
            w.impact(E::Group(me, GroupKind::Professionals.i() as u8), rule.jobs_start, 0.0, cause);
            let e = informed(w, st, me, secret, Event::new(if mega { "tech.project" } else { "tech.program" }, rule.loud_start[0] + rule.loud_start[1] * prestige.min(rule.loud_start[2])).country(me).cause(cause).args(a.clone()));
            w.emit(e);
            done(id, a, cause)
        }
        "stop" => {
            let what = cmd.str("venture")?.to_string();
            let v = venture(w.country(me), &what)?.clone();
            let a = args! {"country" => E::Country(me), "what" => title(&what, v.mega), "percent" => (v.progress * 100.0).round() as i64};
            w.country_mut(me).tech.ventures.retain(|x| x.what != what);
            let cause = w.cause(Some(me), "cause.tech.stop", a.clone(), v.secret);
            w.impact(E::Group(me, GroupKind::Professionals.i() as u8), stopped(rule, &v), 0.0, cause);
            for (o, _) in &v.partners { w.diplomacy.add_score(me, *o, rule.stop_score); }
            let e = informed(w, st, me, v.secret, Event::new("tech.stopped", rule.loud_stop[0] + rule.loud_stop[1] * v.progress).country(me).cause(cause).args(a.clone()));
            w.emit(e);
            done(id, a, cause)
        }
        "partner" => {
            let what = cmd.str("venture")?.to_string();
            let to = cmd.country(d, "country")?;
            let share = st.r.forms.held("partner", "share", cmd.num("share")?);
            let v = venture(w.country(me), &what)?.clone();
            let a = args! {"country" => E::Country(me), "partner" => E::Country(to), "what" => title(&what, v.mega)};
            let cause = w.cause(Some(me), "cause.tech.partner", a.clone(), v.secret);
            if p.success != Some(1.0) { return done("partner_refused", a, cause); }
            if let Some(x) = w.country_mut(me).tech.ventures.iter_mut().find(|x| x.what == what) { x.partners.push((to, share)); }
            w.diplomacy.add_score(me, to, rule.partner_score);
            let e = informed(w, st, me, v.secret, Event::new("tech.partner", rule.loud_partner).country(me).country(to).cause(cause).args(a.clone()));
            w.emit(e);
            done(id, a, cause)
        }
        "share" | "license" => {
            let to = cmd.country(d, "country")?;
            let f = chosen(cmd)?;
            let k = TECH_FIELDS[f].to_string();
            let months = st.r.forms.held("share", "months", cmd.num("months")?).round() as i32;
            let (from, by) = if id == "share" { (me, to) } else { (to, me) };
            let a = args! {"country" => E::Country(from), "to" => E::Country(by), "field" => format!("#tech.field.{k}")};
            let secret = MILITARY.contains(&f);
            let cause = w.cause(Some(me), &format!("cause.tech.{id}"), a.clone(), secret);
            if id == "license" && p.success != Some(1.0) { return done("license_refused", a, cause); }
            let had = w.country(by).tech.licences.iter().any(|l| l.from == from && l.field == k);
            w.country_mut(by).tech.licences.retain(|l| !(l.from == from && l.field == k));
            if months == 0 {
                if had { w.diplomacy.add_score(me, to, rule.share_end_score); }
                return done("share_end", a, cause);
            }
            let monthly = if id == "license" { fee(w, st, from, by, f) } else { 0.0 };
            w.country_mut(by).tech.licences.push(Licence { from, field: k, until: date.plus(months), monthly });
            if !had { w.diplomacy.add_score(me, to, if id == "share" { if secret { rule.share_score[0] } else { rule.share_score[1] } } else { rule.share_score[2] }); }
            let loud = id == "share" || (w.country(me).full() && w.country(to).full()) || [me, to].iter().any(|c| w.country(*c).played());
            if had || !loud { return done(id, a, cause); }
            let e = informed(w, st, me, secret, Event::new(&format!("tech.{id}"), if id == "share" { rule.loud_share[0] } else { rule.loud_share[1] }).country(from).country(by).cause(cause).args(a.clone()));
            w.emit(e);
            done(id, a, cause)
        }
        _ => {
            let to = cmd.country(d, "country")?;
            let level = st.r.forms.held("control", "level", cmd.num("level")?);
            let now = w.country(me).tech.controls.iter().find(|k| k.country == to).map_or(0.0, |k| k.level);
            let a = args! {"country" => E::Country(me), "to" => E::Country(to)};
            let up = level > now;
            let cause = w.cause(Some(me), if up { "cause.tech.control" } else { "cause.tech.control_eased" }, a.clone(), false);
            let t = &mut w.country_mut(me).tech;
            t.controls.retain(|k| k.country != to);
            if level > rule.control_step { t.controls.push(TechControl { country: to, level, since: date, cause }); }
            if up { for u in [me, to] { let o = if u == me { to } else { me }; w.country_mut(u).tech.licences.retain(|l| l.from != o || level < rule.control_cuts); } }
            w.diplomacy.add_score(me, to, (now - level) * if up { rule.control_score[0] } else { rule.control_score[1] });
            if up { w.impact(E::Group(me, GroupKind::Entrepreneurs.i() as u8), rule.control_sales * (level - now), 0.0, cause); }
            w.emit(Event::new(if up { "tech.control" } else { "tech.control_eased" }, if up { rule.loud_control[0] + rule.loud_control[1] * (level - now) } else { rule.loud_control[2] }).country(me).country(to).cause(cause).args(a.clone()));
            done(if up { "control" } else { "control_eased" }, a, cause)
        }
    }
}

pub fn licences(w: &mut World, st: &Stat) {
    let rule = &st.r.act;
    let now = w.date;
    for c in w.country_ids() {
        if w.country(c).tech.licences.is_empty() { continue; }
        let list = std::mem::take(&mut w.country_mut(c).tech.licences);
        let mut keep = vec![];
        for l in list {
            if l.until < now || at_war(w, c, l.from) { continue; }
            if l.monthly > 0.0 {
                let a = w.country_mut(c);
                let sum = l.monthly * a.econ.m.fx;
                let sent = a.econ.ledger.pay(a.econ.gov, a.econ.fx_dealer, sum, Flow::ForeignAid);
                a.econ.x.enter("technology", -sent, Flow::ForeignAid);
                if sent < rule.licence_broke * sum { continue; }
                let dollars = sent / a.econ.m.fx.max(1e-9);
                let b = w.country_mut(l.from);
                let got = b.econ.ledger.pay(b.econ.fx_dealer, b.econ.gov, dollars * b.econ.m.fx, Flow::ForeignAid);
                b.econ.x.enter("technology", got, Flow::ForeignAid);
            }
            keep.push(l);
        }
        w.country_mut(c).tech.licences = keep;
    }
}

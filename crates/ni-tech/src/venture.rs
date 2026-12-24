use crate::{drive, start::*, stat::*};
use ni_core::prelude::*;
use EntityRef as E;

pub const EARLY: f64 = 5.0;
pub const KEEP: f64 = 0.92;

pub fn dollars(year: i32) -> f64 {
    let v = [(1936.0, 0.043), (1950.0, 0.075), (1962.0, 0.094), (1970.0, 0.121), (1980.0, 0.256), (1992.0, 0.436), (2000.0, 0.535), (2008.0, 0.668), (2014.0, 0.735), (2022.0, 0.91), (2027.0, 1.0)];
    let y = year as f64;
    if y <= v[0].0 { return v[0].1; }
    v.windows(2).find(|p| y <= p[1].0).map_or(1.0, |p| p[0].1 + (p[1].1 - p[0].1) * (y - p[0].0) / (p[1].0 - p[0].0))
}
pub fn title(id: &str, mega: bool) -> Value { json!(format!("#tech.{}.{id}", if mega { "mega" } else { "break" })) }
pub fn level(c: &Country) -> [f64; N] { TECH_FIELDS.map(|k| c.tech.year(k)) }
pub fn lead(c: &Country, needs: &[(usize, f64)]) -> f64 { let l = level(c); needs.iter().map(|(f, y)| l[*f] - y).fold(f64::MAX, f64::min) }
pub fn known(w: &World, c: CountryId, id: &str) -> bool { w.countries.iter().any(|x| x.id != c && x.tech.has(id) && w.diplomacy.score(c, x.id) > -80.0) }
pub fn terms(st: &Stat, id: &str, mega: bool) -> Option<(f64, f64, f64, Vec<(usize, f64)>, f64)> {
    if mega { st.mega(id).map(|m| (m.cost, m.months, m.risk, m.needs.clone(), m.prestige)) } else { st.find(id).map(|b| (b.cost, b.months, b.risk, b.needs.clone(), b.prestige)) }
}
pub fn bill(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool) -> Option<(f64, f64)> {
    let (cost, months, ..) = terms(crate::stat(d), id, mega)?;
    let copy = if !mega && known(w, me, id) { 0.55 } else { 1.0 };
    Some((cost * dollars(d.start) * price(&d.countries[me.i()]) * copy, (months * if copy < 1.0 { 0.75 } else { 1.0 }).max(12.0)))
}
pub fn obstacle(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool) -> Option<(&'static str, String, f64)> {
    let st = crate::stat(d);
    let t = &w.country(me).tech;
    let Some((_, _, _, needs, _)) = terms(st, id, mega) else { return Some(("unknown", String::new(), 0.0)) };
    if t.has(id) || t.built.contains_key(id) { return Some(("owned", String::new(), 0.0)); }
    if let Some(a) = st.find(id).filter(|_| !mega).and_then(|b| b.after.iter().find(|a| !t.has(a))) { return Some(("after", format!("tech.break.{a}"), 0.0)); }
    let l = level(w.country(me));
    let (f, m) = needs.iter().map(|(f, y)| (*f, l[*f] - y)).min_by(|a, b| a.1.total_cmp(&b.1))?;
    (m < -EARLY).then(|| ("weak", format!("tech.field.{}", TECH_FIELDS[f]), (-m).ceil()))
}
pub fn blocked(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool) -> Option<String> {
    let (k, what, n) = obstacle(w, d, me, id, mega)?;
    let what = d.text(&w.settings.lang, &what);
    Some(match k { "after" => format!("we need this first: {what}"), "weak" => format!("the field “{what}” is too weak: {n:.0} years of development short"), "owned" => "we already have this".into(), _ => "unknown research programme".into() })
}
pub fn hurdle(margin: f64) -> f64 { 1.0 + 0.13 * (-margin).clamp(0.0, EARLY + 2.0) }
pub fn odds(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool, setbacks: u32) -> f64 {
    let Some((_, _, risk, needs, _)) = terms(crate::stat(d), id, mega) else { return 0.0 };
    let c = w.country(me);
    let calm = 1.25 - 0.5 * c.politics.stability.clamp(0.0, 1.0);
    let copy = if !mega && known(w, me, id) { 0.65 } else { 1.0 };
    (1.0 - risk * copy * calm * 0.7f64.powi(setbacks as i32) * (-lead(c, &needs).max(0.0) / 9.0).exp()).clamp(0.05, 0.99)
}

pub fn pay(w: &mut World, c: CountryId, amount: f64) -> f64 {
    if amount <= 0.0 || !amount.is_finite() { return 0.0; }
    let co = w.country_mut(c);
    let Country { regions, econ, .. } = co;
    let k = GroupKind::Professionals.i();
    let (minds, firms) = regions.iter().filter(|r| r.occupied_by.is_none()).fold((1e-9, 1e-9), |a, r| (a.0 + r.groups[k].size, a.1 + r.econ.gdp_y.max(0.0)));
    let mut paid = 0.0;
    for r in regions.iter_mut().filter(|r| r.occupied_by.is_none()) {
        let x = econ.ledger.pay(econ.gov, r.groups[k].acc, amount * 0.45 * r.groups[k].size / minds, Flow::Program);
        r.econ.other_income[k] += x;
        paid += x;
        if let Some(a) = r.econ.small_acc { paid += econ.ledger.pay(econ.gov, a, amount * 0.55 * r.econ.gdp_y.max(0.0) / firms, Flow::Program); }
    }
    if paid > 0.0 { econ.x.month_budget.push(("technology".into(), -paid)); }
    paid
}
fn feel(w: &mut World, c: CountryId, x: f64, cause: CauseId) {
    for g in 0..10 { w.impact(E::Group(c, g), x * if g == GroupKind::Professionals.i() as u8 || g == GroupKind::Students.i() as u8 { 1.3 } else { 1.0 }, 0.0, cause); }
    w.impact(E::Country(c), x, 0.0, cause);
}
pub fn informed(w: &World, c: CountryId, secret: bool, e: Event) -> Event {
    if !secret { return e; }
    e.secret(w.country_ids().filter(|x| *x == c || w.country(*x).services.intel.get(c.i()).copied().unwrap_or(0.2) > 0.55).collect())
}
fn notable(c: &Country) -> bool { c.full() || c.controller != Controller::Algorithm }

struct Finish { country: CountryId, id: String, mega: bool, over: f64, cause: CauseId, partners: Vec<(CountryId, f64)> }

pub fn month(w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let st = crate::stat(d);
    let mut finished: Vec<Finish> = vec![];
    for me in w.country_ids() {
        let n = w.country(me).tech.ventures.len();
        if n == 0 { continue; }
        let mut rng = ctx.rng("tech.venture", me.0 as u64);
        for i in 0..n {
            let v = w.country(me).tech.ventures[i].clone();
            let Some((_, months, risk, needs, prestige)) = terms(st, &v.what, v.mega) else { continue };
            let c = w.country(me);
            let margin = lead(c, &needs);
            let (gdp, scale) = (c.econ.m.gdp, drive::deflator(c));
            let funding = if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) } else { 1.0 };
            let truth = v.hidden * hurdle(margin);
            let help: f64 = v.partners.iter().map(|p| p.1).sum::<f64>().min(0.8);
            let left = (1.0 - v.progress).max(0.0).min(1.0 / months.max(1.0)) * truth;
            let ours = (v.budget * gdp / 12.0 * funding).min(left * (1.0 - help) * scale);
            let paid = pay(w, me, ours) / scale;
            let mut got = paid;
            for (p, share) in &v.partners {
                let (c, x) = (w.country(*p), paid * share / (1.0 - help).max(0.2));
                let k = price(&d.countries[p.i()]) / price(&d.countries[me.i()]) * drive::deflator(c);
                let sum = (x * k).min(0.004 * c.econ.m.gdp / 12.0);
                got += pay(w, *p, sum) / k.max(1e-9);
            }
            let cap = if margin < 0.0 { KEEP } else { 1.0 };
            let before = v.progress;
            let after = (before + got / truth.max(1e-9)).min(cap.max(before));
            let what = title(&v.what, v.mega);
            let a = args! {"country" => E::Country(me), "what" => what.clone()};
            {
                let x = &mut w.country_mut(me).tech.ventures[i];
                x.progress = after;
                x.spent += paid;
                x.monthly = paid * scale;
            }
            let show = notable(w.country(me));
            let c_human = w.country(me).controller != Controller::Algorithm;
            for (mark, share) in [(0.25, 0.4), (0.5, 0.7), (0.75, 1.0)] {
                if before < mark && after >= mark {
                    let guess = v.cost + (v.hidden - v.cost) * share;
                    let jump = guess / v.cost.max(1e-9) - 1.0;
                    w.country_mut(me).tech.ventures[i].cost = guess;
                    if jump > 0.08 {
                        if show && (jump > 0.3 || c_human) { let e = Event::new("tech.overrun", 26.0 + 20.0 * jump.min(1.0)).country(me).cause(v.cause).args(args! {"country" => E::Country(me), "what" => what.clone(), "percent" => (jump * 100.0).round() as i64}); let e = informed(w, me, v.secret, e); w.emit(e); }
                        if !v.secret { w.impact(E::Country(me), -0.1 * jump.min(1.0), 0.0, v.cause); w.impact(E::Group(me, GroupKind::MiddleClass.i() as u8), -0.12 * jump.min(1.0), 0.0, v.cause); }
                    }
                }
            }
            let rough = needs.iter().any(|(f, _)| matches!(TECH_FIELDS[*f], "space" | "missiles" | "nuclear" | "air"));
            if rough && paid > 0.0 && after > 0.15 && after < 1.0 && rng.chance(0.012 * risk / 0.35 * (-margin.max(0.0) / 8.0).exp()) {
                let lost = rng.range(0.03, 0.12);
                w.country_mut(me).tech.ventures[i].progress = (after - lost).max(0.0);
                let cause = w.cause(Some(me), "cause.tech.accident", a.clone(), v.secret);
                if show { let e = informed(w, me, v.secret, Event::new("tech.accident", 36.0 + 10.0 * prestige.min(2.0)).country(me).cause(cause).args(a.clone())); w.emit(e); }
                if !v.secret { feel(w, me, -0.06, cause); }
                continue;
            }
            if after >= 1.0 - 1e-9 && margin >= 0.0 {
                if v.mega || rng.chance(odds(w, d, me, &v.what, v.mega, v.setbacks)) {
                    finished.push(Finish { country: me, id: v.what.clone(), mega: v.mega, over: margin + rng.f() * 0.5, cause: v.cause, partners: v.partners.clone() });
                } else {
                    let x = &mut w.country_mut(me).tech.ventures[i];
                    x.setbacks += 1;
                    x.progress = rng.range(0.62, 0.86);
                    if show { let e = informed(w, me, v.secret, Event::new("tech.setback", 30.0 + 12.0 * prestige.min(2.0)).country(me).cause(v.cause).args(a.clone())); w.emit(e); }
                    if !v.secret { feel(w, me, -0.03 - 0.03 * prestige.min(2.0), v.cause); }
                }
            }
        }
    }
    finished.sort_by(|a, b| a.id.cmp(&b.id).then(b.over.total_cmp(&a.over)).then(a.country.cmp(&b.country)));
    for f in finished {
        w.country_mut(f.country).tech.ventures.retain(|v| !(v.what == f.id && v.mega == f.mega));
        if f.mega { built(w, st, &f); } else {
            grant(w, d, f.country, &f.id, f.cause);
            for (p, _) in &f.partners { if !w.country(*p).tech.has(&f.id) { grant(w, d, *p, &f.id, f.cause); } }
        }
        for (p, _) in &f.partners { w.diplomacy.add_score(f.country, *p, 3.0); }
    }
    discover(w, ctx, st);
    adopt(w, st);
}
fn built(w: &mut World, st: &Stat, f: &Finish) {
    let Some(m) = st.mega(&f.id) else { return };
    let date = w.date;
    let what = title(&f.id, true);
    for (who, share) in std::iter::once((f.country, 1.0)).chain(f.partners.iter().map(|p| (p.0, 0.5))) {
        let t = &mut w.country_mut(who).tech;
        if share >= 1.0 { t.built.insert(f.id.clone(), date); }
        t.prestige += m.prestige * share;
        for (k, x) in &m.boost { *t.level.entry(TECH_FIELDS[*k].into()).or_insert(2000.0) += x * share; }
    }
    let cause = w.cause(Some(f.country), "cause.tech.project_done", args! {"country" => E::Country(f.country), "what" => what.clone()}, false);
    feel(w, f.country, 0.08 + 0.1 * m.prestige.min(1.5), cause);
    if notable(w.country(f.country)) { w.emit(Event::new("tech.project_done", 34.0 + 18.0 * m.prestige.min(1.5)).country(f.country).cause(cause).args(args! {"country" => E::Country(f.country), "what" => what})); }
}

pub fn grant(w: &mut World, d: &GameData, c: CountryId, id: &str, from: CauseId) {
    let st = crate::stat(d);
    let Some(b) = st.find(id) else { return };
    let date = w.date;
    if w.country(c).tech.has(id) { return; }
    let first = !w.progress.firsts.contains_key(id);
    let t = &mut w.country_mut(c).tech;
    t.done.insert(id.into(), date);
    t.ventures.retain(|v| v.mega || v.what != id);
    t.prestige += b.prestige * if first { 1.0 } else { 0.35 };
    for (f, _) in &b.needs { *t.level.entry(TECH_FIELDS[*f].into()).or_insert(2000.0) += if first { 0.4 } else { 0.25 }; }
    if id == "atomic_bomb" { let m = &mut w.country_mut(c).military; if m.nukes == 0 { m.nuke_program = m.nuke_program.max(0.9); } }
    let what = title(id, false);
    let base = args! {"country" => E::Country(c), "what" => what.clone()};
    let secret = b.secret && id != "atomic_bomb" && id != "hydrogen_bomb";
    if !first {
        let shown = notable(w.country(c)) && (b.prestige >= 0.35 || b.secret);
        if shown { let e = informed(w, c, secret, Event::new("tech.follow", 26.0 + 20.0 * b.prestige.min(1.5)).country(c).cause(from).args(base)); w.emit(e); }
        if !secret { let cause = w.cause(Some(c), "cause.tech.follow", args! {"country" => E::Country(c), "what" => what}, false); feel(w, c, 0.05 + 0.08 * b.prestige.min(2.0), cause); }
        return;
    }
    w.progress.firsts.insert(id.into(), First { country: c, date });
    let race = st.race_of(id);
    let last = race.is_some_and(|r| r.stages.last().is_some_and(|s| s == id));
    if let Some(r) = race.filter(|_| last) { w.progress.races.entry(r.id.clone()).or_insert(First { country: c, date }); }
    let cause = w.cause(Some(c), "cause.tech.first", base.clone(), secret);
    let how = (34.0 + 24.0 * b.prestige.min(1.7) + if last { 10.0 } else { 0.0 }).min(92.0);
    let mut a = base;
    if let Some(r) = race { a.insert("race".into(), json!(format!("#tech.race.{}", r.id))); }
    let key = if last { "tech.race_won" } else if race.is_some() { "tech.race_step" } else { "tech.first" };
    let e = informed(w, c, secret, Event::new(key, how).country(c).cause(cause).args(a.clone()));
    w.emit(e);
    if secret { return; }
    let glory = b.prestige.min(3.0) * if race.is_some() { 1.0 } else { 0.7 };
    feel(w, c, (0.05 + 0.16 * glory).min(0.55), cause);
    for o in w.country_ids().filter(|x| *x != c).collect::<Vec<_>>() {
        let s = w.diplomacy.score(c, o);
        if s > -30.0 { w.diplomacy.add_score(c, o, 1.2 * glory * (1.0 + s / 100.0)); }
        if w.country(o).tech.ventures.iter().any(|v| !v.mega && v.what == id) {
            let lost = w.cause(Some(o), "cause.tech.beaten", args! {"country" => E::Country(o), "winner" => E::Country(c), "what" => what.clone()}, false);
            feel(w, o, -(0.03 + 0.07 * glory), lost);
            if notable(w.country(o)) { w.emit(Event::new("tech.beaten", (28.0 + 12.0 * glory).min(58.0)).country(o).country(c).cause(lost).args(args! {"country" => E::Country(o), "winner" => E::Country(c), "what" => what.clone()})); }
        }
    }
}
fn discover(w: &mut World, ctx: &Ctx, st: &Stat) {
    let front = drive::table(w);
    for (n, b) in st.breaks.iter().enumerate() {
        if b.kind != "civil" || w.progress.firsts.contains_key(&b.id) { continue; }
        let mut list: Vec<(f64, CountryId)> = w.countries.iter().filter(|c| b.after.iter().all(|a| c.tech.has(a))).filter_map(|c| {
            let m = margin(&front[c.id.i()], b);
            if m < 0.0 { return None; }
            let push = b.needs.iter().map(|(f, _)| c.tech.pace.get(TECH_FIELDS[*f]).map_or(0.0, |p| p[1])).sum::<f64>() / b.needs.len().max(1) as f64;
            Some((0.012 * push.min(1.5).powi(2) * (1.0 + 0.6 * m), c.id))
        }).collect();
        if list.is_empty() { continue; }
        let mut rng = ctx.rng("tech.discover", n as u64);
        let all: f64 = list.iter().map(|x| x.0).sum();
        if !rng.chance(all.min(0.5)) { continue; }
        list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let Some(i) = rng.weighted(&list.iter().map(|x| x.0).collect::<Vec<_>>()) else { continue };
        let c = list[i].1;
        let cause = w.cause(Some(c), "cause.tech.private", args! {"country" => E::Country(c), "what" => title(&b.id, false)}, false);
        grant(w, ctx.data, c, &b.id, cause);
    }
}
fn adopt(w: &mut World, st: &Stat) {
    let (date, start) = (w.date, w.settings.start);
    for c in w.country_ids() {
        if w.country(c).military.nukes == 0 || w.country(c).tech.has("atomic_bomb") { continue; }
        w.country_mut(c).tech.done.insert("atomic_bomb".into(), date);
        w.country_mut(c).tech.ventures.retain(|v| v.what != "atomic_bomb");
        w.progress.firsts.entry("atomic_bomb".into()).or_insert(First { country: c, date });
    }
    if date.0 % 3 != 0 { return; }
    let all = drive::table(w);
    let mut news = vec![];
    for b in &st.breaks {
        let Some(f) = w.progress.firsts.get(&b.id) else { continue };
        if b.lag.is_none() || date.months_since(f.date) < 12 { continue; }
        for c in &mut w.countries {
            if c.tech.has(&b.id) || !spreads(b, margin(&all[c.id.i()], b)) { continue; }
            c.tech.done.insert(b.id.clone(), date);
            c.tech.ventures.retain(|v| v.mega || v.what != b.id);
            if c.full() && f.date >= start && date.months_since(f.date) < 60 && b.prestige >= 0.2 { news.push((c.id, b.id.clone())); }
        }
    }
    for (c, id) in news { w.emit(Event::new("tech.adopted", 17.0).country(c).args(args! {"country" => E::Country(c), "what" => title(&id, false)})); }
}

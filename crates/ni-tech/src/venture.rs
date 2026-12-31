use crate::{drive, theft, rules::VentureRules, start::*, stat::*};
use ni_core::prelude::*;
use EntityRef as E;

pub fn dollars(d: &GameData, year: i32) -> f64 {
    let v = &crate::stat(d).r.venture.dollars;
    let y = year as f64;
    if y <= v[0][0] { return v[0][1]; }
    v.windows(2).find(|p| y <= p[1][0]).map_or(1.0, |p| p[0][1] + (p[1][1] - p[0][1]) * (y - p[0][0]) / (p[1][0] - p[0][0]))
}
pub fn title(id: &str, mega: bool) -> Value { json!(format!("#tech.{}.{id}", if mega { "mega" } else { "break" })) }
pub fn level(c: &Country) -> [f64; N] { TECH_FIELDS.map(|k| c.tech.year(k)) }
pub fn lead(c: &Country, needs: &[(usize, f64)]) -> f64 { let l = level(c); needs.iter().map(|(f, y)| l[*f] - y).fold(f64::MAX, f64::min) }
pub fn known(w: &World, st: &Stat, c: CountryId, id: &str) -> bool {
    let Some(b) = st.find(id) else { return false };
    w.countries.iter().any(|x| x.id != c && x.tech.has(id) && if b.secret { shown(w, c, x.id, b) || theft::shown(w, c, x.id, &b.needs) } else { w.diplomacy.score(c, x.id) > st.r.venture.known_score })
}
fn shown(w: &World, c: CountryId, holder: CountryId, b: &Break) -> bool { w.country(c).tech.licences.iter().any(|l| l.from == holder && l.until >= w.date && b.needs.iter().any(|(f, _)| TECH_FIELDS[*f] == l.field)) }
pub fn terms(st: &Stat, id: &str, mega: bool) -> Option<(f64, f64, f64, Vec<(usize, f64)>, f64)> {
    if mega { st.mega(id).map(|m| (m.cost, m.months, m.risk, m.needs.clone(), m.prestige)) } else { st.find(id).map(|b| (b.cost, b.months, b.risk, b.needs.clone(), b.prestige)) }
}
pub fn bill(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool) -> Option<(f64, f64)> {
    let st = crate::stat(d);
    let rule = &st.r.venture;
    let (cost, months, ..) = terms(st, id, mega)?;
    let copy = if !mega && known(w, st, me, id) { rule.copy_cost } else { 1.0 };
    Some((cost * dollars(d, d.start) * price(st, &d.countries[me.i()]) * copy, (months * if copy < 1.0 { rule.copy_time } else { 1.0 }).max(rule.least_months)))
}
pub fn obstacle(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool) -> Option<(&'static str, String, f64)> {
    let st = crate::stat(d);
    let t = &w.country(me).tech;
    let Some((_, _, _, needs, _)) = terms(st, id, mega) else { return Some(("unknown", String::new(), 0.0)) };
    if t.has(id) || t.built.contains_key(id) { return Some(("owned", String::new(), 0.0)); }
    if let Some(a) = st.find(id).filter(|_| !mega).and_then(|b| b.after.iter().find(|a| !t.has(a))) { return Some(("after", format!("tech.break.{a}"), 0.0)); }
    let l = level(w.country(me));
    let (f, m) = needs.iter().map(|(f, y)| (*f, l[*f] - y)).min_by(|a, b| a.1.total_cmp(&b.1))?;
    (m < -st.r.venture.early).then(|| ("weak", format!("tech.field.{}", TECH_FIELDS[f]), (-m).ceil()))
}
pub fn blocked(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool) -> Option<String> {
    let (k, what, n) = obstacle(w, d, me, id, mega)?;
    let what = d.text(&w.settings.lang, &what);
    Some(match k { "after" => format!("we need this first: {what}"), "weak" => format!("the field “{what}” is too weak: {n:.0} years of development short"), "owned" => "we already have this".into(), _ => "unknown research programme".into() })
}
pub fn hurdle(rule: &VentureRules, margin: f64) -> f64 { 1.0 + rule.hurdle * (-margin).clamp(0.0, rule.early + rule.hurdle_over) }
pub fn odds(w: &World, d: &GameData, me: CountryId, id: &str, mega: bool, setbacks: u32) -> f64 {
    let st = crate::stat(d);
    let rule = &st.r.venture;
    let Some((_, _, risk, needs, _)) = terms(st, id, mega) else { return 0.0 };
    let c = w.country(me);
    let calm = rule.calm[0] - rule.calm[1] * c.politics.stability.clamp(0.0, 1.0);
    let copy = if !mega && known(w, st, me, id) { rule.copy_risk } else { 1.0 };
    (1.0 - risk * copy * calm * rule.setback.powi(setbacks as i32) * (-lead(c, &needs).max(0.0) / rule.lead_years).exp()).clamp(rule.odds[0], rule.odds[1])
}

pub fn pay(w: &mut World, rule: &VentureRules, c: CountryId, amount: f64) -> f64 {
    if amount <= 0.0 || !amount.is_finite() { return 0.0; }
    let co = w.country_mut(c);
    let Country { regions, econ, .. } = co;
    let k = GroupKind::Professionals.i();
    let (minds, firms) = regions.iter().filter(|r| r.occupied_by.is_none()).fold((1e-9, 1e-9), |a, r| (a.0 + r.groups[k].size, a.1 + r.econ.gdp_y.max(0.0)));
    let mut paid = 0.0;
    for r in regions.iter_mut().filter(|r| r.occupied_by.is_none()) {
        let x = econ.ledger.pay(econ.gov, r.groups[k].acc, amount * rule.paid[0] * r.groups[k].size / minds, Flow::Program);
        r.econ.other_income[k] += x;
        paid += x;
        if let Some(a) = r.econ.small_acc { paid += econ.ledger.pay(econ.gov, a, amount * rule.paid[1] * r.econ.gdp_y.max(0.0) / firms, Flow::Program); }
    }
    if paid > 0.0 { econ.x.enter("technology", -paid, Flow::Program); }
    paid
}
fn feel(w: &mut World, rule: &VentureRules, c: CountryId, x: f64, cause: CauseId) {
    for g in 0..10 { w.impact(E::Group(c, g), x * if g == GroupKind::Professionals.i() as u8 || g == GroupKind::Students.i() as u8 { rule.feel_learned } else { 1.0 }, 0.0, cause); }
    w.impact(E::Country(c), x, 0.0, cause);
}
pub fn informed(w: &World, st: &Stat, c: CountryId, secret: bool, e: Event) -> Event {
    if !secret { return e; }
    let rule = &st.r.venture;
    e.secret(w.country_ids().filter(|x| *x == c || w.country(*x).services.intel.get(c.i()).copied().unwrap_or(rule.intel_none) > rule.intel_sees).collect())
}
fn notable(c: &Country) -> bool { c.full() || c.played() }

pub fn paid_out(c: &Country) -> f64 { if c.econ.x.funding > 0.0 { c.econ.x.funding.min(1.0) * saved(c) } else { 1.0 } }
pub fn saved(c: &Country) -> f64 { 1.0 - c.econ.x.fiscal.held.clamp(0.0, 1.0) }

fn proven(rule: &VentureRules, progress: f64) -> f64 { rule.reveal.iter().map(|x| x[0]).filter(|x| *x <= progress).fold(0.0, f64::max) }

pub fn weapon(id: &str, effects: &[(String, f64)]) -> bool { effects.iter().any(|e| e.0.starts_with("military.") || e.0.starts_with("defense.")) || id.ends_with("_bomb") }
pub fn arms(st: &Stat, what: &str, mega: bool) -> bool { if mega { st.mega(what).is_some_and(|x| weapon(&x.id, &x.effects)) } else { st.breaks.iter().any(|b| b.id == what && weapon(&b.id, &b.effects)) } }

struct Finish { country: CountryId, id: String, mega: bool, when: f64, margin: f64, cause: CauseId, partners: Vec<(CountryId, f64)> }

pub fn month(w: &mut World, ctx: &Ctx) {
    let d = ctx.data;
    let st = crate::stat(d);
    let rule = &st.r.venture;
    let mut finished: Vec<Finish> = vec![];
    for me in w.country_ids() {
        let n = w.country(me).tech.ventures.len();
        if n == 0 && w.country(me).econ.x.named.science + w.country(me).econ.x.named.weapons == 0.0 { continue; }
        let sums = w.country(me).tech.ventures.iter().fold([0.0; 2], |mut a, v| { a[usize::from(arms(st, &v.what, v.mega))] += v.monthly; a });
        let y = w.country(me).econ.m.gdp.max(1e-9) / 12.0;
        let x = &mut w.country_mut(me).econ.x.named;
        [x.science, x.weapons] = sums.map(|v| v / y);
        if n == 0 { continue; }
        let mut rng = ctx.rng("tech.venture", me.0 as u64);
        for i in 0..n {
            let v = w.country(me).tech.ventures[i].clone();
            let Some((_, _, risk, needs, prestige)) = terms(st, &v.what, v.mega) else { continue };
            let Some((_, months)) = bill(w, d, me, &v.what, v.mega) else { continue };
            let c = w.country(me);
            let margin = lead(c, &needs);
            let (gdp, scale) = (c.econ.m.gdp, drive::deflator(c));
            let funding = paid_out(c);
            let truth = v.hidden * hurdle(rule, margin);
            let help: f64 = v.partners.iter().map(|p| p.1).sum::<f64>().min(rule.help_most);
            let left = (1.0 - v.progress).max(0.0).min(1.0 / months) * truth;
            let ours = (v.budget * gdp / 12.0 * funding).min(left * (1.0 - help) * scale);
            let able = (v.budget * gdp / 12.0 * funding / ((1.0 - help).max(rule.help_left) * scale * truth.max(1e-9))).min(1.0 / months);
            let paid = pay(w, rule, me, ours) / scale;
            let mut got = paid;
            for (p, share) in &v.partners {
                let (c, x) = (w.country(*p), paid * share / (1.0 - help).max(rule.help_left));
                let k = price(st, &d.countries[p.i()]) / price(st, &d.countries[me.i()]) * drive::deflator(c);
                let sum = (x * k).min(rule.partner_most * c.econ.m.gdp / 12.0);
                got += pay(w, rule, *p, sum) / k.max(1e-9);
            }
            let cap = if margin < 0.0 { rule.keep } else { 1.0 };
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
            let c_human = w.country(me).played();
            let refuted = v.spent + paid > v.cost && v.hidden > v.cost && after < 1.0;
            let shown = rule.reveal.iter().filter(|x| before < x[0] && after >= x[0]).map(|x| x[1]).fold(f64::from(u8::from(refuted)), f64::max);
            if shown > 0.0 {
                let guess = v.cost + (v.hidden - v.cost) * shown;
                let jump = guess / v.cost.max(1e-9) - 1.0;
                w.country_mut(me).tech.ventures[i].cost = guess;
                if jump > rule.overrun_seen {
                    if show && (jump > rule.overrun_news || c_human) { let e = Event::new("tech.overrun", rule.loud_overrun[0] + rule.loud_overrun[1] * jump.min(1.0)).country(me).cause(v.cause).args(args! {"country" => E::Country(me), "what" => what.clone(), "percent" => (jump * 100.0).round() as i64}); let e = informed(w, st, me, v.secret, e); w.emit(e); }
                    if !v.secret { w.impact(E::Country(me), rule.overrun_feel[0] * jump.min(1.0), 0.0, v.cause); w.impact(E::Group(me, GroupKind::MiddleClass.i() as u8), rule.overrun_feel[1] * jump.min(1.0), 0.0, v.cause); }
                }
            }
            let rough = needs.iter().any(|(f, _)| rule.rough.iter().any(|k| k == TECH_FIELDS[*f]));
            if rough && paid > 0.0 && after > rule.accident_from && after < 1.0 && rng.chance(rule.accident * risk / rule.accident_risk * (-margin.max(0.0) / rule.accident_lead).exp()) {
                w.country_mut(me).tech.ventures[i].progress = proven(rule, after);
                let cause = w.cause(Some(me), "cause.tech.accident", a.clone(), v.secret);
                if show { let e = informed(w, st, me, v.secret, Event::new("tech.accident", rule.loud_accident[0] + rule.loud_accident[1] * prestige.min(rule.loud_accident[2])).country(me).cause(cause).args(a.clone())); w.emit(e); }
                if !v.secret { feel(w, rule, me, rule.accident_feel, cause); }
                continue;
            }
            if after >= 1.0 - 1e-9 && margin >= 0.0 {
                if v.mega || rng.chance(odds(w, d, me, &v.what, v.mega, v.setbacks)) {
                    finished.push(Finish { country: me, id: v.what.clone(), mega: v.mega, when: (1.0 - before) / able.max(1e-9), margin, cause: v.cause, partners: v.partners.clone() });
                } else {
                    let x = &mut w.country_mut(me).tech.ventures[i];
                    x.setbacks += 1;
                    x.progress = proven(rule, before);
                    if show { let e = informed(w, st, me, v.secret, Event::new("tech.setback", rule.loud_setback[0] + rule.loud_setback[1] * prestige.min(rule.loud_setback[2])).country(me).cause(v.cause).args(a.clone())); w.emit(e); }
                    if !v.secret { feel(w, rule, me, rule.setback_feel[0] - rule.setback_feel[1] * prestige.min(rule.setback_feel[2]), v.cause); }
                }
            }
        }
    }
    finished.sort_by(|a, b| a.id.cmp(&b.id).then(a.when.total_cmp(&b.when)).then(b.margin.total_cmp(&a.margin)).then(a.country.cmp(&b.country)));
    for f in finished {
        w.country_mut(f.country).tech.ventures.retain(|v| !(v.what == f.id && v.mega == f.mega));
        if f.mega { built(w, st, &f); } else {
            grant(w, d, f.country, &f.id, f.cause);
            for (p, _) in &f.partners { if !w.country(*p).tech.has(&f.id) { grant(w, d, *p, &f.id, f.cause); } }
        }
        for (p, _) in &f.partners { w.diplomacy.add_score(f.country, *p, rule.partner_done); }
    }
    discover(w, d, st);
    adopt(w, st);
}
fn built(w: &mut World, st: &Stat, f: &Finish) {
    let Some(m) = st.mega(&f.id) else { return };
    let rule = &st.r.venture;
    let date = w.date;
    let what = title(&f.id, true);
    for (who, share) in std::iter::once((f.country, 1.0)).chain(f.partners.iter().map(|p| (p.0, rule.partner_fame))) {
        let t = &mut w.country_mut(who).tech;
        if share >= 1.0 { t.built.insert(f.id.clone(), date); }
        t.prestige += m.prestige * share;
        for (k, x) in &m.boost { *t.level.entry(TECH_FIELDS[*k].into()).or_insert(rule.level_none) += x * share; }
    }
    let cause = w.cause(Some(f.country), "cause.tech.project_done", args! {"country" => E::Country(f.country), "what" => what.clone()}, false);
    feel(w, rule, f.country, rule.done_feel[0] + rule.done_feel[1] * m.prestige.min(rule.done_feel[2]), cause);
    if notable(w.country(f.country)) { w.emit(Event::new("tech.project_done", rule.loud_done[0] + rule.loud_done[1] * m.prestige.min(rule.loud_done[2])).country(f.country).cause(cause).args(args! {"country" => E::Country(f.country), "what" => what})); }
}

pub fn grant(w: &mut World, d: &GameData, c: CountryId, id: &str, from: CauseId) {
    let st = crate::stat(d);
    let Some(b) = st.find(id) else { return };
    let rule = &st.r.venture;
    let date = w.date;
    if w.country(c).tech.has(id) { return; }
    let first = !w.progress.firsts.contains_key(id);
    let t = &mut w.country_mut(c).tech;
    t.done.insert(id.into(), date);
    t.ventures.retain(|v| v.mega || v.what != id);
    t.prestige += b.prestige * if first { 1.0 } else { rule.follow_fame };
    for (f, _) in &b.needs { *t.level.entry(TECH_FIELDS[*f].into()).or_insert(rule.level_none) += if first { rule.first_jump } else { rule.follow_jump }; }
    if id == "atomic_bomb" { let m = &mut w.country_mut(c).military; if m.nukes == 0 { m.nuke_program = m.nuke_program.max(rule.bomb_ready); } }
    let what = title(id, false);
    let base = args! {"country" => E::Country(c), "what" => what.clone()};
    let secret = b.secret && id != "atomic_bomb" && id != "hydrogen_bomb";
    if !first {
        let shown = notable(w.country(c)) && (b.prestige >= rule.follow_shown || b.secret);
        if shown { let e = informed(w, st, c, secret, Event::new("tech.follow", rule.loud_follow[0] + rule.loud_follow[1] * b.prestige.min(rule.loud_follow[2])).country(c).cause(from).args(base)); w.emit(e); }
        if !secret { let cause = w.cause(Some(c), "cause.tech.follow", args! {"country" => E::Country(c), "what" => what}, false); feel(w, rule, c, rule.follow_feel[0] + rule.follow_feel[1] * b.prestige.min(rule.follow_feel[2]), cause); }
        return;
    }
    w.progress.firsts.insert(id.into(), First { country: c, date });
    w.progress.work.remove(id);
    let race = st.race_of(id);
    let last = race.is_some_and(|r| r.stages.last().is_some_and(|s| s == id));
    if let Some(r) = race.filter(|_| last) { w.progress.races.entry(r.id.clone()).or_insert(First { country: c, date }); }
    let cause = w.cause(Some(c), "cause.tech.first", base.clone(), secret);
    let how = (rule.loud_first[0] + rule.loud_first[1] * b.prestige.min(rule.loud_first[2]) + if last { rule.loud_first[3] } else { 0.0 }).min(rule.loud_first[4]);
    let mut a = base;
    if let Some(r) = race { a.insert("race".into(), json!(format!("#tech.race.{}", r.id))); }
    let key = if last { "tech.race_won" } else if race.is_some() { "tech.race_step" } else { "tech.first" };
    let e = informed(w, st, c, secret, Event::new(key, how).country(c).cause(cause).args(a.clone()));
    w.emit(e);
    if secret { return; }
    let glory = b.prestige.min(rule.glory_most) * if race.is_some() { 1.0 } else { rule.glory_alone };
    feel(w, rule, c, (rule.first_feel[0] + rule.first_feel[1] * glory).min(rule.first_feel[2]), cause);
    for o in w.country_ids().filter(|x| *x != c).collect::<Vec<_>>() {
        let s = w.diplomacy.score(c, o);
        if s > rule.admire_from { w.diplomacy.add_score(c, o, rule.admire * glory * (1.0 + s / 100.0)); }
        if w.country(o).tech.ventures.iter().any(|v| !v.mega && v.what == id) {
            let lost = w.cause(Some(o), "cause.tech.beaten", args! {"country" => E::Country(o), "winner" => E::Country(c), "what" => what.clone()}, false);
            feel(w, rule, o, -(rule.beaten_feel[0] + rule.beaten_feel[1] * glory), lost);
            if notable(w.country(o)) { w.emit(Event::new("tech.beaten", (rule.loud_beaten[0] + rule.loud_beaten[1] * glory).min(rule.loud_beaten[2])).country(o).country(c).cause(lost).args(args! {"country" => E::Country(o), "winner" => E::Country(c), "what" => what.clone()})); }
        }
    }
}
fn discover(w: &mut World, d: &GameData, st: &Stat) {
    let rule = &st.r.venture;
    let front = drive::table(w);
    for b in &st.breaks {
        if b.kind != "civil" || w.progress.firsts.contains_key(&b.id) { continue; }
        let list: Vec<(f64, CountryId)> = w.countries.iter().filter(|c| b.after.iter().all(|a| c.tech.has(a))).filter_map(|c| {
            let m = margin(&front[c.id.i()], b);
            if m < 0.0 { return None; }
            let push = b.needs.iter().map(|(f, _)| c.tech.pace.get(TECH_FIELDS[*f]).map_or(0.0, |p| p[1])).sum::<f64>() / b.needs.len().max(1) as f64;
            Some((rule.discover * push.min(rule.discover_push).powi(rule.discover_power) * (1.0 + rule.discover_lead * m), c.id))
        }).collect();
        if list.is_empty() { continue; }
        let all: f64 = list.iter().map(|x| x.0).sum();
        let part = (rule.discover_most / all.max(1e-9)).min(1.0);
        let work = w.progress.work.entry(b.id.clone()).or_default();
        for (x, c) in list {
            match work.iter_mut().find(|y| y.0 == c) { Some(y) => y.1 += x * part, None => work.push((c, x * part)) }
        }
        if work.iter().map(|x| x.1).sum::<f64>() < 1.0 { continue; }
        let Some(c) = work.iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|x| x.0) else { continue };
        w.progress.work.remove(&b.id);
        let cause = w.cause(Some(c), "cause.tech.private", args! {"country" => E::Country(c), "what" => title(&b.id, false)}, false);
        grant(w, d, c, &b.id, cause);
    }
}
fn adopt(w: &mut World, st: &Stat) {
    let rule = &st.r.venture;
    let (date, start) = (w.date, w.settings.start);
    for c in w.country_ids() {
        if w.country(c).military.nukes == 0 || w.country(c).tech.has("atomic_bomb") { continue; }
        w.country_mut(c).tech.done.insert("atomic_bomb".into(), date);
        w.country_mut(c).tech.ventures.retain(|v| v.what != "atomic_bomb");
        w.progress.firsts.entry("atomic_bomb".into()).or_insert(First { country: c, date });
    }
    if date.0 % rule.adopt_every != 0 { return; }
    let all = drive::table(w);
    let mut news = vec![];
    for b in &st.breaks {
        let Some(f) = w.progress.firsts.get(&b.id) else { continue };
        if b.lag.is_none() || date.months_since(f.date) < rule.adopt_wait { continue; }
        for c in &mut w.countries {
            if c.tech.has(&b.id) || !spreads(st, b, margin(&all[c.id.i()], b)) { continue; }
            c.tech.done.insert(b.id.clone(), date);
            c.tech.ventures.retain(|v| v.mega || v.what != b.id);
            if c.full() && f.date >= start && date.months_since(f.date) < rule.adopt_news && b.prestige >= rule.adopt_shown { news.push((c.id, b.id.clone())); }
        }
    }
    for (c, id) in news { w.emit(Event::new("tech.adopted", rule.loud_adopted).country(c).args(args! {"country" => E::Country(c), "what" => title(&id, false)})); }
}

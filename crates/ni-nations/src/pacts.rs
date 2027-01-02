use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;

pub const IDS: [&str; 4] = ["diplomatic_ties", "found_bloc", "bloc_stance", "pledge"];
pub const TOPICS: [&str; 5] = ["green_deal", "treaty", "common_army", "primacy", "migration"];
pub const EXPEL: f64 = 14.0;
pub const VOWS: [&str; 1] = ["no_troops"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("nations.")) }

pub fn defs() -> Vec<ActionDef> {
    let choice = |v: &[&str]| ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() };
    vec![
        action("nations.diplomatic_ties", "foreign", false, vec![param("country", ParamKind::Country), param("step", choice(&["break", "restore", "expel"]))]),
        action("nations.found_bloc", "foreign", false, vec![param("name", ParamKind::Text), param("members", ParamKind::Text), param("kind", choice(&["alliance", "union"]))]),
        action("nations.bloc_stance", "foreign", false, vec![param("bloc", ParamKind::Text), param("topic", choice(&TOPICS)), param("stance", choice(&["support", "reject"]))]),
        action("nations.pledge", "foreign", false, vec![param("country", ParamKind::Country), param("what", choice(&VOWS))]),
    ]
}
pub fn broken(w: &World, a: CountryId, b: CountryId) -> bool { let k = (a.min(b), a.max(b)); w.diplomacy.broken.iter().any(|x| (x.0, x.1) == k) }
fn nation(c: &Country) -> f64 { let (mut s, mut n) = (0.0, 0.0); for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.views[3] * g.size; n += g.size; } s / f64::max(n, 1e-9) }
fn invited(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Vec<CountryId>, String> {
    let v = cmd.params.get("members").ok_or("name the invited states")?;
    let names: Vec<String> = match v { Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), Value::String(s) => s.split([',', ';', ' ']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(), _ => vec![] };
    let mut out: Vec<CountryId> = names.iter().map(|n| ctx.data.find_country(n).or_else(|| match n.parse() { Ok(EntityRef::Country(c)) if c.i() < w.countries.len() => Some(c), _ => None }).ok_or(format!("unknown country {n}"))).collect::<Result<_, _>>()?;
    out.retain(|c| *c != cmd.actor);
    out.sort_unstable();
    out.dedup();
    if out.is_empty() { Err("name the invited states".into()) } else { Ok(out) }
}
pub fn kind(union: bool) -> TreatyKind { if union { TreatyKind::CustomsUnion } else { TreatyKind::DefensePact } }
pub fn joining(w: &World, ctx: &Ctx, t: CountryId, f: CountryId, union: bool, name: &str) -> Vec<(&'static str, f64)> {
    let mut v = willing(w, t, f, kind(union));
    let near = ctx.data.countries[t.i()].continent == ctx.data.countries[f.i()].continent;
    v.push(("why.neighbours", if near { 0.12 } else { -0.2 }));
    let already = w.countries.iter().filter(|c| c.id != f && c.in_bloc(name)).count();
    if already > 0 { v.push(("why.others_joined", 0.05 * already.min(5) as f64)); }
    if union && ["EU", "EAEU", "GCC"].iter().any(|b| w.country(t).in_bloc(b)) { v.push(("why.other_union", -0.3)); }
    if !union && ["NATO", "CSTO"].iter().any(|b| w.country(t).in_bloc(b)) { v.push(("why.already_safe", if ["NATO", "CSTO"].iter().any(|b| w.country(t).in_bloc(b) && w.country(f).in_bloc(b)) { 0.12 } else { -0.45 })); }
    if broken(w, t, f) || at_war(w, t, f) { v.push(("why.no_ties", -1.0)); }
    v
}
fn total(v: &[(&str, f64)]) -> f64 { sum(v) + 0.12 }

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let me = cmd.actor;
    let mut p = Preview::default();
    match cmd.action.trim_start_matches("nations.") {
        "diplomatic_ties" => {
            let t = cmd.country(ctx.data, "country")?;
            if t == me { return Err("choose another country".into()); }
            let cut = broken(w, me, t);
            match cmd.str("step")? {
                "break" => {
                    if cut { return Err("ties are already severed".into()); }
                    p.cost.capital = if allied(w, me, t) { 16.0 } else { 7.0 };
                    p.effects.insert("relations".into(), -45.0);
                    p.warnings.push("warn.ties_broken".into());
                    if allied(w, me, t) { p.warnings.push("warn.trust".into()); }
                    p.losers.push((cref(t), -0.4, "why.relations".into()));
                }
                "expel" => { if cut { return Err("ties are already severed".into()); } p.cost.capital = 3.0; p.effects.insert("relations".into(), -EXPEL); }
                "restore" => {
                    if !cut { return Err("ties are not severed".into()); }
                    if at_war(w, me, t) { return Err("peace first".into()); }
                    p.cost.capital = 5.0;
                    let s = w.diplomacy.score(me, t) / 100.0 + 0.55;
                    if foreseen(w, cmd, t) { p.success = Some(if s > 0.0 { 1.0 } else { 0.0 }); }
                    if s <= 0.0 { p.warnings.push("warn.they_refuse".into()); }
                }
                _ => return Err("unknown step".into()),
            }
        }
        "found_bloc" => {
            let name = cmd.str("name")?.trim().to_string();
            if name.is_empty() || name.chars().count() > 40 || BLOCS.contains(&name.as_str()) || w.diplomacy.founded.iter().any(|f| f.name.to_lowercase() == name.to_lowercase()) { return Err("this name is taken or invalid".into()); }
            let union = cmd.str("kind")? == "union";
            let list = invited(w, ctx, cmd)?;
            if list.len() > 40 { return Err("too many invited states".into()); }
            let mut yes = 0;
            for t in &list { let s = total(&joining(w, ctx, *t, me, union, &name)); if s > 0.0 { yes += 1; p.winners.push((cref(*t), s.min(1.0), "why.will_join".into())); } else { p.losers.push((cref(*t), s.max(-1.0), "why.will_not_join".into())); } }
            p.cost.capital = 14.0 + 1.0 * list.len() as f64;
            p.success = Some(if yes > 0 { 1.0 } else { 0.0 });
            p.effects.insert("members".into(), yes as f64);
            if yes == 0 { p.warnings.push("warn.nobody_joins".into()); }
        }
        "bloc_stance" => {
            let b = cmd.str("bloc")?;
            if !w.country(me).in_bloc(b) { return Err("we are not in this bloc".into()); }
            let topic = cmd.str("topic")?;
            if !TOPICS.contains(&topic) { return Err("unknown topic".into()); }
            let yes = cmd.str("stance")? == "support";
            if w.diplomacy.stands.iter().any(|s| s.country == me && s.bloc == b && s.topic == topic && s.support == yes) { return Err("we have already taken this stance".into()); }
            p.cost.capital = if topic == "primacy" && !yes { 9.0 } else { 4.0 };
            p.effects.insert("relations".into(), if yes { 2.0 } else if topic == "primacy" { -9.0 } else { -5.0 });
            p.effects.insert("blocked_share".into(), against(w, b, topic, Some((me, yes))));
            if !yes && topic == "primacy" { p.warnings.push("warn.bloc_conflict".into()); }
        }
        _ => {
            let t = cmd.country(ctx.data, "country")?;
            if t == me { return Err("choose another country".into()); }
            let what = cmd.str("what")?;
            if !VOWS.contains(&what) { return Err("unknown pledge".into()); }
            if w.diplomacy.vows.iter().any(|v| v.from == me && v.about == t && v.what == what) { return Err("this pledge has already been made".into()); }
            p.cost.capital = 2.0;
            if wars_of(w, t).next().is_some() { p.effects.insert("relations".into(), -7.0); }
        }
    }
    Ok(p)
}
fn opinion(w: &World, c: CountryId, topic: &str) -> f64 {
    let x = w.country(c);
    let n = nation(x) * 0.5 + x.politics.government.coalition.first().and_then(|i| x.politics.parties.get(*i as usize)).map_or(0.0, |q| q.views[3]) * 0.5;
    match topic { "common_army" => -n + 0.25 * w.country_ids().map(|k| w.diplomacy.threat(c, k)).fold(0.0, f64::max), "green_deal" => 0.1 - n * 0.8, "migration" => -0.05 - n, "treaty" => 0.05 - n, _ => 0.25 - n }
}
pub fn against(w: &World, bloc: &str, topic: &str, change: Option<(CountryId, bool)>) -> f64 {
    let (mut no, mut all) = (0.0, 0.0);
    for c in w.countries.iter().filter(|c| c.in_bloc(bloc)) {
        let n = c.population();
        all += n;
        let yes = change.filter(|x| x.0 == c.id).map(|x| x.1).or(w.diplomacy.stands.iter().rev().find(|s| s.country == c.id && s.bloc == bloc && s.topic == topic).map(|s| s.support)).unwrap_or(opinion(w, c.id, topic) > -0.12);
        if !yes { no += n; }
    }
    no / f64::max(all, 1e-9)
}
fn feel(w: &mut World, me: CountryId, k: f64, cause: CauseId) {
    let v: Vec<f64> = w.country(me).group_views().into_iter().map(|v| v[3]).collect();
    for (i, x) in v.iter().enumerate() { w.impact(EntityRef::Group(me, i as u8), (x * k).clamp(-0.3, 0.3), 0.0, cause); }
}
pub fn standing(w: &mut World, d: &GameData) {
    let list: Vec<Vec<String>> = d.extra("nations/ties.json").and_then(|x| serde_json::from_value(x["severed"].clone()).ok()).expect("nations/ties.json");
    let date = |s: &String| s.split_once('-').and_then(|(y, m)| Some(Date::new(y.parse().ok()?, m.parse().ok()?))).expect("a month of nations/ties.json");
    for x in &list {
        let (Some(a), Some(b), since) = (d.find_country(&x[0]), d.find_country(&x[1]), date(&x[2])) else { continue };
        if since > w.date || x.get(3).is_some_and(|t| date(t) <= w.date) || !w.country(a).alive() || !w.country(b).alive() || broken(w, a, b) { continue; }
        w.diplomacy.broken.push((a.min(b), a.max(b), since));
    }
}
pub fn sever(w: &mut World, me: CountryId, t: CountryId) -> CauseId {
    let date = w.date;
    let score = w.diplomacy.score(me, t);
    w.diplomacy.broken.push((me.min(t), me.max(t), date));
    w.diplomacy.treaties.retain(|a| !(a.members.len() == 2 && a.members.contains(&me) && a.members.contains(&t)));
    w.trade.contracts.retain(|c| !(c.from == me && c.to == t || c.from == t && c.to == me));
    shift(w, me, t, -45.0, 0.8);
    let friends: Vec<CountryId> = w.country_ids().filter(|x| *x != me && *x != t && allied(w, *x, t)).collect();
    for f in friends { shift(w, me, f, if score > 0.0 { -7.0 } else { -2.0 }, 0.5); }
    let cause = w.cause(Some(me), "cause.ties_broken", args! {"from" => cref(me), "to" => cref(t)}, false);
    w.impact(cref(t), -0.2, 0.0, cause);
    feel(w, me, if score > 20.0 { 0.12 } else { 0.2 }, cause);
    w.emit(Event::new("relations_broken", if score > 0.0 { 66.0 } else { 48.0 }).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t)}));
    cause
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let check = preview(w, ctx, cmd)?;
    let date = w.date;
    let done = |key: &str, cause: CauseId, a: Args| Ok(Outcome { args: a, ..Outcome::ok(key, cause) });
    match cmd.action.trim_start_matches("nations.") {
        "diplomatic_ties" => {
            let t = cmd.country(ctx.data, "country")?;
            let named = args! {"country" => cref(t)};
            match cmd.str("step")? {
                "break" => { ni_people::hold::sent_home(w, ctx.data, me, t, true); ni_people::hold::sent_home(w, ctx.data, t, me, true); let cause = sever(w, me, t); done("result.ties_broken", cause, named) }
                "expel" => {
                    shift(w, me, t, -EXPEL, 0.5);
                    ni_people::hold::sent_home(w, ctx.data, me, t, false);
                    crate::answers::strike(w, ctx.data, me, t, SlightKind::Expelled);
                    crate::answers::retort(w, ctx.data, me, t, RetortKind::Expelled);
                    let cause = w.cause(Some(me), "cause.envoy_expelled", args! {"from" => cref(me), "to" => cref(t)}, false);
                    w.emit(Event::new("envoy_expelled", 40.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t)}));
                    done("result.envoy_expelled", cause, named)
                }
                _ => {
                    let cause = w.cause(Some(me), "cause.ties_restored", args! {"from" => cref(me), "to" => cref(t)}, false);
                    if check.success == Some(0.0) || check.success.is_none() && w.diplomacy.score(me, t) < -55.0 { return done("result.ties_refused", cause, named); }
                    let k = (me.min(t), me.max(t));
                    w.diplomacy.broken.retain(|x| (x.0, x.1) != k);
                    shift(w, me, t, 14.0, 0.7);
                    w.emit(Event::new("ties_restored", 42.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t)}));
                    done("result.ties_restored", cause, named)
                }
            }
        }
        "found_bloc" => {
            let name = cmd.str("name")?.trim().to_string();
            let union = cmd.str("kind")? == "union";
            let list = invited(w, ctx, cmd)?;
            let joined: Vec<CountryId> = list.iter().copied().filter(|t| total(&joining(w, ctx, *t, me, union, &name)) > 0.0).collect();
            let cause = w.cause(Some(me), "cause.bloc_founded", args! {"country" => cref(me), "bloc" => name.clone()}, false);
            w.diplomacy.founded.push(Founded { name: name.clone(), by: me, union, since: date, invited: list.iter().copied().filter(|t| !joined.contains(t)).collect() });
            if joined.is_empty() {
                w.emit(Event::new("bloc_nobody", 46.0).country(me).cause(cause).args(args! {"country" => cref(me), "bloc" => name.clone()}));
                return done("result.bloc_nobody", cause, args! {"bloc" => name});
            }
            let mut all = vec![me];
            all.extend(&joined);
            for c in &all { w.country_mut(*c).blocs.push(name.clone()); }
            w.diplomacy.treaties.push(Treaty { kind: kind(union), members: all.clone(), since: date, until: None, name: Some(name.clone()), secret: false, pays: None, scope: None });
            for (i, a) in all.iter().enumerate() { for b in &all[..i] { shift(w, *a, *b, 7.0, 0.7); } }
            feel(w, me, -0.06, cause);
            let mut e = Event::new("bloc_founded", 60.0 + 3.0 * joined.len().min(8) as f64).country(me).cause(cause).args(args! {"country" => cref(me), "bloc" => name.clone(), "n" => all.len()});
            for c in &joined { e = e.country(*c); }
            w.emit(e);
            done("result.bloc_founded", cause, args! {"bloc" => name, "n" => all.len()})
        }
        "bloc_stance" => {
            let (b, topic) = (cmd.str("bloc")?.to_string(), cmd.str("topic")?.to_string());
            let yes = cmd.str("stance")? == "support";
            let d = check.effects.get("relations").copied().unwrap_or(0.0);
            let members: Vec<CountryId> = w.countries.iter().filter(|c| c.id != me && c.in_bloc(&b)).map(|c| c.id).collect();
            for m in members { let same = (opinion(w, m, &topic) > -0.12) == yes; shift(w, me, m, if same { 2.0 } else { d }, 0.5); }
            let was = against(w, &b, &topic, None);
            w.diplomacy.stands.retain(|s| !(s.country == me && s.bloc == b && s.topic == topic));
            w.diplomacy.stands.push(Stand { country: me, bloc: b.clone(), topic: topic.clone(), support: yes, since: date });
            let now = against(w, &b, &topic, None);
            let cause = w.cause(Some(me), if yes { "cause.stance_for" } else { "cause.stance_against" }, args! {"country" => cref(me), "bloc" => b.clone(), "topic" => format!("#topic.{topic}")}, false);
            feel(w, me, if yes { -0.12 } else { 0.12 }, cause);
            let a = args! {"country" => cref(me), "bloc" => b.clone(), "topic" => format!("#topic.{topic}")};
            w.emit(Event::new(if yes { "stance_for" } else { "stance_against" }, 38.0).country(me).cause(cause).args(a.clone()));
            if now > 0.35 && was <= 0.35 { w.emit(Event::new("bloc_blocked", 58.0).country(me).cause(cause).args(a.clone())); }
            done(if yes { "result.stance_for" } else { "result.stance_against" }, cause, a)
        }
        _ => {
            let t = cmd.country(ctx.data, "country")?;
            let what = cmd.str("what")?.to_string();
            w.diplomacy.vows.push(Vow { from: me, about: t, what, since: date });
            if let Some(d) = check.effects.get("relations") { shift(w, me, t, *d, 0.4); }
            let cause = w.cause(Some(me), "cause.no_troops", args! {"from" => cref(me), "to" => cref(t)}, false);
            feel(w, me, 0.08, cause);
            w.emit(Event::new("no_troops", 34.0).country(me).country(t).cause(cause).args(args! {"from" => cref(me), "to" => cref(t)}));
            done("result.no_troops", cause, args! {"country" => cref(t)})
        }
    }
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let date = w.date;
    for (a, b, _) in w.diplomacy.broken.clone() { let r = w.diplomacy.rel_mut(a, b); r.score = r.score.min(-12.0); r.base = r.base.min(-15.0); }
    for i in 0..w.diplomacy.founded.len() {
        let f = w.diplomacy.founded[i].clone();
        if date.months_since(f.since) % 6 != 5 || !w.country(f.by).in_bloc(&f.name) && w.countries.iter().filter(|c| c.in_bloc(&f.name)).count() < 2 && date.months_since(f.since) > 12 { continue; }
        let Some(t) = f.invited.iter().copied().filter(|t| !answers_himself(w, *t)).map(|t| (total(&joining(w, ctx, t, f.by, f.union, &f.name)), t)).filter(|x| x.0 > 0.0).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1) else { continue };
        w.diplomacy.founded[i].invited.retain(|x| *x != t);
        if !w.country(f.by).in_bloc(&f.name) { w.country_mut(f.by).blocs.push(f.name.clone()); }
        if !w.diplomacy.treaties.iter().any(|x| x.name.as_deref() == Some(&f.name)) { w.diplomacy.treaties.push(Treaty { kind: kind(f.union), members: vec![f.by], since: date, until: None, name: Some(f.name.clone()), secret: false, pays: None, scope: None }); }
        enter(w, t, &f.name);
    }
}
pub fn broke_vow(w: &mut World, me: CountryId, side: &[CountryId]) {
    let Some(v) = w.diplomacy.vows.iter().find(|v| v.from == me && side.contains(&v.about)).cloned() else { return };
    w.diplomacy.vows.retain(|x| !(x.from == me && x.about == v.about));
    let cause = w.cause(Some(me), "cause.vow_broken", args! {"from" => cref(me), "to" => cref(v.about)}, false);
    let p = &mut w.country_mut(me).politics;
    p.legitimacy = (p.legitimacy - 0.05).max(0.0);
    w.impact(cref(me), -0.3, 0.0, cause);
    w.emit(Event::new("vow_broken", 62.0).country(me).country(v.about).cause(cause).args(args! {"from" => cref(me), "to" => cref(v.about)}));
}

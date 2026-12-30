use crate::{designs, diplomacy::{cref, shift}, pacts::broken, power::*};
use ni_core::prelude::*;
use serde::Deserialize;

pub const IDS: [&str; 3] = ["list_person", "indict", "talks"];
pub fn owns(a: &str) -> bool { IDS.contains(&a.trim_start_matches("nations.")) }

#[derive(Deserialize)]
pub struct Rules { pub list: [f64; 2], pub charge: [f64; 2], pub silence: [f64; 2], pub whole: f64, pub fresh: i32, pub pride: f64, pub bite: f64, pub prior: f64, pub news: [f64; 3] }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/answers.json").expect("nations/answers.json")).expect("nations/answers.json")) }

pub fn defs() -> Vec<ActionDef> {
    let who = |kinds: &[&str]| ParamKind::Entity { kinds: kinds.iter().map(|x| x.to_string()).collect() };
    let country = || param("country", ParamKind::Country);
    vec![
        action("nations.list_person", "foreign", false, vec![country(), param("who", who(&["person", "agency"])), optional("lift", ParamKind::Bool)]),
        action("nations.indict", "foreign", false, vec![country(), param("person", who(&["person"]))]),
        action("nations.talks", "foreign", false, vec![country(), param("step", ParamKind::Choice { options: vec!["halt".into(), "resume".into()] })]),
    ]
}

fn known<'a>(w: &'a World, d: &'a GameData, by: CountryId, victim: impl Fn(CountryId) -> bool + 'a) -> impl Iterator<Item = &'a Operation> + 'a {
    let months = designs::rules(d).months;
    w.info.unmasked.iter().filter(move |u| u.by == by && victim(u.against) && w.date.months_since(u.date) < months).filter_map(|u| w.ops.iter().rev().find(|o| o.cause == u.cause))
}
pub fn suspects(w: &World, d: &GameData, by: CountryId, victim: impl Fn(CountryId) -> bool + Copy) -> Vec<PersonId> {
    let months = designs::rules(d).months;
    if !w.info.unmasked.iter().any(|u| u.by == by && victim(u.against) && w.date.months_since(u.date) < months) { return vec![]; }
    let mut v: Vec<PersonId> = known(w, d, by, victim).flat_map(|o| o.insiders.iter().map(|i| i.person)).chain(w.country(by).politics.holder(Office::IntelligenceChief)).filter(|p| { let x = w.person(*p); x.country == by && x.active() && x.roles.iter().any(|r| matches!(r, Role::Officer | Role::Spy)) }).collect();
    v.sort_by(|a, b| w.person(*b).influence.total_cmp(&w.person(*a).influence).then(a.cmp(b)));
    v.dedup();
    v
}
pub fn bite(w: &World, me: CountryId, p: PersonId) -> f64 {
    let f = &w.person(p).fortune.assets;
    let all: f64 = f.iter().map(|a| a.value).sum();
    if all > 0.0 { f.iter().filter(|a| a.place == me && a.frozen.is_none()).map(|a| a.value).sum::<f64>() / all } else { 0.0 }
}
pub fn price(w: &World, d: &GameData, me: CountryId, by: CountryId, cost: [f64; 2]) -> f64 { -w.diplomacy.design(me, by)[1] * cost[1] / rules(d).whole }
pub fn courts(w: &World, d: &GameData, c: CountryId) -> f64 { w.country(c).policy(d.policy("judicial_independence")) }

pub fn values(w: &World, d: &GameData, me: CountryId, by: CountryId, kind: RetortKind, g: f64, taken: f64) -> [(&'static str, f64); 2] {
    let k = rules(d);
    match kind {
        RetortKind::Listed => [("prestige", k.pride * g), ("security", k.bite * g * taken + price(w, d, me, by, k.list))],
        RetortKind::Charged => [("prestige", k.pride * g * courts(w, d, me)), ("security", price(w, d, me, by, k.charge))],
        RetortKind::Silent => [("prestige", k.pride * g), ("security", k.bite * g * taken + price(w, d, me, by, k.silence))],
        RetortKind::Expelled => [("prestige", 0.25 * g), ("security", 0.35 * taken + 0.1)],
    }
}
const RETORTS: [RetortKind; 4] = [RetortKind::Listed, RetortKind::Charged, RetortKind::Silent, RetortKind::Expelled];
pub fn retort(w: &mut World, d: &GameData, by: CountryId, on: CountryId, kind: RetortKind) {
    let (date, months) = (w.date, designs::rules(d).months);
    if w.info.unmasked.iter().any(|u| u.against == by && u.by == on && date.months_since(u.date) < months) { w.diplomacy.retorts.push(Retort { by, on, kind, date }); }
}
pub fn record(w: &World, d: &GameData, of: CountryId) -> (usize, [usize; 4]) {
    let months = designs::rules(d).months;
    let seen: Vec<&Unmasked> = w.info.unmasked.iter().filter(|u| u.against == of).collect();
    let given = RETORTS.map(|k| seen.iter().filter(|u| w.diplomacy.retorts.iter().any(|r| r.by == of && r.on == u.by && r.kind == k && r.date >= u.date && r.date.months_since(u.date) < months)).count());
    (seen.len(), given)
}
pub fn foresee(w: &mut World, d: &GameData) {
    let k = rules(d);
    let Diplomacy { retorts, .. } = &mut w.diplomacy;
    retorts.retain(|r| w.info.unmasked.iter().any(|u| u.against == r.by && u.by == r.on));
    let w0: &World = w;
    let n = w0.countries.len();
    let ids: Vec<CountryId> = w0.country_ids().filter(|x| w0.country(*x).full()).collect();
    let chiefs: Vec<Option<PersonId>> = ids.iter().map(|a| w0.country(*a).politics.holder(Office::IntelligenceChief)).collect();
    let mean = |l: &[&Unmasked]| { let m = l.len().max(1) as f64; (l.iter().map(|u| u.weight).sum::<f64>() / m, l.iter().map(|u| u.hands).sum::<f64>() / m) };
    let world = mean(&w0.info.unmasked.iter().collect::<Vec<_>>());
    let mut out = vec![0.0f32; n * n];
    for x in &ids {
        let mine: Vec<&Unmasked> = w0.info.unmasked.iter().filter(|u| u.against == *x).collect();
        let (g, hands) = if mine.is_empty() { world } else { mean(&mine) };
        let (seen, given) = record(w0, d, *x);
        for (a, chief) in ids.iter().zip(&chiefs).filter(|(a, _)| *a != x) {
            let (cut, silent) = (broken(w0, *x, *a), w0.diplomacy.silent(*x, *a));
            let held = chief.map_or(0.0, |p| bite(w0, *x, p));
            let named = |kind: NamedKind| chief.is_none_or(|p| w0.diplomacy.marked(*x, EntityRef::Person(p), kind));
            let mut sum = 0.0;
            for (i, kind) in RETORTS.into_iter().enumerate() {
                let (open, taken, cost) = match kind {
                    RetortKind::Listed => (!named(NamedKind::Listed), held, k.list),
                    RetortKind::Charged => (!named(NamedKind::Charged), 0.0, k.charge),
                    RetortKind::Silent => (!cut && !silent, trade_share(w0, *a, *x), k.silence),
                    RetortKind::Expelled => (!cut && hands > 0.0, hands, [0.0, crate::pacts::EXPEL]),
                };
                if !open { continue; }
                let goals = &w0.country(*x).ai.goals;
                let would = g > 0.0 && values(w0, d, *x, *a, kind, g, taken).iter().map(|(q, v)| goals.get(*q).copied().unwrap_or(0.4) * v).sum::<f64>() > 0.0;
                let likely = (given[i] as f64 + if would { k.prior } else { 0.0 }) / (seen as f64 + k.prior);
                sum += likely * (if kind == RetortKind::Listed { k.bite * held } else { 0.0 } - price(w0, d, *a, *x, cost));
            }
            out[a.i() * n + x.i()] = sum as f32;
        }
    }
    w.diplomacy.dreads = out;
}

pub fn preview(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Preview, String> {
    let (me, k) = (cmd.actor, rules(ctx.data));
    let t = cmd.country(ctx.data, "country")?;
    if t == me { return Err("choose another country".into()); }
    let mut p = Preview::default();
    let mut cost = |c: [f64; 2]| { p.cost.capital = c[0]; p.effects.insert("relations".into(), -c[1]); };
    match cmd.action.trim_start_matches("nations.") {
        "list_person" => {
            let who = cmd.entity("who")?;
            let theirs = match who { EntityRef::Person(p) if p.i() < w.people.len() => w.person(p).country == t && w.person(p).status != LifeStatus::Dead, EntityRef::Agency(c, _) => c == t, _ => false };
            if !theirs { return Err("choose a living person or a service of that country".into()); }
            let on = w.diplomacy.marked(me, who, NamedKind::Listed);
            if cmd.flag("lift") { if !on { return Err("they are not on our list".into()); } p.cost.capital = k.list[0]; } else if on { return Err("they are already on our list".into()); } else { cost(k.list); }
        }
        "indict" => {
            let x = cmd.person(w, "person")?;
            if w.diplomacy.marked(me, EntityRef::Person(x), NamedKind::Charged) { return Err("our prosecutors have already charged this person".into()); }
            if !suspects(w, ctx.data, t, |v| v == me).contains(&x) { return Err("there is no evidence that ties this person to an exposed operation against us".into()); }
            cost(k.charge);
        }
        _ => {
            let cut = w.diplomacy.silent(me, t);
            match cmd.str("step")? {
                "halt" => {
                    if cut { return Err("talks are already broken off".into()); }
                    if broken(w, me, t) { return Err("ties are already severed".into()); }
                    if at_war(w, me, t) { return Err("peace first".into()); }
                    cost(k.silence);
                    if between(w, me, t).next().is_some() { p.warnings.push("warn.talks_lost".into()); }
                }
                "resume" => {
                    if !w.diplomacy.silences.iter().any(|x| (x.0, x.1) == (me, t)) { return Err("we have not broken off talks with this country".into()); }
                    p.cost.capital = k.silence[0];
                }
                _ => return Err("unknown step".into()),
            }
        }
    }
    Ok(p)
}
fn talk(o: &OfferKind) -> bool { !matches!(o, OfferKind::Peace { .. } | OfferKind::CallToArms { .. }) }
fn between(w: &World, a: CountryId, b: CountryId) -> impl Iterator<Item = &Offer> { w.diplomacy.offers.iter().filter(move |o| talk(&o.what) && ((o.from, o.to) == (a, b) || (o.from, o.to) == (b, a))) }

pub fn strike(w: &mut World, d: &GameData, by: CountryId, on: CountryId, kind: SlightKind) {
    let (date, fresh) = (w.date, rules(d).fresh);
    let mut settled = false;
    for b in w.diplomacy.blows.iter_mut().filter(|b| b.by == on && b.on == by && b.kind == kind && !b.settled && date.months_since(b.date) < fresh) { b.settled = true; settled = true; }
    w.diplomacy.blows.retain(|b| date.months_since(b.date) < fresh);
    w.diplomacy.blows.push(Slight { by, on, kind, date, settled });
}

pub fn apply(w: &mut World, ctx: &Ctx, cmd: &Command) -> Result<Outcome, String> {
    let (me, k) = (cmd.actor, rules(ctx.data));
    preview(w, ctx, cmd)?;
    let t = cmd.country(ctx.data, "country")?;
    let date = w.date;
    let mut a = args! {"from" => cref(me), "to" => cref(t), "country" => cref(t)};
    let (key, loud, by, step) = match cmd.action.trim_start_matches("nations.") {
        "list_person" => { let who = cmd.entity("who")?; a.insert("who".into(), json!(who)); if cmd.flag("lift") { ("person_delisted", 0, 0.0, Some((who, None))) } else { ("person_listed", 0, k.list[1], Some((who, Some(NamedKind::Listed)))) } }
        "indict" => { let who = EntityRef::Person(cmd.person(w, "person")?); a.insert("who".into(), json!(who)); ("person_charged", 1, k.charge[1], Some((who, Some(NamedKind::Charged)))) }
        _ => if cmd.str("step")? == "halt" { ("talks_broken", 2, k.silence[1], None) } else { ("talks_resumed", 2, 0.0, None) },
    };
    let cause = w.cause(Some(me), &format!("cause.{key}"), a.clone(), false);
    match step {
        Some((who, Some(kind))) => { w.diplomacy.marks.push(Named { by: me, on: t, who, kind, since: date, cause }); if kind == NamedKind::Listed { strike(w, ctx.data, me, t, SlightKind::Listed); } }
        Some((who, None)) => w.diplomacy.marks.retain(|m| !(m.by == me && m.who == who && m.kind == NamedKind::Listed)),
        None if key == "talks_broken" => { let ids: Vec<u32> = between(w, me, t).map(|o| o.id).collect(); w.diplomacy.offers.retain(|o| !ids.contains(&o.id)); w.diplomacy.silences.push((me, t, date)); }
        None => w.diplomacy.silences.retain(|x| (x.0, x.1) != (me, t)),
    }
    match key { "person_listed" => retort(w, ctx.data, me, t, RetortKind::Listed), "person_charged" => retort(w, ctx.data, me, t, RetortKind::Charged), "talks_broken" => retort(w, ctx.data, me, t, RetortKind::Silent), _ => {} }
    if by > 0.0 { shift(w, me, t, -by, 0.5); }
    let mut e = Event::new(key, k.news[loud]).country(me).country(t).cause(cause).args(a.clone());
    if let Some((who, _)) = step { e = e.entity(who); }
    w.emit(e);
    Ok(Outcome { args: a, ..Outcome::ok(&format!("result.{key}"), cause) })
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let (d, k) = (ctx.data, rules(ctx.data));
    let mut out = vec![];
    let iso = |x: CountryId| w.country(x).iso3.clone();
    let mut add = |act: &str, params: Value, key: &str, a: Args, v: Vec<(&str, f64)>| out.push(Candidate { action: format!("nations.{act}"), params, key: format!("option.{key}"), args: a, value: v.into_iter().map(|(g, x)| (g.to_string(), x)).collect() });
    let fresh = |u: &&Unmasked| w.date.months_since(u.date) < k.fresh && u.by != me;
    let mut authors: Vec<CountryId> = w.info.unmasked.iter().filter(fresh).filter(|u| u.against == me || allied(w, me, u.against)).map(|u| u.by).collect();
    authors.sort_unstable();
    authors.dedup();
    for by in authors.into_iter().filter(|x| w.country(*x).alive() && !at_war(w, me, *x)) {
        let own = if w.info.unmasked.iter().filter(fresh).any(|u| u.against == me && u.by == by) { designs::grievance(w, d, me, by) } else { 0.0 };
        let g = own.max(designs::solidarity(w, d, me, by));
        if g <= 0.0 { continue; }
        let team = suspects(w, d, by, |v| if own > 0.0 { v == me } else { allied(w, me, v) });
        let free = |kind: NamedKind| team.iter().copied().find(|p| !w.diplomacy.marked(me, EntityRef::Person(*p), kind));
        let named = free(NamedKind::Listed).map(|p| (EntityRef::Person(p), bite(w, me, p))).or_else(|| Some((EntityRef::Agency(by, 0), 0.0)).filter(|x| !w.diplomacy.marked(me, x.0, NamedKind::Listed)));
        if let Some((who, bite)) = named { add("list_person", json!({"country": iso(by), "who": who}), "list_person", args! {"who" => who, "country" => cref(by)}, values(w, d, me, by, RetortKind::Listed, g, bite).to_vec()); }
        if let Some(p) = free(NamedKind::Charged).filter(|_| own > 0.0) { let who = EntityRef::Person(p); add("indict", json!({"country": iso(by), "person": who}), "indict", args! {"who" => who, "country" => cref(by)}, values(w, d, me, by, RetortKind::Charged, g, 0.0).to_vec()); }
        if own > 0.0 && !w.diplomacy.silent(me, by) && !broken(w, me, by) {
            let lost = between(w, me, by).map(|o| crate::brain::appeal(w, ctx, me, o)).fold(0.0, f64::max);
            add("talks", json!({"country": iso(by), "step": "halt"}), "halt_talks", args! {"country" => cref(by)}, { let mut v = values(w, d, me, by, RetortKind::Silent, g, trade_share(w, by, me)).to_vec(); v[1].1 -= lost; v });
        }
    }
    for b in w.diplomacy.blows.iter().filter(|b| b.on == me && !b.settled && w.date.months_since(b.date) < k.fresh && !broken(w, me, b.by) && !at_war(w, me, b.by)) {
        let a = args! {"country" => cref(b.by)};
        match b.kind {
            SlightKind::Expelled => add("diplomatic_ties", json!({"country": iso(b.by), "step": "expel"}), "expel_back", a, vec![("prestige", k.pride), ("security", price(w, d, me, b.by, [0.0, crate::pacts::EXPEL]))]),
            SlightKind::Listed => if let Some(p) = w.country(b.by).politics.holder(Office::IntelligenceChief).filter(|p| !w.diplomacy.marked(me, EntityRef::Person(*p), NamedKind::Listed)) { let who = EntityRef::Person(p); add("list_person", json!({"country": iso(b.by), "who": who}), "list_back", args! {"who" => who, "country" => cref(b.by)}, vec![("prestige", k.pride), ("security", k.bite * bite(w, me, p) + price(w, d, me, b.by, k.list))]); },
        }
    }
    for x in w.diplomacy.silences.iter().filter(|x| x.0 == me && designs::grievance(w, d, me, x.1) <= 0.0) {
        add("talks", json!({"country": iso(x.1), "step": "resume"}), "resume_talks", args! {"country" => cref(x.1)}, vec![("security", -price(w, d, me, x.1, k.silence)), ("growth", trade_share(w, me, x.1))]);
    }
    out
}

pub fn view(w: &World, ctx: &Ctx, me: CountryId) -> Value {
    let d = &w.diplomacy;
    json!({
        "marks": d.marks.iter().filter(|m| m.by == me || m.on == me).map(|m| json!({"by": m.by, "on": m.on, "who": m.who, "name": w.name(ctx.data, m.who, &w.settings.lang), "kind": m.kind, "since": m.since})).collect::<Vec<_>>(),
        "silences": d.silences.iter().filter(|x| x.0 == me || x.1 == me).map(|x| json!({"by": x.0, "on": x.1, "since": x.2})).collect::<Vec<_>>(),
    })
}

use crate::{act, ai, disaster::*, loss::{tidy, whole}, money::DOUBT, stat::Stat};
use ni_core::{calls::{choices, seen, worth}, model::climate::*, prelude::*};
use std::collections::BTreeMap;
use EntityRef as E;

fn people(x: f64) -> Value { whole(tidy(x)) }
fn pct(x: f64) -> f64 { (x * 100.0).round() }
fn about(o: &Candidate) -> Option<u32> { o.params["disaster"].as_str().and_then(|s| s.parse().ok()) }
fn num(o: &Candidate, k: &str) -> f64 { o.params[k].as_f64().unwrap_or(0.0) }
fn named(g: &Disaster) -> Args { args! {"disaster" => format!("#disaster.{}", g.kind.id()), "region" => worst(g).map_or(E::Country(g.country), |s| E::Region(s.region))} }
fn told(x: &NextMonth) -> Args { args! {"dead" => people(x.dead), "displaced" => people(x.displaced * 1000.0), "met" => pct(x.met)} }

fn after(w: &World, d: &GameData, st: &Stat, g: &Disaster, list: &[&Candidate]) -> NextMonth {
    let (mut g, gdp) = (g.clone(), w.country(g.country).econ.m.gdp);
    for o in list {
        match o.action.as_str() {
            "climate.relief" => g.stock += num(o, "budget") * gdp,
            "climate.army" => g.troops = num(o, "troops"),
            "climate.reserves" => g.food += num(o, "weeks") / 4.0,
            "climate.quarantine" => g.measures = num(o, "level"),
            _ => {}
        }
    }
    ahead(w, d, st, g)
}

fn help(w: &World, d: &GameData, st: &Stat, g: &Disaster, list: &[&Candidate]) -> Option<Call> {
    let of = |k: &str| list.iter().copied().find(|o| o.action == format!("climate.{k}") && (k != "army" || num(o, "troops") > 0.0) && (k != "quarantine" || num(o, "level") > g.measures));
    let gdp = w.country(g.country).econ.m.gdp;
    let (relief, army) = (of("relief"), of("army"));
    let mut out: Vec<(Answer, Vec<&Candidate>)> = vec![];
    let paid = |a: Answer, o: &Candidate| { let n = need(w, g).max(1e-9); a.says("call.says.disaster.covers", args! {"n" => ((g.stock + num(o, "budget") * gdp) / n * 10.0).round() / 10.0}) };
    if let Some(o) = relief { out.push((paid(Answer::of("money", "reply.disaster.money", o), o), vec![o])); }
    if let Some(o) = army { match relief { Some(r) => out.push((paid(Answer::of("all", "reply.disaster.all", r).with(o), r), vec![r, o])), None => out.push((Answer::of("army", "reply.disaster.army", o), vec![o])) } }
    for (k, key) in [("quarantine", "reply.disaster.quarantine"), ("reserves", "reply.disaster.food"), ("appeal", "reply.disaster.appeal")] { if let Some(o) = of(k) { out.push((Answer::of(k, key, o), vec![o])); } }
    if let [(_, a), (_, b), ..] = &out[..] && relief.is_some() && army.is_some() && told(&after(w, d, st, g, a)) == told(&after(w, d, st, g, b)) { out.remove(1); }
    if out.is_empty() { return None; }
    let sum = |a: &Answer| worth(w.country(g.country), &a.value);
    while out.len() > choices(d).most { let i = (0..out.len()).min_by(|a, b| sum(&out[*a].0).total_cmp(&sum(&out[*b].0)))?; out.remove(i); }
    let idle = ahead(w, d, st, g.clone());
    let (grade, hoped) = (pct(g.grade), pct(expected(w, d, g.country)));
    let mut k = Call::situation(format!("disaster:{}", g.id), "disaster", "call.disaster", named(g), w.date, None)
        .now("call.why.disaster", args! {"dead" => people(g.dead), "displaced" => people(g.displaced * 1000.0), "loss" => people(g.loss + g.loss_crops)})
        .because("call.why.disaster_care", args! {"n" => pct(care(w, g, d))})
        .stake("call.stake.disaster", told(&idle)).stake("call.stake.disaster_judged", args! {"n" => grade, "hoped" => hoped});
    for (a, list) in out {
        let x = after(w, d, st, g, &list);
        let a = if list.iter().any(|o| o.action == "climate.appeal") { a.says("call.says.disaster.appeal", args! {"need" => people(need(w, g))}) } else { a.says("call.says.disaster.ahead", told(&x)) };
        k = k.reply(a);
    }
    Some(k.reply(Answer::quiet("none", "reply.disaster.none").says("call.says.disaster.ahead", told(&idle)).says("call.says.disaster.blame", args! {"n" => grade, "hoped" => hoped})))
}

fn offers(w: &World, d: &GameData, g: &Disaster, list: &[&Candidate]) -> Option<Call> {
    let set = |yes: bool| -> Vec<Candidate> { list.iter().map(|o| { let mut o = (*o).clone(); o.params["accept"] = json!(yes); o }).collect() };
    let usual: Vec<Candidate> = list.iter().filter(|o| o.params["accept"] == json!(true)).map(|o| (*o).clone()).collect();
    let (all, none) = (set(true), set(false));
    let sum = |v: &[Candidate]| v.iter().filter_map(|o| g.offers.iter().find(|x| x.accepted.is_none() && json!(w.country(x.from).iso3) == o.params["country"])).map(|x| ni_people::ops::fx(w, x.from, g.country, x.amount)).sum::<f64>();
    let bundle = |id: &str, key: &str, v: &[Candidate]| -> Option<Answer> { let mut it = v.iter(); let first = Answer::of(id, key, it.next()?); Some(it.fold(first, |a, o| a.with(o))) };
    let n = need(w, g).max(1e-9);
    let says = |a: Answer, v: &[Candidate]| a.says("call.says.offers.sum", args! {"n" => v.len(), "sum" => people(sum(v)), "months" => ((g.stock + sum(v)) / n * 10.0).round() / 10.0});
    let mut a = named(g);
    a.extend(args! {"n" => list.len(), "sum" => people(sum(&all))});
    let mut k = Call::situation(format!("aid:{}", g.id), "disaster", "call.aid_offers", a, w.date, None)
        .now("call.why.aid_need", args! {"need" => people(n), "met" => pct(g.met)})
        .stake("call.stake.aid", args! {"months" => (g.stock / n * 10.0).round() / 10.0});
    for o in list.iter().take(choices(d).most) { if let Some(x) = g.offers.iter().find(|x| x.accepted.is_none() && json!(w.country(x.from).iso3) == o.params["country"]) { k = k.because("call.why.aid_from", args! {"country" => E::Country(x.from), "sum" => people(ni_people::ops::fx(w, x.from, g.country, x.amount)), "n" => w.diplomacy.score(g.country, x.from).round()}); } }
    k = k.reply(says(bundle("all", "reply.aid.all", &all)?, &all));
    if !usual.is_empty() && usual.len() < all.len() { k = k.reply(says(bundle("friends", "reply.aid.friends", &usual)?, &usual)); }
    Some(k.reply(bundle("refuse", "reply.aid.refuse", &none)?.says("call.says.offers.refused", args! {"n" => none.len()})).reply(Answer::quiet("none", "reply.aid.none").says("call.says.offers.wait", args! {"n" => list.len()})))
}

fn message(w: &World, g: &Disaster, o: &Candidate) -> Call {
    let mut k = Call::situation(format!("toll:{}", g.id), "disaster", "call.toll", named(g), w.date, None)
        .now("call.why.toll", args! {"dead" => people(g.dead)}).stake("call.stake.toll", args! {"n" => pct(w.climate.care[g.country.i()].trust)});
    for t in [Tone::Truth, Tone::Calm, Tone::Silence] {
        let mut o = o.clone();
        if o.params["tone"] != json!(t.id()) { o.value = BTreeMap::new(); }
        o.params["tone"] = json!(t.id());
        let a = Answer::of(t.id(), &format!("reply.toll.{}", t.id()), &o);
        k = k.reply(if t == Tone::Truth { a.says("call.says.toll.truth", args! {"dead" => people(g.dead)}) } else { a.says("call.says.toll.lie", args! {"told" => people(g.dead * t.share()), "dead" => people(g.dead)}).says("call.says.toll.risk", args! {"n" => act::circle(w, g.country).len(), "trust" => pct(DOUBT * (1.0 - t.share()))}) });
    }
    k.reply(Answer::quiet("none", "reply.toll.none").says("call.says.toll.none", Args::new()))
}

fn sized(o: &Candidate, k: &str, x: f64) -> Candidate {
    let (mut o, part) = (o.clone(), x / num(o, k).max(1e-12));
    o.params[k] = json!(x);
    for v in o.value.values_mut() { *v *= part; }
    o
}

fn evacuate(w: &World, ctx: &Ctx, me: CountryId, o: &Candidate) -> Option<Call> {
    let Ok(E::Region(r)) = o.params["region"].as_str()?.parse::<E>() else { return None };
    let x = w.climate.warnings.iter().filter(|x| x.region == r).max_by(|a, b| (a.chance * a.force).total_cmp(&(b.chance * b.force)))?;
    let (dead, exposed) = act::at_risk(w, ctx.data, r, 1.0);
    let miss = pct(1.0 - x.chance as f64);
    let mut k = Call::situation(format!("evacuate:{}:{}", r.0, x.date.0), "disaster", "call.evacuate", args! {"region" => E::Region(r), "disaster" => format!("#disaster.{}", x.kind.id())}, w.date, Some(w.date))
        .now("call.why.warning", args! {"n" => pct(x.chance as f64), "exposed" => people(exposed * 1000.0)}).stake("call.stake.evacuate", args! {"dead" => people(dead)});
    for (id, part) in [("most", 1.0), ("some", choices(ctx.data).less)] {
        let o = sized(o, "share", num(o, "share") * part);
        let Some(p) = seen(w, ctx, me, &o) else { continue };
        k = k.reply(Answer::of(id, &format!("reply.evacuate.{id}"), &o).says("call.says.evacuate", args! {"n" => people(p.effects["evacuated"] * 1000.0), "saved" => people(p.effects["saved"]), "miss" => miss}));
    }
    Some(k.reply(Answer::quiet("none", "reply.evacuate.none").says("call.says.evacuate_none", args! {"n" => pct(x.chance as f64), "dead" => people(dead)})))
}

fn rebuild(w: &World, ctx: &Ctx, me: CountryId, o: &Candidate) -> Option<Call> {
    let Ok(E::Region(r)) = o.params["region"].as_str()?.parse::<E>() else { return None };
    let gdp = w.country(me).econ.m.gdp.max(1e-9);
    let plan = num(o, "budget");
    let full = seen(w, ctx, me, o)?.effects["full_cost"] / gdp;
    let share = |x: f64| (x * 1000.0).round() / 10.0;
    let now = share(w.region(r).damage);
    let mut k = Call::situation(format!("rebuild:{}", r.0), "disaster", "call.rebuild", args! {"region" => E::Region(r)}, w.date, None)
        .now("call.why.ruins", args! {"n" => now, "sum" => people(full * gdp)}).stake("call.stake.ruins", args! {"n" => now});
    let rule = choices(ctx.data);
    for (id, x) in [("full", full), ("plan", plan.min(full)), ("half", plan.min(full) * rule.less)] {
        if id == "full" && full < plan * rule.apart { continue; }
        let o = sized(o, "budget", x);
        let Some(p) = seen(w, ctx, me, &o) else { continue };
        k = k.reply(Answer::of(id, &format!("reply.rebuild.{id}"), &o).says("call.says.rebuild", args! {"month" => people(p.effects["monthly"]), "months" => p.effects["months"], "old" => now, "new" => share(p.effects["damage_after"])}));
    }
    Some(k.reply(Answer::quiet("none", "reply.rebuild.none").says("call.says.rebuild_none", args! {"n" => now})))
}

pub fn calls(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Call> {
    if w.climate.calm || !w.country(me).played() { return vec![]; }
    let (d, st) = (ctx.data, crate::stat(ctx.data));
    let all = ai::candidates(w, ctx, me);
    let mut out = vec![];
    for g in w.climate.active().filter(|g| g.country == me) {
        let (asked, rest): (Vec<&Candidate>, Vec<&Candidate>) = all.iter().filter(|o| about(o) == Some(g.id)).partition(|o| o.action == "climate.answer");
        out.extend(help(w, d, st, g, &rest));
        if !asked.is_empty() { out.extend(offers(w, d, g, &asked)); }
        out.extend(rest.iter().find(|o| o.action == "climate.message").map(|o| message(w, g, o)));
    }
    for o in &all { match o.action.as_str() { "climate.evacuate" => out.extend(evacuate(w, ctx, me, o)), "climate.rebuild" => out.extend(rebuild(w, ctx, me, o)), _ => {} } }
    out
}

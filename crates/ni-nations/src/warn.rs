use crate::{brain, demands, menace::Field, power::{allied, at_war}};
use ni_core::prelude::*;
use ni_people::{rules::rules as book, station};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use EntityRef as E;

#[derive(Deserialize)]
pub struct Rules { pub cold: f64, pub bands: [f64; 3], pub told: f64, pub news: [f64; 3], pub arm: f64, pub shown: f64, pub heard: f64 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/warnings.json").expect("nations/warnings.json")).expect("nations/warnings.json")) }

pub type Plans = BTreeMap<(CountryId, CountryId), f64>;
pub fn plans(w: &World, ctx: &Ctx) -> Plans {
    let field = Field::new(w, ctx.data);
    let cold = rules(ctx.data).cold;
    let ids: Vec<CountryId> = w.country_ids().filter(|c| { let x = w.country(*c); x.alive() && x.full() && !x.played() && w.country_ids().any(|y| y != *c && w.diplomacy.score(*c, y) < cold) }).collect();
    let all: Vec<Vec<((CountryId, CountryId), f64)>> = ids.par_iter().map(|b| {
        let c = w.country(*b);
        let list = brain::candidates(w, ctx, *b);
        let best = list.iter().map(|o| brain::worth(c, o)).fold(1e-9, f64::max);
        list.iter().filter(|o| o.action == "nations.war" || o.action == "nations.demand" && o.params["means"] == "war").filter_map(|o| { let on = ctx.data.find_country(o.params["country"].as_str()?)?; Some(((*b, on), (brain::worth(c, o) / best).clamp(0.0, 1.0))) }).collect()
    }).collect();
    let mut out = Plans::new();
    for (k, x) in all.into_iter().flatten() { let v = out.entry(k).or_default(); *v = v.max(x); }
    for t in w.diplomacy.threats.iter().filter(|t| !t.resolved && t.action == "war" && !w.country(t.from).played()) { let v = out.entry((t.from, t.to)).or_default(); *v = if demands::meant(w, ctx.data, &field, t) { 1.0 } else { 0.0 }; }
    for t in w.diplomacy.threats.iter().filter(|t| !t.resolved && t.action == "war" && w.country(t.from).played()) { out.insert((t.from, t.to), f64::from(w.country(t.from).military.mobilization.min(2)) / 2.0); }
    out
}
pub fn truth(w: &World, plans: &Plans, me: CountryId, about: CountryId, kind: Peal) -> (f64, CountryId) {
    let co = w.country(about);
    match kind {
        Peal::Attack => plans.iter().filter(|((by, on), _)| *by == about && *on != about && (*on == me || allied(w, *on, me) || w.country(me).services.focus.contains(&about))).map(|((_, on), x)| (*x, *on)).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).unwrap_or((0.0, me)),
        Peal::Coup => (co.politics.plot.as_ref().map_or(0.0, |p| p.strength).clamp(0.0, 1.0), about),
        Peal::Unrest => (co.unrest().max(co.politics.revolt).clamp(0.0, 1.0), about),
    }
}
fn places(w: &World, about: CountryId, kind: Peal) -> &'static [&'static str] {
    match kind {
        Peal::Attack => &["ministry", "staff"],
        Peal::Coup => if w.country(about).politics.plot.as_ref().is_some_and(|p| p.pillar == 1) { &["service"] } else { &["staff", "service"] },
        Peal::Unrest => &["ministry"],
    }
}
pub fn access(w: &World, d: &GameData, me: CountryId, about: CountryId, kind: Peal) -> (f64, f64) {
    let s = &w.country(me).services;
    if me == about {
        let own = w.country(me).politics.plot.as_ref().is_some_and(|p| p.pillar == 1) && kind == Peal::Coup;
        return (if own { 0.0 } else { (s.counter * s.loyalty).clamp(0.0, 1.0) }, 0.0);
    }
    let (mut blind, mut fed) = (1.0 - f64::from(s.intel.get(about.i()).copied().unwrap_or(0.0)).clamp(0.0, 1.0), 0.0f64);
    for p in places(w, about, kind) { let (a, b) = station::sight(w, d, me, about, p); blind *= 1.0 - a; fed = 1.0 - (1.0 - fed) * (1.0 - b); }
    (1.0 - blind, fed)
}
fn bluff(w: &World, d: &GameData, me: CountryId, about: CountryId) -> f64 {
    let rule = &book(d).intel;
    let known = f64::from(w.country(me).services.intel.get(about.i()).copied().unwrap_or(0.0));
    w.country(me).services.findings.iter().filter(|f| !f.truth && f.key == "finding.people.metric" && f.about == E::Country(about) && f.args.get("id").and_then(Value::as_str) == Some("military")).map(|f| f.confidence * f.args.get("value").and_then(Value::as_f64).unwrap_or(0.0) * 0.5f64.powf(f64::from(w.date.months_since(f.date)) / rule.lie_half) * (1.0 - rule.lie_known * known)).fold(0.0, f64::max).clamp(0.0, 1.0)
}
pub fn watched(w: &World, d: &GameData, me: CountryId) -> Vec<(CountryId, Peal)> {
    let co = w.country(me);
    let cold = rules(d).cold;
    let mut v = vec![(me, Peal::Coup), (me, Peal::Unrest)];
    for x in w.country_ids().filter(|x| *x != me && w.country(*x).alive()) {
        let (focus, calm) = (co.services.focus.contains(&x), !at_war(w, me, x));
        let foe = calm && (w.diplomacy.score(me, x) < cold || w.diplomacy.score(x, me) < cold || w.diplomacy.threats.iter().any(|t| !t.resolved && t.from == x && t.to == me));
        if foe { v.push((x, Peal::Attack)); }
        if focus { if !foe && calm { v.push((x, Peal::Attack)); } v.push((x, Peal::Coup)); v.push((x, Peal::Unrest)); }
    }
    v
}
pub fn band(r: &Rules, level: f64) -> u8 { r.bands.iter().filter(|x| level >= **x).count() as u8 }
pub fn opening(w: &mut World, ctx: &Ctx) { read(w, ctx); }
pub fn month(w: &mut World, ctx: &Ctx) { for e in read(w, ctx) { w.emit(e); } }
fn read(w: &mut World, ctx: &Ctx) -> Vec<Event> {
    let d = ctx.data;
    let (r, rule, now) = (rules(d), &book(d).intel, w.date);
    let plans = plans(w, ctx);
    let old = std::mem::take(&mut w.diplomacy.warnings);
    let was: BTreeMap<(CountryId, CountryId, Peal), &Omen> = old.iter().map(|x| ((x.by, x.about, x.kind), x)).collect();
    let fade = 0.5f64.powf(1.0 / rule.lie_half);
    let ids: Vec<CountryId> = w.country_ids().filter(|c| w.country(*c).full()).collect();
    let w0: &World = w;
    let new: Vec<Omen> = ids.par_iter().flat_map_iter(|me| watched(w0, d, *me).into_iter().map(|(about, kind)| {
        let (see, fed) = access(w0, d, *me, about, kind);
        let (real, on) = truth(w0, &plans, *me, about, kind);
        let calm = real * (1.0 - fed);
        let shown = if kind == Peal::Attack { calm + (1.0 - calm) * bluff(w0, d, *me, about) } else { calm };
        let past = was.get(&(*me, about, kind));
        let pull = 1.0 - (1.0 - see) * (1.0 - fed);
        let level = past.map_or(shown * pull, |p| p.level + (shown - p.level) * pull);
        let kept = past.map_or(0.0, |p| p.sure * fade);
        Omen { by: *me, about, on, kind, level, sure: pull.max(kept), fresh: if pull >= kept { now } else { past.map_or(now, |p| p.fresh) }, band: past.map_or(0, |p| p.band), since: past.map_or(now, |p| p.since) }
    }).collect::<Vec<_>>()).collect();
    let mut news = vec![];
    let new: Vec<Omen> = new.into_iter().map(|mut x| {
        let b = band(r, x.level);
        if b != x.band { x.since = now; if b > x.band && x.sure >= r.told { news.push((x.clone(), b)); } x.band = b; }
        x
    }).collect();
    w.diplomacy.warnings = new;
    news.into_iter().map(|(x, b)| {
        let args = args! {"country" => E::Country(x.about), "on" => E::Country(x.on), "level" => format!("#warning.band.{b}"), "sure" => (x.sure * 100.0).round()};
        let key = format!("nations.warning_{}{}", x.kind.id(), if x.about == x.by { "_home" } else { "" });
        Event::new(&key, r.news[usize::from(b) - 1]).args(args).country(x.by).entity(E::Country(x.about)).secret(vec![x.by])
    }).collect()
}
pub fn alarm(w: &World, me: CountryId, about: CountryId) -> f64 { w.diplomacy.warnings.iter().find(|x| x.by == me && x.about == about && x.kind == Peal::Attack && x.on == me).map_or(0.0, |x| x.level * x.sure) }
pub fn say(w: &World, d: &GameData, x: &Omen, lang: &str) -> String {
    let home = if x.about == x.by { "_home" } else { "" };
    let args = args! {"country" => E::Country(x.about), "on" => E::Country(x.on), "level" => format!("#warning.band.{}", x.band), "sure" => (x.sure * 100.0).round()};
    w.render(d, lang, &format!("warning.{}{home}", x.kind.id()), &args)
}
pub fn view(w: &World, d: &GameData, me: CountryId, lang: &str) -> Value {
    let r = rules(d);
    let mut v: Vec<&Omen> = w.late().diplomacy.warnings.iter().filter(|x| x.by == me && (x.level >= r.shown || x.about == me || w.country(me).services.focus.contains(&x.about))).collect();
    v.sort_by(|a, b| b.band.cmp(&a.band).then((b.level * b.sure).total_cmp(&(a.level * a.sure))).then(a.about.cmp(&b.about)).then(a.kind.cmp(&b.kind)));
    json!({"bands": r.bands, "list": v.iter().map(|x| json!({"about": x.about, "name": w.name(d, E::Country(x.about), lang), "on": x.on, "kind": x.kind.id(), "home": x.about == me, "text": say(w, d, x, lang), "level": x.level, "band": x.band, "sure": x.sure, "fresh": x.fresh, "stale": w.date.months_since(x.fresh) > 1, "since": x.since})).collect::<Vec<_>>()})
}
pub fn heard(w: &World, d: &GameData, me: CountryId, lang: &str) -> Vec<Value> {
    let r = rules(d);
    let mut v: Vec<&Omen> = w.late().diplomacy.warnings.iter().filter(|x| x.by == me && x.band > 0).collect();
    v.sort_by(|a, b| (b.level * b.sure).total_cmp(&(a.level * a.sure)).then(a.about.cmp(&b.about)));
    v.into_iter().take(r.heard as usize).map(|x| json!({"what_they_say": say(w, d, x, lang), "how_sure_0_to_1": (x.sure * 100.0).round() / 100.0, "months_since_a_good_source": w.date.months_since(x.fresh)})).collect()
}

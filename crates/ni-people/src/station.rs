use crate::{attitude::at_war, ops::margin_abroad, rules::{OpsRules, rules as book}};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use EntityRef as E;

pub const PLACES: [&str; 3] = ["ministry", "staff", "service"];

#[derive(Deserialize)]
pub struct Rules { pub needs: Vec<String>, pub bare: f64, pub rebuild: f64, pub exposed: f64, pub human: f64, pub wealth: f64, pub desk: f64, pub slope: f64, pub roles: BTreeMap<String, String> }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("people/stations.json").expect("people/stations.json")).expect("people/stations.json")) }

pub fn embassy(w: &World, a: CountryId, c: CountryId) -> bool { let k = (a.min(c), a.max(c)); w.country(c).alive() && !at_war(w, a, c) && !w.diplomacy.broken.iter().any(|x| (x.0, x.1) == k) }
fn most(w: &World, d: &GameData, a: CountryId, c: CountryId) -> f64 { if embassy(w, a, c) { 1.0 } else { rules(d).bare } }
pub fn at(w: &World, d: &GameData, a: CountryId, c: CountryId) -> f64 { let top = most(w, d, a, c); w.country(a).services.posts.get(c.i()).map_or(top, |x| f64::from(*x).min(top)) }
pub fn needs(d: &GameData, kind: &str) -> bool { rules(d).needs.iter().any(|x| x == kind) }
pub fn eyes(w: &World, d: &GameData, a: CountryId, c: CountryId) -> f64 { 1.0 - rules(d).human * (1.0 - at(w, d, a, c)) }
pub fn pace(w: &World, d: &GameData, o: &Operation) -> f64 {
    match crate::ops::target_country(w, o.target) { Some(c) if c != o.actor && needs(d, &o.kind) => at(w, d, o.actor, c), _ => 1.0 }
}
pub fn exposed(w: &World, d: &GameData, a: CountryId, c: CountryId, kind: &str) -> f64 { if a != c && needs(d, kind) { rules(d).exposed * (1.0 - at(w, d, a, c)) } else { 0.0 } }
pub fn leave(w: &mut World, d: &GameData, host: CountryId, of: CountryId, part: f64, closed: bool) {
    let now = at(w, d, of, host);
    let n = w.countries.len();
    let all: Vec<f32> = (0..n).map(|i| at(w, d, of, CountryId(i as u16)) as f32).collect();
    let s = &mut w.country_mut(of).services;
    if s.posts.len() < n { s.posts = all; }
    s.posts[host.i()] = if closed { now.min(rules(d).bare) } else { now * (1.0 - part) } as f32;
}
pub fn month(w: &mut World, d: &GameData) {
    let (r, quick) = (rules(d), book(d).intel.focus[0]);
    let next: Vec<Vec<f32>> = w.countries.iter().map(|co| {
        if !co.full() { return co.services.posts.clone(); }
        w.slots().map(|c| { let speed = if co.services.focus.contains(&c) { quick } else { 1.0 }; (at(w, d, co.id, c) + speed / r.rebuild).min(most(w, d, co.id, c)) as f32 }).collect()
    }).collect();
    for (co, v) in w.countries.iter_mut().zip(next) { co.services.posts = v; }
}

pub fn role(d: &GameData, place: &str) -> Role { let id = rules(d).roles.get(place).map_or("diplomat", String::as_str); crate::make::ROLES.into_iter().find(|r| crate::make::role_id(*r) == id).expect("a role of people/stations.json") }
pub fn mood(w: &World, c: CountryId, place: &str) -> f64 {
    let co = w.country(c);
    let content = match place {
        "staff" => co.politics.pillars[0],
        "service" => co.politics.pillars[1],
        _ => co.regions.iter().map(|r| r.groups[GroupKind::PublicServants.i()].approval * r.pop.total()).sum::<f64>() / co.population().max(1e-9),
    };
    (2.0 * content - 1.0).clamp(-1.0, 1.0)
}
pub fn normal(d: &GameData, x: f64) -> f64 { 1.0 / (1.0 + (-rules(d).slope * x).exp()) }
pub fn wary(w: &World, d: &GameData, c: CountryId, place: &str) -> bool {
    let months = crate::hold::rules(d).cover_months;
    w.ops.iter().rev().any(|o| o.kind == "source" && o.target == E::Country(c) && of(o) == place && !crate::hold::live(o) && o.case.noticed.is_some_and(|t| w.date.months_since(t) < months))
}
pub fn of(o: &Operation) -> &str { o.params.get("place").and_then(Value::as_str).unwrap_or_default() }
pub fn willing(w: &World, d: &GameData, a: CountryId, c: CountryId, place: &str, budget: f64) -> f64 {
    let rs = book(d);
    let rule: &OpsRules = &rs.ops;
    let t = crate::make::usual(d, role(d, place));
    let guard = if wary(w, d, c, place) { crate::hold::rules(d).cover } else { 0.0 };
    let mind = crate::ops::Mind { own: mood(w, c, place), us: (w.diplomacy.score(c, a) / 100.0).clamp(-1.0, 1.0), wealth: rules(d).wealth * crate::make::income_unit(w, c), hook: 0.0 };
    let (m, pay) = crate::ops::lean(w, a, c, &mind, &t, budget, rs);
    let spread = rs.make.trait_spread * (pay.powi(2) + rule.recruit[3].powi(2) + rule.recruit[4].powi(2) + rule.recruit[5].powi(2)).sqrt();
    normal(d, (m + margin_abroad(w, d, a, c, guard) * rule.recruit_craft) / spread.max(1e-9)).clamp(rule.chance_range[0], rule.chance_range[1])
}
pub fn reports(d: &GameData, place: &str) -> f64 { let rs = book(d); normal(d, (crate::make::usual(d, role(d, place)).loyalty - rs.ops.report_from) / rs.make.trait_spread) }

fn held(o: &Operation, a: CountryId, c: CountryId, place: &str) -> Option<(f64, bool)> {
    let h = o.case.hold.as_ref()?;
    let sector = o.params.get("sector").and_then(Value::as_str);
    let there = o.kind == "source" && of(o) == place || o.kind == "implant" && matches!((place, sector), ("ministry", Some("government")) | ("staff", Some("military")));
    (o.actor == a && o.target == E::Country(c) && there && crate::hold::live(o)).then_some((h.depth, h.turned.is_some()))
}
pub fn sight(w: &World, d: &GameData, a: CountryId, c: CountryId, place: &str) -> (f64, f64) {
    let pace = at(w, d, a, c);
    let wanted = role(d, place);
    let mut all: Vec<(f64, bool)> = w.ops.iter().filter_map(|o| { let x = held(o, a, c, place)?; Some((x.0 * if o.kind == "source" { pace } else { 1.0 }, x.1)) }).collect();
    all.extend(w.ties.dependents(E::Country(a)).filter(|t| t.kind == TieKind::Agent).filter_map(|t| { let E::Person(p) = t.from else { return None }; let x = w.person(p); (x.country == c && x.active() && (x.roles[0] == wanted || place == "ministry" && x.office.is_some())).then_some((t.strength * pace, false)) }));
    all.extend(w.ops.iter().filter(|o| o.actor == a && o.kind == "recruit" && crate::hold::going(o)).filter_map(|o| { let E::Person(p) = o.target else { return None }; let x = w.person(p); (x.country == c && x.roles[0] == wanted).then(|| o.case.hold.as_ref().map(|h| (h.depth * pace, h.turned.is_some()))).flatten() }));
    let sum = |fed: bool| 1.0 - all.iter().filter(|x| x.1 == fed).fold(1.0, |k, x| k * (1.0 - x.0.clamp(0.0, 1.0)));
    (sum(false), sum(true))
}
pub fn view(w: &World, d: &GameData, a: CountryId, lang: &str) -> Vec<Value> {
    let shut = |c: CountryId| !embassy(w, a, c);
    let mut v: Vec<(CountryId, f64)> = w.country_ids().filter(|c| *c != a && w.country(*c).full()).map(|c| (c, at(w, d, a, c))).filter(|x| x.1 < 0.995 || w.country(a).services.focus.contains(&x.0)).collect();
    v.sort_by(|x, y| x.1.total_cmp(&y.1).then(x.0.cmp(&y.0)));
    v.into_iter().map(|(c, x)| json!({"country": c, "name": w.name(d, E::Country(c), lang), "share": x, "embassy": !shut(c), "months": ((most(w, d, a, c) - x).max(0.0) * rules(d).rebuild / if w.country(a).services.focus.contains(&c) { book(d).intel.focus[0] } else { 1.0 }).ceil()})).collect()
}
pub fn brief(w: &World, d: &GameData, a: CountryId, lang: &str) -> Value {
    let part = |x: f64| (x * 100.0).round() / 100.0;
    let weak: Vec<Value> = view(w, d, a, lang).into_iter().filter(|x| x["share"].as_f64().is_some_and(|s| s < 0.995)).take(6).map(|x| json!({"country": x["name"], "our_people_there_as_a_part_of_a_full_station": part(x["share"].as_f64().unwrap_or(0.0)), "embassy_open": x["embassy"]})).collect();
    json!({"states_where_our_station_is_not_full": weak, "evidence_0_to_1_a_court_wants_before_we_watch_a_citizen": part(crate::oversight::asked(w, d, a)), "how_gravely_0_to_1_an_unlawful_order_at_home_counts_if_it_comes_out": part(crate::oversight::courts(w, d, a))})
}

use crate::{make::{clamp01, policy}, ops::{Kind, evidence}, rules::rules as book};
use ni_core::prelude::*;
use serde::Deserialize;
use EntityRef as E;

#[derive(Deserialize)]
pub struct Rules { pub warrant: Vec<String>, pub never: Vec<String>, pub shown: f64 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("people/oversight.json").expect("people/oversight.json")).expect("people/oversight.json")) }

pub fn courts(w: &World, d: &GameData, c: CountryId) -> f64 { clamp01(policy(w, d, c, "judicial_independence")) }
pub fn asked(w: &World, d: &GameData, c: CountryId) -> f64 { courts(w, d, c) * (1.0 - clamp01(policy(w, d, c, "surveillance"))) }
pub fn grounds(w: &World, d: &GameData, c: CountryId, p: PersonId) -> f64 {
    let case = w.interest.probes.iter().filter(|q| q.country == c && q.who == p && q.stage.open()).map(|q| q.evidence).fold(0.0, f64::max);
    let met = w.ops.iter().any(|o| o.target == E::Person(p) && o.actor != c && crate::hold::offer(o) && o.detected_by.contains(&c) && w.date.months_since(o.case.noticed.unwrap_or(o.started)) < crate::hold::rules(d).report);
    evidence(w, c, p, book(d)).max(case).max(if met { 1.0 } else { 0.0 })
}
pub fn minds(d: &GameData, kind: &str) -> bool { let r = rules(d); r.warrant.iter().chain(&r.never).any(|x| x == kind) }
pub fn outside(w: &World, d: &GameData, a: CountryId, kind: &str, harsh: bool, target: E) -> f64 {
    if crate::ops::target_country(w, target) != Some(a) { return 0.0; }
    let r = rules(d);
    if r.never.iter().any(|x| x == kind) || harsh { return courts(w, d, a); }
    if !r.warrant.iter().any(|x| x == kind) { return 0.0; }
    let E::Person(p) = target else { return 0.0 };
    (asked(w, d, a) - grounds(w, d, a, p)).max(0.0)
}
pub fn breach(o: &Operation) -> f64 { o.params.get("outside").and_then(Value::as_f64).unwrap_or(0.0) }
pub fn weight(k: &Kind, outside: f64) -> f64 { k.wrong + (1.0 - k.wrong) * outside }

pub fn member(w: &World, c: CountryId) -> Option<PersonId> {
    let p = &w.country(c).politics;
    if !p.regime.democratic() || p.seats_total == 0 { return None; }
    let seats = |i: usize| p.parties[i].seats;
    let first = (0..p.parties.len()).filter(|i| p.parties[*i].dissolved.is_none() && seats(*i) > 0 && !p.governing(*i as u8)).max_by(|a, b| seats(*a).cmp(&seats(*b)).then(b.cmp(a)))?;
    w.people.iter().filter(|x| x.country == c && x.active() && x.party == Some(first as u8) && p.parties[first].leader != Some(x.id)).max_by(|x, y| x.influence.total_cmp(&y.influence).then(y.id.cmp(&x.id))).map(|x| x.id).or(p.parties[first].leader)
}
pub fn told(w: &World, d: &GameData, a: CountryId, kind: &str, target: E, outside: f64) -> Option<PersonId> {
    if !minds(d, kind) || outside > 0.0 || crate::ops::target_country(w, target) != Some(a) { return None; }
    member(w, a).filter(|p| target != E::Person(*p))
}

pub fn came_out(w: &mut World, ctx: &Ctx, i: usize, cause: CauseId) {
    let (c, grave) = (w.ops[i].actor, breach(&w.ops[i]));
    if grave <= 0.0 { return; }
    let boss = w.country(c).politics.leader();
    let chief = w.country(c).politics.holder(Office::IntelligenceChief);
    let who = w.ops[i].insiders.iter().map(|x| x.person).filter(|p| { let x = w.person(*p); *p != boss && x.country == c && x.active() && (x.office.is_some() || matches!(x.employer, Some(E::Agency(..)))) }).max_by(|a, b| w.person(*a).influence.total_cmp(&w.person(*b).influence).then(b.cmp(a))).or(chief.filter(|p| w.person(*p).active()));
    let Some(p) = who else { return };
    let year = w.date.year();
    w.person_mut(p).secrets.push(Secret { key: "unlawful_order".into(), args: args! {"year" => year}, severity: grave, known_by: vec![], public: true, fake: false });
    crate::interest::risk::open(w, ctx, c, p, "reported", grave);
    let args = args! {"who" => E::Person(p), "country" => E::Country(c), "kind" => format!("#op.{}", w.ops[i].kind), "target" => w.ops[i].target};
    crate::ops::public_event(w, &[c], "people.outside_law", rules(ctx.data).shown * grave, args, &[E::Person(p)], Some(cause));
}

pub fn view(w: &World, d: &GameData, c: CountryId, lang: &str) -> Value {
    let months = crate::hold::rules(d).report;
    let past: Vec<&Operation> = w.ops.iter().filter(|o| o.actor == c && breach(o) > 0.0 && w.date.months_since(o.started) < months).collect();
    let sits = member(w, c);
    json!({
        "courts": courts(w, d, c), "asked": asked(w, d, c), "law": policy(w, d, c, "surveillance"), "months": months,
        "member": sits.map(|p| json!({"id": E::Person(p), "name": w.name(d, E::Person(p), lang), "party": w.person(p).party.map(|i| w.name(d, E::Party(c, i), lang))})),
        "outside": past.len(), "out": past.iter().filter(|o| o.published.is_some()).count(),
    })
}

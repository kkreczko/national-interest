use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
pub struct Rules { pub open: BTreeMap<String, Open>, pub refusals: Vec<Record>, pub outlook: f64, pub trade_alone: Vec<String> }
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Open { pub continent: Option<String>, pub states: Vec<String>, pub outside: Vec<String> }
#[derive(Deserialize)]
pub struct Record { pub country: String, pub bloc: String, pub date: String, #[serde(default)] pub yes: Option<f64> }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/blocs.json").expect("nations/blocs.json")).expect("nations/blocs.json")) }

pub fn mood(c: &Country) -> f64 {
    let (mut s, mut n) = (0.0, 0.0);
    for g in c.regions.iter().flat_map(|r| &r.groups) { s += g.views[3] * g.size; n += g.size; }
    s / f64::max(n, 1e-9)
}
pub fn init(w: &mut World, ctx: &Ctx) {
    let k = rules(ctx.data);
    w.diplomacy.trade_alone = k.trade_alone.clone();
    let mut past: Vec<(Date, &Record)> = k.refusals.iter().filter_map(|r| { let (y, m) = r.date.split_once('-')?; Some((Date::new(y.parse().ok()?, m.parse().ok()?), r)) }).filter(|r| r.0 < w.date).collect();
    past.sort_by_key(|r| r.0);
    for (since, r) in past {
        let Some(c) = ctx.data.find_country(&r.country).filter(|c| w.country(*c).alive() && !w.country(*c).in_bloc(&r.bloc)) else { continue };
        note(w, Refusal { country: c, bloc: r.bloc.clone(), since, bound: w.date, yes: r.yes, mood: mood(w.country(c)) });
    }
}
fn note(w: &mut World, r: Refusal) {
    w.diplomacy.refusals.retain(|x| x.country != r.country || x.bloc != r.bloc);
    w.diplomacy.refusals.push(r);
}
pub fn refusal<'a>(w: &'a World, c: CountryId, bloc: &str) -> Option<&'a Refusal> { w.diplomacy.refusals.iter().find(|r| r.country == c && r.bloc == bloc) }
pub fn support(w: &World, d: &GameData, r: &Refusal) -> Option<f64> {
    let yes = r.yes?.clamp(1e-3, 1.0 - 1e-3);
    let x = (yes / (1.0 - yes)).ln() - rules(d).outlook * (mood(w.country(r.country)) - r.mood);
    Some(1.0 / (1.0 + (-x).exp()))
}
pub fn left(w: &mut World, c: CountryId, bloc: &str) { let r = Refusal { country: c, bloc: bloc.into(), since: w.date, bound: w.date, yes: None, mood: mood(w.country(c)) }; note(w, r); }
pub fn vote(w: &mut World, d: &GameData, c: CountryId, bloc: &str) -> Option<CauseId> {
    let r = refusal(w, c, bloc).cloned()?;
    w.diplomacy.refusals.retain(|x| x.country != c || x.bloc != bloc);
    let yes = support(w, d, &r)?;
    let a = args! {"country" => cref(c), "bloc" => bloc, "yes" => (yes * 1000.0).round() / 10.0};
    let cause = w.cause(Some(c), "cause.bloc_vote", a.clone(), false);
    let won = yes > 0.5;
    if !won { let now = Refusal { since: w.date, bound: w.date, yes: Some(yes), mood: mood(w.country(c)), ..r }; note(w, now); }
    w.emit(Event::new(if won { "bloc_vote_yes" } else { "bloc_vote_no" }, 66.0).country(c).cause(cause).args(a));
    (!won).then_some(cause)
}
fn pledged(w: &World, bloc: &str) -> bool { w.diplomacy.treaties.iter().any(|t| t.name.as_deref() == Some(bloc) && matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact)) }
pub fn would_ask(w: &World, ctx: &Ctx, near: &[BTreeSet<CountryId>], me: CountryId, bloc: &str) -> bool {
    let c = w.country(me);
    let Some(open) = rules(ctx.data).open.get(bloc) else { return false };
    if open.continent.as_ref().is_some_and(|x| *x != ctx.data.countries[me.i()].continent) || !open.states.is_empty() && !open.states.contains(&c.iso3) || open.outside.iter().any(|b| c.in_bloc(b)) { return false; }
    if pledged(w, bloc) && neutral(w, near, me) || bloc_terms(w, ctx, me, bloc)[0].1 <= 0.0 { return false; }
    let Some(r) = refusal(w, me, bloc) else { return true };
    let p = &c.politics;
    let wants = p.government.coalition.first().and_then(|i| p.parties.get(*i as usize)).is_some_and(|q| q.views[3] < 0.0);
    wants && p.elections.iter().any(|e| e.date > r.bound && e.date < p.government.since.plus(1)) && support(w, ctx.data, r).is_none_or(|x| x > 0.5)
}

pub fn union_of(w: &World, c: CountryId) -> Option<&Treaty> { w.diplomacy.treaties.iter().find(|t| t.kind == TreatyKind::CustomsUnion && t.members.contains(&c) && t.name.as_ref().is_some_and(|n| !w.diplomacy.trade_alone.contains(n))) }
pub fn trades_alone(w: &World, a: CountryId, b: CountryId) -> bool { union_of(w, a).is_none() && union_of(w, b).is_none() }

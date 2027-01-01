use crate::{menace::{self, Field}, power::{at_war, wars_of}};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Rules { pub clash: f64, pub answer: f64, pub race: f64, pub habit: f64, pub least: f64, pub news: [f64; 2] }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/guard.json").expect("nations/guard.json")).expect("nations/guard.json")) }

#[derive(Deserialize)]
struct Shares { starts: BTreeMap<i32, BTreeMap<String, f64>> }
fn shares(d: &GameData) -> &'static Shares { d.table(|d| serde_json::from_value(d.extra("world/defence.json").expect("world/defence.json")).expect("world/defence.json")) }

fn danger(w: &World, k: &Rules, c: CountryId, threat: impl Fn(CountryId) -> f64) -> f64 { 1.0 - w.country_ids().filter(|x| *x != c).map(|x| 1.0 - k.clash * threat(x)).product::<f64>() }
pub fn chance(w: &World, k: &Rules, c: CountryId) -> f64 { danger(w, k, c, |x| w.diplomacy.threat(c, x)) }
fn pushed(k: &Rules, danger: f64, web: f64) -> f64 { (k.answer * danger).exp() * (1.0 + web).powf(k.race) }
pub fn before_war(w: &World, d: &GameData, f: &Field, c: CountryId) -> Option<f64> {
    let since = wars_of(w, c).map(|x| x.since).min()?;
    if w.date.months_since(since) <= 1 { return None; }
    let share = *shares(d).starts.iter().rev().find(|x| Date::new(*x.0, 1) <= since)?.1.get(&w.country(c).iso3)?;
    let k = rules(d);
    let then = danger(w, k, c, |x| if at_war(w, c, x) { f.menace(w, d, c, x).before() } else { w.diplomacy.threat(c, x) });
    Some(share / pushed(k, then, web(w, d, f, c)))
}
pub fn web(w: &World, d: &GameData, f: &Field, c: CountryId) -> f64 {
    let k = menace::book(d);
    w.country_ids().filter(|x| *x != c && w.diplomacy.threat(c, *x) > 0.0).map(|x| k.dislike(w.diplomacy.score(c, x)) * f.power(x) * f.nearness(w, k, x, c)).sum::<f64>() / f.power(c).max(1e-6)
}
const GONE: f64 = -1.0;
pub fn month(w: &mut World, ctx: &Ctx) {
    let k = rules(ctx.data);
    let spend = ctx.data.policy("spend_military").i();
    let ids: Vec<CountryId> = w.slots().collect();
    let f = Field::new(w, ctx.data);
    let was = std::mem::take(&mut w.diplomacy.guards);
    let mut told = vec![];
    let now: Vec<Guard> = ids.iter().map(|c| {
        if !w.country(*c).alive() { return Guard { usual: GONE, ..Default::default() }; }
        let share = w.country(*c).policies[spend];
        let danger = chance(w, k, *c);
        let push = pushed(k, danger, web(w, ctx.data, &f, *c));
        let mut g = was.get(c.i()).filter(|g| g.usual != GONE).cloned().unwrap_or_else(|| Guard { usual: share / push, share, last: share, before: danger, want: share, ..Default::default() });
        let slipped = g.falling && w.country(*c).enacted(ctx.data, ctx.data.policy("spend_military")) < g.last;
        if !slipped && (share - g.last).abs() > k.least && (share - g.want).abs() > (g.last - g.want).abs() { g.usual = share / push; g.falling = false; }
        let fights = wars_of(w, *c).next().is_some();
        if fights && g.peace.is_none() { g.peace = Some(before_war(w, ctx.data, &f, *c).unwrap_or(g.usual)); }
        if !fights { if let Some(usual) = g.peace.take() { g.usual = usual; g.falling = true; g.army = Some([share, w.country(*c).military.personnel]); } }
        if g.falling && printed(share) <= printed(g.usual * push) { g.falling = false; }
        if !g.falling { g.army = None; }
        g.last = share;
        if !g.falling { g.usual += (share / push - g.usual) / k.habit; }
        g.danger = danger;
        g.want = g.usual * push;
        g.foe = w.country_ids().filter(|x| x != c && w.diplomacy.threat(*c, *x) > 0.0).max_by(|a, b| w.diplomacy.threat(*c, *a).total_cmp(&w.diplomacy.threat(*c, *b)).then(b.cmp(a)));
        if w.date.month() == 1 {
            let planned = w.country(*c).forces.plan.as_ref().is_some_and(|p| p.until > w.date);
            if planned { g.climb = None; } else if let Some(x) = &g.climb {
                if printed(share) <= printed(g.share) && printed(g.want) <= printed(share) || printed(share) < printed(g.share) {
                    told.push(("armed", *c, x.foe, x.from, share, w.date.months_since(x.since) / 12 + 1));
                    g.climb = None;
                }
            } else if let Some(f) = g.foe.filter(|_| printed(share) > printed(g.share) && danger > g.before) {
                told.push(("arming", *c, f, g.share, share, 1));
                g.climb = Some(Climb { since: w.date, from: g.share, foe: f });
            }
            g.share = share;
            g.before = danger;
        }
        g
    }).collect();
    w.diplomacy.guards = now;
    for (what, c, f, old, new, years) in told {
        let cause = w.cause(Some(c), "cause.arming", args! {"country" => cref(c), "foe" => cref(f)}, false);
        let weight = k.news[0] + k.news[1] * w.diplomacy.threat(f, c).max(w.diplomacy.threat(c, f));
        w.emit(Event::new(what, weight).country(c).country(f).cause(cause).args(args! {"country" => cref(c), "foe" => cref(f), "old" => printed(old), "new" => printed(new), "years" => years}));
    }
}
fn printed(share: f64) -> f64 { (share * 1000.0).round() / 10.0 }
fn cref(c: CountryId) -> EntityRef { EntityRef::Country(c) }

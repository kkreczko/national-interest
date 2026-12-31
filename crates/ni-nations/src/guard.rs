use crate::menace::{self, Field};
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Rules { pub clash: f64, pub answer: f64, pub race: f64, pub habit: f64, pub least: f64, pub news: [f64; 2] }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/guard.json").expect("nations/guard.json")).expect("nations/guard.json")) }

pub fn chance(w: &World, k: &Rules, c: CountryId) -> f64 { 1.0 - w.country_ids().filter(|x| *x != c).map(|x| 1.0 - k.clash * w.diplomacy.threat(c, x)).product::<f64>() }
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
        let push = (k.answer * danger).exp() * (1.0 + web(w, ctx.data, &f, *c)).powf(k.race);
        let mut g = was.get(c.i()).filter(|g| g.usual != GONE).cloned().unwrap_or_else(|| Guard { usual: share / push, share, last: share, before: danger, want: share, ..Default::default() });
        if (share - g.last).abs() > k.least && (share - g.want).abs() > (g.last - g.want).abs() { g.usual = share / push; }
        g.last = share;
        g.usual += (share / push - g.usual) / k.habit;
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

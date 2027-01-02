use crate::{barter, demands, peace, power::*, reprisal};
use ni_core::prelude::*;
use ni_economy::{held, needs};

fn cref(c: CountryId) -> EntityRef { EntityRef::Country(c) }
pub fn income(w: &World, me: CountryId, x: CountryId) -> f64 { let v = held::earned(w, me, x); if v <= 0.0 || held::closed(w, me, x) { 0.0 } else { v } }
pub fn worth(w: &World, d: &GameData, me: CountryId, musd: f64) -> f64 { let k = demands::rules(d); (k.money * musd / barter::gdp(w, me)).min(k.money_most) / k.trade }
pub fn share(w: &World, d: &GameData, me: CountryId, x: CountryId) -> f64 { worth(w, d, me, income(w, me, x)) }
pub fn tie(w: &World, d: &GameData, me: CountryId, x: CountryId) -> f64 { trade_share(w, me, x) + share(w, d, me, x) + need(w, d, me, x) }
pub fn need(w: &World, d: &GameData, me: CountryId, x: CountryId) -> f64 { lacks(w, d, me, x, |_| true) }
pub fn saved(w: &World, d: &GameData, me: CountryId, n: &Need) -> f64 { let k = demands::rules(d); worth(w, d, me, (n.bare - n.loss).max(0.0) as f64 * barter::gdp(w, me)) * k.trade }
pub fn lacks(w: &World, d: &GameData, me: CountryId, x: CountryId, counts: impl Fn(usize) -> bool) -> f64 {
    let loss: f64 = needs::of(w, me, x).filter(|n| counts(n.good.i())).map(|n| n.loss as f64).sum();
    if loss > 0.0 { worth(w, d, me, loss * barter::gdp(w, me)) } else { 0.0 }
}
pub fn cut(w: &World, d: &GameData, me: CountryId, x: CountryId, scope: &str, p: &mut Preview) {
    let k = demands::rules(d);
    let list = crate::embargo::basket(w, d, scope);
    for (a, b, weight, end) in [(x, me, k.harm.trade[0], "theirs"), (me, x, k.trade, "ours")] {
        let v = if crate::embargo::holds(scope) { income(w, a, b) } else { 0.0 };
        if v >= 1.0 {
            p.effects.insert(format!("income_{end}"), v.round());
            p.losers.push((cref(a), -(weight * share(w, d, a, b)).min(1.0), "why.lost_holdings".into()));
        }
        let v: f64 = needs::of(w, a, b).filter(|n| list.contains(&n.good.i())).map(|n| n.loss as f64).sum();
        if v >= needs::rules(d).shown {
            p.effects.insert(format!("need_{end}"), (1000.0 * v).round() / 10.0);
            p.losers.push((cref(a), -(weight * lacks(w, d, a, b, |g| list.contains(&g))).min(1.0), "why.lost_supplies".into()));
        }
    }
}
pub fn stakes(w: &World, d: &GameData, me: CountryId, x: CountryId) -> Vec<(&'static str, f64)> {
    let lack = |a: CountryId, b: CountryId| { let v = needs::loss(w, a, b); if v >= needs::rules(d).shown { (1000.0 * v).round() / 10.0 } else { 0.0 } };
    let money = |a: CountryId, b: CountryId| { let v = income(w, a, b); if v >= 1.0 { v.round() } else { 0.0 } };
    [("call.why.need_ours", lack(me, x)), ("call.why.need_theirs", lack(x, me)), ("call.why.income_ours", money(me, x)), ("call.why.income_theirs", money(x, me))].into_iter().filter(|v| v.1 > 0.0).collect()
}

pub fn stuck(w: &World, me: CountryId, by: &[CountryId]) -> f64 { by.iter().map(|b| held::total(w, *b, me)).sum() }
pub fn returned(w: &World, d: &GameData, me: CountryId, foes: &[CountryId], kept: Kept, owed: f64) -> f64 {
    let open: Vec<CountryId> = foes.iter().copied().filter(|f| !held::barred(w, me, *f)).collect();
    let back = match kept { Kept::Return => stuck(w, me, &open), Kept::Reparation => (stuck(w, me, &open) - owed).max(0.0), Kept::Take => 0.0 };
    let flow: f64 = open.iter().map(|f| held::earned(w, me, *f)).sum();
    peace::rules(d).paid((back + flow) / barter::gdp(w, me))
}
pub fn spoils(w: &World, d: &GameData, me: CountryId, foe: CountryId, kept: Kept) -> f64 { if kept == Kept::Take { peace::rules(d).paid(held::total(w, me, foe) / barter::gdp(w, me)) } else { 0.0 } }

pub fn divide(w: &mut World, x: &War, winner: CountryId, kept: Kept, owed: f64) -> f64 {
    let (ours, theirs) = if x.attackers.contains(&winner) { (&x.attackers, &x.defenders) } else { (&x.defenders, &x.attackers) };
    let (lead, foe) = (winner, theirs[0]);
    let mut paid = 0.0;
    match kept {
        Kept::Return => {}
        Kept::Take => for a in ours { for b in theirs { tell(w, "held_taken", *a, *b, |w| held::seize(w, *a, *b, 1.0, false)); } },
        Kept::Reparation => { let have = held::total(w, lead, foe); if have > 0.0 && owed > 0.0 { paid = tell(w, "held_taken", lead, foe, |w| held::seize(w, lead, foe, owed / have, true)); } }
    }
    paid
}
fn tell(w: &mut World, key: &str, by: CountryId, of: CountryId, act: impl FnOnce(&mut World) -> f64) -> f64 {
    let usd = act(w);
    if usd < 1.0 { return usd; }
    let (from, to) = (cref(by), cref(of));
    let cause = w.cause(Some(by), &format!("cause.{key}"), args! {"from" => from, "to" => to}, false);
    w.emit(Event::new(key, 46.0).country(by).country(of).cause(cause).args(args! {"from" => from, "to" => to, "musd" => usd.round()}));
    usd
}
pub fn month(w: &mut World, ctx: &Ctx) {
    let mut pairs: Vec<(CountryId, CountryId)> = w.trade.held.iter().filter_map(|h| Some((h.by, held::of(&h.to)?))).collect();
    pairs.sort_unstable();
    pairs.dedup();
    if pairs.is_empty() { return; }
    let shut = held::Shut::new(w, ctx.data);
    let k = reprisal::rules(ctx.data);
    for (by, x) in pairs {
        if !shut.between(by, x) { tell(w, "held_returned", by, x, |w| held::release(w, by, x)); continue; }
        let fresh = w.trade.held.iter().filter(|h| h.by == by && held::of(&h.to) == Some(x)).all(|h| !h.told);
        for h in w.trade.held.iter_mut().filter(|h| h.by == by && held::of(&h.to) == Some(x)) { h.told = true; }
        let year = held::earned(w, x, by);
        let pain = year / barter::gdp(w, x);
        if !fresh || w.fresh() || pain <= k.notice { continue; }
        let cause = w.cause(Some(by), "cause.income_held", args! {"from" => cref(by), "to" => cref(x)}, false);
        w.emit(Event::new("income_held", k.news.barrier[0] + k.news.barrier[1] * reprisal::heat(k, pain) * (pain * 100.0).min(1.0)).country(by).country(x).cause(cause).args(args! {"from" => cref(by), "to" => cref(x), "musd" => year.round()}));
    }
}

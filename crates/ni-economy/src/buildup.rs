use crate::{arms, stat::*};
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
pub struct Pledge { pub bloc: String, pub made: [i32; 2], pub until: [i32; 2], pub share: f64 }
#[derive(Clone, Debug, Deserialize)]
pub struct Rates { pub pledges: Vec<Pledge>, pub keep: f64, pub answer: f64, pub widest: f64, pub lesson: f64, pub step: f64, pub debt: [f64; 2], pub revenue: f64, pub volunteers: f64, pub jobless: f64, pub drafted: f64, pub years: [f64; 2], pub worth: f64, pub gear: f64, pub heavier: f64, pub pause: i32 }
pub fn rates(d: &GameData) -> &'static Rates { d.table(|d| serde_json::from_value(d.extra("military/plans.json").expect("missing data/military/plans.json")["growth"].clone()).expect("growth in data/military/plans.json")) }

#[derive(Clone, Debug, Default)]
pub struct Goal { pub spend: f64, pub men: f64, pub kit: f64, pub months: i32, pub foe: Option<CountryId>, pub fear: f64, pub duty: bool, pub limit: &'static str }

pub fn beside_war(w: &World, me: CountryId, foe: CountryId) -> bool {
    let near = arms::borders(w, me);
    w.wars.iter().any(|x| x.until.is_none() && x.attackers.contains(&foe) && x.defenders.iter().any(|q| *q == me || near.contains(q)))
}
pub fn recruits(d: &GameData, c: &Country) -> f64 {
    let r = rates(d);
    let men = c.regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.pop.aged(20, 40)).sum::<f64>() * 500.0;
    men * (r.volunteers + r.jobless * c.econ.m.unemployment + r.drafted * c.policies[d.policy("conscription").i()])
}
pub fn months(st: &Stat, d: &GameData, w: &World, me: CountryId, value: f64) -> i32 {
    let r = rates(d);
    let made = arms::capacity(st, d, w, me);
    (value / made.max(1e-9) * 12.0).clamp(r.years[0] * 12.0, r.years[1] * 12.0).round() as i32
}
pub fn worth(d: &GameData, c: &Country) -> (f64, f64) { arms::establishment(d, c).iter().fold((0.0, 0.0), |a, (k, full, good)| (a.0 + full * k.price, a.1 + (full - good).max(0.0) * k.price)) }
pub fn kit(d: &GameData, c: &Country, now: f64, spend: f64, men: f64, months: i32) -> f64 {
    let r = rates(d);
    let y = c.econ.m.gdp / c.econ.m.fx.max(1e-12);
    let (full, missing) = worth(d, c);
    let spare = ((now + spend) / 2.0 - c.forces.asked * 12.0 / y.max(1e-9) * men).max(0.0) * y * months as f64 / 12.0 * r.gear - missing - full * (men - 1.0).max(0.0);
    1.0 + (spare / (full * men).max(1e-9)).clamp(0.0, r.heavier)
}
pub fn bounded(st: &Stat, d: &GameData, w: &World, me: CountryId, wish: f64, will: f64) -> Goal {
    let (c, r) = (w.country(me), rates(d));
    let now = c.policies[d.policy("spend_military").i()].max(1e-4);
    let y = c.econ.m.gdp.max(1e-9);
    let owes = ((c.econ.m.debt / y - r.debt[0]) / (r.debt[1] - r.debt[0])).clamp(0.0, 1.0);
    let pace = r.step * (1.0 - 0.75 * owes) * if c.econ.x.funding < 0.95 { 0.5 } else { 1.0 };
    let (full, missing) = worth(d, c);
    let most = [(wish, "none"), (now + pace * r.years[1], "purse"), ((r.revenue * c.econ.m.revenue / y).max(now), "purse")];
    let (spend, limit) = most.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((now, "none"));
    let (men, able) = ((spend / now).max(0.0).sqrt(), recruits(d, c) / c.military.personnel.max(1.0));
    let (men, limit) = if men > able.max(1.0) { (able.max(1.0), if limit == "none" { "people" } else { limit }) } else { (men, limit) };
    let raise = ((spend - now).max(0.0) / pace.max(1e-6) * 12.0).ceil() as i32;
    let take = |kit: f64| raise.max(months(st, d, w, me, full * (men * kit - 1.0).max(0.0) + missing));
    let wanted = 1.0 + (kit(d, c, now, spend, men, take(1.0)) - 1.0) * will;
    let made = 1.0 + ((arms::capacity(st, d, w, me) * r.years[1] - missing - full * (men - 1.0).max(0.0)) / (full * men).max(1e-9)).max(0.0);
    let (kit, limit) = if made < wanted { (made, if limit == "none" { "industry" } else { limit }) } else { (wanted, limit) };
    Goal { spend, men, kit, months: take(kit), limit, ..Default::default() }
}
pub fn stands(d: &GameData, c: &Country) -> bool { c.military.personnel > 0.0 && c.policies[d.policy("spend_military").i()] > 0.0 }
pub fn goal(st: &Stat, d: &GameData, w: &World, me: CountryId) -> Goal {
    let (c, r) = (w.country(me), rates(d));
    let now = c.policies[d.policy("spend_military").i()].max(1e-4);
    let t = arms::threat(w, d, me);
    let lesson = t.foe.is_some_and(|f| beside_war(w, me, f));
    let drive = (t.fear * if lesson { r.lesson } else { 1.0 }).min(1.0);
    let gap = ((t.against - t.beside) / t.mine.max(1e-9) - 1.0).clamp(0.0, r.widest);
    let alone = now * (1.0 + r.answer * drive * gap);
    let date = [w.date.year(), w.date.month() as i32];
    let will = (r.keep + drive).min(1.0);
    let pledged = r.pledges.iter().filter(|p| c.in_bloc(&p.bloc) && p.made <= date && p.share > now).map(|p| now + (p.share - now) * will).fold(now, f64::max);
    Goal { foe: t.foe, fear: t.fear, duty: pledged > alone, ..bounded(st, d, w, me, alone.max(pledged), if gap > 0.0 || c.forces.plan.is_none() && pledged > now { will } else { 0.0 }) }
}

fn settling(w: &World, me: CountryId) -> bool { w.diplomacy.guards.get(me.i()).is_some_and(|g| g.falling || g.peace.is_some()) }

pub fn candidate(st: &Stat, d: &GameData, w: &World, me: CountryId) -> Option<Candidate> {
    let (c, r) = (w.country(me), rates(d));
    if !c.forces.armed || !stands(d, c) || arms::at_war(w, me) || settling(w, me) || c.econ.x.funding < 0.9 { return None; }
    if c.forces.plan.as_ref().is_some_and(|p| w.date.months_since(p.since) < r.pause) { return None; }
    let now = c.policies[d.policy("spend_military").i()];
    let held = c.forces.plan.as_ref().filter(|p| p.until > w.date).map_or(now, |p| p.spend[1]).max(now);
    let g = goal(st, d, w, me);
    let old = c.forces.plan.as_ref().map_or(1.0, |p| p.kit / p.kitted.max(1.0));
    if g.spend < held * (1.0 + r.worth) && (g.kit < old + r.worth || g.kit < 1.0 + r.worth) { return None; }
    let spend = (g.spend * 1e4).round() / 1e4;
    let a = args! {"share" => (spend * 1000.0).round() / 10.0, "years" => (g.months as f64 / 12.0).round()};
    let value = [("security", 0.25 + 0.5 * g.fear), ("prestige", if g.duty { 0.15 } else { 0.0 }), ("power", 0.12), ("wealth", -8.0 * (g.spend - now))].map(|(k, x)| (k.to_string(), x)).into();
    Some(Candidate { action: "economy.force_plan".into(), params: json!({"share": spend, "kit": (g.kit * 100.0).round() / 100.0, "years": g.months as f64 / 12.0}), key: "option.force_plan".into(), args: a, value })
}

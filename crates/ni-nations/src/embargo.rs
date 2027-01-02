use crate::{barter, bond, demands::{self, Face, wish}, diplomacy::{SCOPES, answers_himself, scope_goods, shift}, menace::Field, power::*, reprisal};
use ni_core::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Rules { pub answer: f64, pub side: [f64; 2], pub price: f64, pub eased: f64, pub capital: f64 }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/embargo.json").expect("nations/embargo.json")).expect("nations/embargo.json")) }

pub fn ops(w: &World, on: CountryId, scope: &str, set: bool) -> Vec<LawOp> {
    let k = &w.country(on).iso3;
    scope_goods(scope).into_iter().map(|good| LawOp::Embargo { country: k.clone(), good, on: set }).collect()
}
pub fn basket(w: &World, d: &GameData, scope: &str) -> Vec<usize> {
    if scope == "everything" { return (0..barter::goods(w)).collect(); }
    scope_goods(scope).iter().filter_map(|g| d.find_good(g.as_deref()?)).map(|g| g.i()).collect()
}

pub fn holds(scope: &str) -> bool { SCOPES.contains(&scope) && scope_goods(scope).iter().any(ni_economy::held::covers) }
pub struct Bite { pub scope: &'static str, pub ours: f64, pub harm: f64, pub part: f64 }
pub fn bites(w: &World, d: &GameData, me: CountryId, x: CountryId) -> Vec<Bite> {
    let k = demands::rules(d).harm.trade;
    let whole = [trade_share(w, me, x), trade_share(w, x, me)];
    let held = [bond::share(w, d, me, x), bond::share(w, d, x, me)];
    let turnover = [barter::turnover(w, me), barter::turnover(w, x)];
    let harm = |share: f64| (k[0] * share).min(k[1]);
    let most = harm(whole[1] + held[1] + bond::need(w, d, x, me));
    SCOPES.iter().map(|scope| {
        let [ours, theirs] = if *scope == "everything" { whole } else {
            let sum: f64 = basket(w, d, scope).into_iter().map(|g| barter::sale(w, me, x, g) + barter::sale(w, x, me, g)).sum();
            [(sum / turnover[0]).min(whole[0]), (sum / turnover[1]).min(whole[1])]
        };
        let list = basket(w, d, scope);
        let lack = |a: CountryId, b: CountryId| bond::lacks(w, d, a, b, |g| list.contains(&g));
        let more = if holds(scope) { held } else { [0.0; 2] };
        let more = [more[0] + lack(me, x), more[1] + lack(x, me)];
        let harm = harm(theirs + more[1]);
        Bite { scope, ours: ours + more[0], harm, part: if *scope == "everything" { 1.0 } else if most > 0.0 { harm / most } else { 0.0 } }
    }).collect()
}
pub fn cheapest(w: &World, d: &GameData, me: CountryId, x: CountryId, shame: f64) -> f64 {
    let price = wish(d, w.country(me), "growth") * demands::rules(d).trade;
    bites(w, d, me, x).iter().map(|b| shame * (1.0 - b.part) - price * b.ours).fold(f64::NEG_INFINITY, f64::max)
}
fn home(w: &World, ctx: &Ctx, me: CountryId, ops: &[LawOp]) -> f64 {
    let k = reprisal::rules(ctx.data);
    let money: f64 = ctx.exposure(w, me, ops).iter().filter(|e| matches!(e.target, EntityRef::Industry(..) | EntityRef::Group(..))).map(|e| e.money).sum();
    wish(ctx.data, w.country(me), "survival") * (k.home * 100.0 * money / w.country(me).econ.m.gdp.max(1e-9)).clamp(-k.exporters, k.exporters)
}
fn pressure(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, demand: &str, p: &Value) -> impl Fn(f64) -> f64 {
    let gain = demands::gain(w, d, f, me, x, demand, p);
    let price = demands::price_seen(w, d, f, me, x, demand, p, 0.0, &Face::now(w, me, x));
    move |harm| if gain > 0.0 { gain * demands::odds(w, d, me, x, harm, &price) } else { 0.0 }
}
pub fn choose(w: &World, ctx: &Ctx, f: &Field, t: &Threat) -> (&'static str, f64) {
    let (d, me, x) = (ctx.data, t.from, t.to);
    let price = wish(d, w.country(me), "growth") * demands::rules(d).trade;
    let shame = demands::shame(w, d, me, "sanctions");
    let won = pressure(w, d, f, me, x, &t.demand, &t.params);
    bites(w, d, me, x).into_iter().map(|b| (b.scope, won(b.harm) + shame * (1.0 - b.part) - price * b.ours + home(w, ctx, me, &ops(w, x, b.scope, true)))).max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or(("everything", f64::NEG_INFINITY))
}

fn sided(w: &World, d: &GameData, me: CountryId, on: CountryId, x: &War) -> f64 {
    if x.until.is_some() || x.attackers.first() != Some(&on) { return 0.0; }
    let (k, c, lean) = (rules(d).side, w.country(me), crate::brain::leaning(w, me, x, x.defenders[0], on).max(0.0));
    lean * (k[0] * wish(d, c, "ideology") + k[1] * wish(d, c, "security"))
}
fn exposed(w: &World, d: &GameData, me: CountryId, on: CountryId) -> f64 { rules(d).answer * wish(d, w.country(me), "security") * crate::designs::grievance(w, d, me, on).max(crate::designs::solidarity(w, d, me, on)) }
pub fn grounds(w: &World, d: &GameData, me: CountryId, on: CountryId) -> Grounds {
    let war = w.wars.iter().enumerate().map(|(i, x)| (sided(w, d, me, on, x), i)).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|x| x.0 > 0.0);
    let told = exposed(w, d, me, on);
    match war { Some((v, i)) if v > told => Grounds::War { war: i as u32 }, _ if told > 0.0 => Grounds::Exposed, _ => Grounds::Own }
}
pub fn strain(scope: &str) -> f64 { if scope == "everything" { 30.0 } else { 15.0 } }

fn placed(w: &World, s: &Sanction) -> bool { let k = &w.country(s.on).iso3; w.country(s.by).measures.iter().any(|m| m.cause == s.cause && matches!(&m.op, LawOp::Embargo { country, on: true, .. } if country == k)) }
pub struct Standing { pub worth: f64, pub cost: f64 }
pub fn standing(w: &World, d: &GameData, f: &Field, s: &Sanction) -> Option<Standing> {
    let (me, x) = (s.by, s.on);
    let list = basket(w, d, &s.scope);
    let lost: f64 = list.into_iter().map(|g| [(me, x), (x, me)].into_iter().map(|(a, b)| (barter::would(w, a, b, g) - barter::sale(w, a, b, g)).max(0.0)).sum::<f64>()).sum();
    let k = demands::rules(d);
    let held = |a: CountryId, b: CountryId| if holds(&s.scope) && !ni_economy::held::bans(w, x, me) && !at_war(w, me, x) { bond::worth(w, d, a, ni_economy::held::earned(w, a, b)) } else { 0.0 };
    let worth = match &s.grounds {
        Grounds::Own => return None,
        Grounds::Exposed => exposed(w, d, me, x),
        Grounds::War { war } => w.wars.get(*war as usize).map_or(0.0, |z| sided(w, d, me, x, z)),
        Grounds::Demand { demand, params } => {
            let harm = (k.harm.trade[0] * (lost / barter::turnover(w, x) + held(x, me))).min(k.harm.trade[1]);
            let won = pressure(w, d, f, me, x, demand, params)(harm);
            if demands::gain(w, d, f, me, x, demand, params) > 0.0 { won - demands::shame(w, d, me, "sanctions") * (1.0 - k.word[1]).powi(w.date.months_since(s.since)) } else { 0.0 }
        }
    };
    Some(Standing { worth, cost: wish(d, w.country(me), "growth") * k.trade * (lost / barter::turnover(w, me) + held(me, x)) })
}
pub fn month(w: &mut World, ctx: &Ctx, f: &Field) {
    let mut list = std::mem::take(&mut w.diplomacy.sanctions);
    list.retain(|s| placed(w, s));
    let k = rules(ctx.data);
    let (mut kept, mut gone) = (vec![], vec![]);
    for s in list {
        let over = (!answers_himself(w, s.by) && !at_war(w, s.by, s.on)).then(|| standing(w, ctx.data, f, &s)).flatten().filter(|v| v.worth <= 0.0 || v.cost > v.worth);
        match over { Some(v) if w.country(s.by).politics.capital >= k.capital => { w.country_mut(s.by).politics.capital -= k.capital; gone.push((s, v)); } _ => kept.push(s) }
    }
    w.diplomacy.sanctions = kept;
    for (s, v) in gone { lift(w, &s, if v.worth <= 0.0 { "over" } else { "price" }, k.eased); }
}
fn lift(w: &mut World, s: &Sanction, why: &str, eased: f64) {
    w.country_mut(s.by).measures.retain(|m| !(m.cause == s.cause && matches!(m.op, LawOp::Embargo { .. })));
    shift(w, s.by, s.on, eased * strain(&s.scope), 0.4);
    let (from, to) = (EntityRef::Country(s.by), EntityRef::Country(s.on));
    let cause = w.cause(Some(s.by), "cause.sanctions_lifted", args! {"from" => from, "to" => to}, false);
    w.emit(Event::new("sanctions_lifted", 48.0).country(s.by).country(s.on).cause(cause).args(args! {"from" => from, "to" => to, "scope" => format!("#scope.{}", s.scope), "why" => format!("#sanction.end.{why}")}));
}

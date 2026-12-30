use crate::{barter, diplomacy::*, menace::Field, power::*, protect::guardians};
use ni_core::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
pub struct Shame { pub nuclear: f64, pub war: f64, pub other: f64 }
#[derive(Deserialize)]
pub struct Capital { pub nuclear: f64, pub war: f64, pub other: f64, pub show: f64, pub act: f64, pub accept: f64, pub join: [f64; 2] }
#[derive(Deserialize)]
pub struct Belief { pub roof_war: f64, pub roof_nuclear: f64, pub nuclear: [f64; 5], pub tired: f64 }
#[derive(Deserialize)]
pub struct Price { pub pride: [f64; 2], pub embargo: f64, pub object: f64, pub object_nuclear: f64, pub supplies: f64, pub market: f64, pub tribute: f64, pub alliance: f64, pub withdraw: f64, pub region: [f64; 3], pub other: f64 }
#[derive(Deserialize)]
pub struct Feeling { pub asked: Shame, pub asked_lasts: f64, pub watching: [f64; 2], pub obeyed: [f64; 2], pub aid_ended: [f64; 2], pub yielded: f64 }
#[derive(Deserialize)]
pub struct News { pub nuclear: f64, pub war: f64, pub other: f64, pub obeyed: f64, pub bluff: f64, pub nuclear_bluff: f64, pub defied: f64 }
#[derive(Deserialize)]
pub struct Rules {
    pub trade: f64, pub money: f64, pub money_most: f64, pub levy: f64, pub bloc: f64, pub arms: f64, pub land: [f64; 2], pub land_creed: f64, pub object: f64, pub claim: [f64; 2], pub toll: [f64; 2],
    pub effort: BTreeMap<String, f64>, pub scorn: f64, pub defeat: f64, pub atom: f64, pub bomb: f64, pub wait: i32, pub wish: f64, pub friend: f64, pub sought: f64, pub brink: f64, pub show_meant: f64, pub yielded_word: f64, pub kept: f64, pub word_least: [f64; 2], pub sure: f64,
    pub shame: Shame, pub capital: Capital, pub belief: Belief, pub price: Price, pub feeling: Feeling, pub news: News,
}
impl Shame { pub fn of(&self, means: &str) -> f64 { match means { "nuclear" => self.nuclear, "war" => self.war, _ => self.other } } }
impl Capital { pub fn of(&self, means: &str, show: bool) -> f64 { (match means { "nuclear" => self.nuclear, "war" => self.war, _ => self.other }) + if show { self.show } else { 0.0 } } }
pub fn rules(d: &GameData) -> &'static Rules { d.table(|d| serde_json::from_value(d.extra("nations/demands.json").expect("nations/demands.json")).expect("nations/demands.json")) }
#[derive(serde::Deserialize)]
struct Embers { blaze: f64 }
#[derive(serde::Deserialize)]
struct Answers { threat: [f64; 3], force: [f64; 5], hearts: [f64; 5], back: [f64; 5], back_feel: [f64; 4] }
#[derive(serde::Deserialize)]
struct Uprising { facts: Embers, mind: Answers }
fn uprising(d: &GameData) -> &'static Uprising { d.table(|d| serde_json::from_value(d.extra("conflict/rules.json").expect("conflict/rules.json")).expect("conflict/rules.json")) }
pub fn patron_power(d: &GameData) -> f64 { uprising(d).mind.back_feel[0] }
pub fn danger(d: &GameData, held: f64, toll: f64) -> f64 { let (k, blaze) = (&uprising(d).mind.threat, uprising(d).facts.blaze); (k[0] * held + ((1.0 + toll).log10() / blaze - k[1]).max(0.0)).min(k[2]) }

pub type Stake = Vec<(&'static str, &'static str, f64)>;
pub struct Ask { pub demand: &'static str, pub means: &'static str, pub show: bool, pub extra: Value, pub stake: Stake, pub odds: f64, pub worth: f64, pub capital: f64, sure: f64, wish: f64 }

fn helpers(w: &World, foe: CountryId) -> Vec<(CountryId, f64)> { w.country_ids().filter(|x| *x != foe && supplies(w, *x, foe)).map(|x| (x, barter::gdp(w, x))).collect() }
fn bloc(w: &World, f: &Field, k: f64, me: CountryId, x: CountryId, d: &GameData) -> f64 {
    let near = f.nearness(w, crate::menace::book(d), me, x);
    let worst = w.diplomacy.treaties.iter().filter(|t| matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && t.members.contains(&x) && !t.members.contains(&me)).flat_map(|t| t.members.iter().filter(|m| **m != x).map(|m| w.diplomacy.threat(me, *m))).fold(0.0, f64::max);
    let joining = entering(w, me, x);
    let next = w.diplomacy.treaties.iter().filter(|t| t.name.as_ref().is_some_and(|n| joining.contains(n))).flat_map(|t| t.members.iter().map(|m| w.diplomacy.threat(me, *m))).fold(0.0, f64::max);
    k * near * worst.max(next)
}
pub fn entering(w: &World, me: CountryId, x: CountryId) -> Vec<String> {
    w.diplomacy.accessions.iter().filter(|a| a.country == x && w.diplomacy.treaties.iter().any(|t| t.name.as_deref() == Some(a.bloc.as_str()) && matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && !t.members.contains(&me))).map(|a| a.bloc.clone()).collect()
}
pub fn program(w: &World, me: CountryId, x: CountryId) -> f64 {
    let c = w.country(x);
    if me == x || c.military.nukes > 0 { return 0.0; }
    c.forces.arsenal.signs.max(w.orgs.safeguards.get(x.i()).map_or(0.0, |s| s.doubt) * c.military.nuke_program)
}
pub fn stake(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, demand: &str, p: &Value) -> Stake {
    let k = rules(d);
    let mut v: Stake = match demand {
        "lift_sanctions" => vec![("why.demand.lost_trade", "growth", k.trade * barter::barred(w, d, x, me) / barter::turnover(w, me))],
        "open_market" => vec![("why.demand.duties", "growth", k.trade * barter::duties(w, d, x, me) / barter::turnover(w, me))],
        "tribute" => vec![("why.demand.money", "growth", (k.money * k.levy * barter::gdp(w, x) / barter::gdp(w, me)).min(k.money_most))],
        "leave_alliance" => vec![("why.demand.bloc", "security", bloc(w, f, k.bloc, me, x, d))],
        "yield_dispute" => { let v = dispute(w, me, x); vec![("why.demand.dispute", "power", k.claim[0] * v), ("why.demand.dispute", "prestige", k.claim[1] * v)] }
        "end_atom" => {
            let more = |y: CountryId| f.menace(w, d, y, x).armed() - w.diplomacy.threat(y, x);
            let friends = w.country_ids().filter(|y| *y != x && *y != me).map(|y| (y, (w.diplomacy.score(me, y) / 100.0).clamp(0.0, 1.0))).filter(|y| y.1 > 0.0).map(|y| y.1 * more(y.0)).sum::<f64>().min(1.0);
            let seen = k.bomb * program(w, me, x);
            vec![("why.demand.atom", "security", seen * more(me)), ("why.demand.friends_atom", "security", seen * friends)]
        }
        "stop_support" => {
            let third = p["third"].as_str().and_then(|t| d.find_country(t));
            let foe = third.filter(|t| at_war(w, me, *t));
            let help = foe.map_or(0.0, |t| { let all = helpers(w, t); all.iter().filter(|h| h.0 == x).map(|h| h.1).sum::<f64>() / all.iter().map(|h| h.1).sum::<f64>().max(1e-9) });
            let u = &uprising(d).mind;
            let [danger, bill] = backed(w, d, me, x, p).unwrap_or_default();
            vec![("why.demand.supplies", "security", k.arms * help), ("why.demand.rebels", "security", u.force[0] * danger), ("why.demand.rebels", "stability", u.hearts[0] * danger), ("why.demand.rebels", "growth", k.money * bill)]
        }
        "withdraw" => {
            let c = w.country(me);
            let held = c.regions.iter().filter(|r| r.occupied_by == Some(x)).map(|r| r.pop.total()).sum::<f64>() / c.population().max(1e-9);
            let friend = w.wars.iter().filter(|z| z.until.is_none() && z.attackers.first() == Some(&x)).map(|z| (w.diplomacy.score(me, z.defenders[0]) - k.friend) / (100.0 - k.friend)).fold(0.0, f64::max);
            vec![("why.demand.our_land", "security", k.land[0] * held.sqrt()), ("why.demand.friend", "security", k.land[1] * friend * f.nearness(w, crate::menace::book(d), x, me)), ("why.demand.friend", "ideology", k.land_creed * k.land[1] * friend)]
        }
        "cede_region" => {
            let r = named_region(d, p);
            let claim = r.map_or(0.0, |r| w.territory.claim(me, r)).max(w.conflict.disputes.iter().filter(|q| q.by == me && q.holder == x && q.region.is_some() && q.region == r).map(|q| q.weight).fold(0.0, f64::max));
            vec![("why.demand.claim", "power", k.claim[0] * claim), ("why.demand.claim", "prestige", k.claim[1] * claim), ("why.demand.land", "growth", (k.money * made(w, r, x) * barter::gdp(w, x) / barter::gdp(w, me)).min(k.money_most))]
        }
        "return_object" => vec![("why.demand.object", "prestige", k.object)],
        _ => vec![],
    };
    v.retain(|x| x.2 > 1e-4);
    v
}
pub fn why(stake: &Stake) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = vec![];
    for (key, _, x) in stake { match out.iter_mut().find(|o| o.0 == *key) { Some(o) => o.1 += x, None => out.push((key.to_string(), *x)) } }
    out
}
fn odds_of_force(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId) -> f64 {
    let theirs = known_strength(w, d, me, x) + guardians(w, d, f, me, x, me).0;
    let r = f.power(me) * f.arrival(w, crate::menace::book(d), me, x) / theirs.max(1e-6);
    r / (1.0 + r)
}
pub fn risk(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId) -> f64 {
    let k = rules(d);
    -k.defeat * (1.0 - odds_of_force(w, d, f, me, x)) - k.atom * ni_military::nuclear::fear(w, me, x).max(guardians(w, d, f, me, x, me).1)
}
pub fn wish(d: &GameData, c: &Country, g: &str) -> f64 { c.ai.goals.get(g).copied().unwrap_or(rules(d).wish) }
pub fn war_worth(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, gain: f64, paid: f64) -> f64 {
    let (k, c) = (rules(d), w.country(me));
    let win = odds_of_force(w, d, f, me, x);
    let effort = k.effort.iter().map(|e| wish(d, c, e.0) * e.1).sum::<f64>();
    let share = trade_shares(w, me);
    let friends: f64 = w.country_ids().filter(|y| *y != me && *y != x).map(|y| share(y) * (w.diplomacy.score(y, x) / 100.0).max(0.0)).sum();
    win * gain - crate::brain::effort(c, (crate::war::bill(w, me, x) - paid).max(0.0)) - (1.0 - win) * effort - wish(d, c, "growth") * k.trade * (share(x) + k.scorn * friends) + wish(d, c, "security") * risk(w, d, f, me, x)
}
pub fn shame(w: &World, d: &GameData, me: CountryId, means: &str) -> f64 { let c = w.country(me); -rules(d).shame.of(means) * (wish(d, c, "power") + wish(d, c, "prestige")) }
pub fn act_worth(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, means: &str, gain: f64, paid: f64) -> f64 {
    if means == "war" { war_worth(w, d, f, me, x, gain, paid) } else { -wish(d, w.country(me), "growth") * rules(d).trade * trade_share(w, me, x) }
}
pub fn refusal(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, means: &str, gain: f64, paid: f64) -> f64 { act_worth(w, d, f, me, x, means, gain, paid).max(shame(w, d, me, means)) }
pub fn between(q: &Quarrel, me: CountryId, x: CountryId) -> bool { q.kind != "backing" && (q.by == x && q.holder == me || q.by == me && q.holder == x && (q.kind != "land" || q.region.is_none())) }
pub fn claims_all(w: &World, me: CountryId, x: CountryId) -> bool { w.conflict.disputes.iter().any(|q| q.by == me && q.holder == x && q.kind == "land" && q.region.is_none()) }
pub fn dispute(w: &World, me: CountryId, x: CountryId) -> f64 { w.conflict.disputes.iter().filter(|q| between(q, me, x)).map(|q| q.weight).fold(0.0, f64::max) }
pub fn quarrel(w: &World, d: &GameData, me: CountryId, x: CountryId) -> f64 { wanted(w, d, me, x).map(|r| w.territory.claim(me, r)).fold(dispute(w, me, x), f64::max) }
fn wanted<'a>(w: &'a World, d: &GameData, me: CountryId, x: CountryId) -> impl Iterator<Item = RegionId> + use<'a> {
    let least = rules(d).sought;
    w.territory.claims.iter().filter(move |k| k.by == me && k.weight > least && w.owner(k.region) == x && !w.territory.moving(k.region) && w.country(x).capital != k.region).map(|k| k.region)
}
pub fn gain(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, demand: &str, p: &Value) -> f64 { stake(w, d, f, me, x, demand, p).iter().map(|s| wish(d, w.country(me), s.1) * s.2).sum() }
pub fn resolve(w: &World, d: &GameData, f: &Field, t: &Threat) -> f64 { if t.nuclear { return rules(d).brink; } act_worth(w, d, f, t.from, t.to, &t.action, gain(w, d, f, t.from, t.to, &t.demand, &t.params), t.shown) - shame(w, d, t.from, &t.action) }
pub fn meant(w: &World, d: &GameData, f: &Field, t: &Threat) -> bool { resolve(w, d, f, t) > 0.0 }
pub fn read(w: &World, d: &GameData, eye: CountryId, on: CountryId, key: &str, balance: f64) -> f64 {
    let (known, rs) = (intel(w, eye, on), ni_people::rules::rules(d));
    let seen = ni_people::blurred(w, eye, on, key, [balance, 0.0, 1.0], known, rs).value;
    let error = ni_people::doubt(known, 1.0, 0.0, rs);
    if error <= 1e-9 { f64::from(u8::from(seen > 0.0)) } else { bell(seen / error) }
}
pub fn believed(record: f64, pays: f64) -> f64 {
    let (kept, dropped) = (record * pays, (1.0 - record) * (1.0 - pays));
    if kept + dropped > 0.0 { kept / (kept + dropped) } else { pays }
}
pub fn credence(w: &World, d: &GameData, f: &Field, from: CountryId, to: CountryId, means: &str, gain: f64, face: &Face, roof: f64) -> f64 {
    let balance = act_worth(w, d, f, from, to, means, gain, face.shown.unwrap_or(0.0)) - shame(w, d, from, means);
    believed(face.word(d, w.country(from)) * roof, read(w, d, to, from, "threat.balance", balance))
}
pub fn beaten(w: &World, d: &GameData, f: &Field, me: CountryId, foe: CountryId) -> f64 {
    let ours = f.power(me) + guardians(w, d, f, me, me, foe).0;
    let r = known_strength(w, d, me, foe) * f.arrival(w, crate::menace::book(d), foe, me) / ours.max(1e-6);
    r / (1.0 + r)
}
pub fn shelter(w: &World, f: &Field, me: CountryId, friend: CountryId) -> f64 {
    let pact = |x: CountryId, pair: bool| w.diplomacy.treaties.iter().any(|t| matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && (t.members.len() == 2) == pair && t.members.contains(&me) && t.members.contains(&x));
    if !pact(friend, true) || pact(friend, false) { return 0.0; }
    let sent = |x: CountryId| f.power(x) * reach(w, &f.near, x, me);
    let shield: f64 = w.country_ids().filter(|x| *x != me && allied(w, me, *x)).map(sent).sum();
    w.country_ids().filter(|y| *y != me && *y != friend && w.diplomacy.threat(me, *y) > 0.0).map(|y| {
        let (more, with) = (sent(y), shield - if allied(w, me, y) { sent(y) } else { 0.0 });
        let part = |by: f64| more / (f.power(me) + by + more).max(1e-9);
        w.diplomacy.threat(me, y) * (part((with - sent(friend)).max(0.0)) - part(with))
    }).fold(0.0, f64::max)
}
fn lifeline(w: &World, d: &GameData, me: CountryId, friend: CountryId) -> f64 {
    if wars_of(w, me).next().is_none() || !supplies(w, friend, me) { return 0.0; }
    let all = helpers(w, me);
    rules(d).arms * all.iter().filter(|h| h.0 == friend).map(|h| h.1).sum::<f64>() / all.iter().map(|h| h.1).sum::<f64>().max(1e-9)
}
fn bound(w: &World, me: CountryId, x: CountryId) -> f64 {
    let sum: f64 = w.trade.contracts.iter().filter(|c| c.until > w.date && (c.from == me && c.to == x || c.from == x && c.to == me)).map(|c| c.weekly * c.price).sum();
    (sum * WEEKS_PER_YEAR / barter::turnover(w, me)).min(1.0)
}
pub fn blow(w: &World, d: &GameData, f: &Field, from: CountryId, to: CountryId, means: &str) -> [f64; 2] {
    let (k, c) = (rules(d), w.country(to));
    let aim = |g: &str| wish(d, c, g);
    let trade = |share: f64| aim("growth") * k.trade * share;
    let ties = || aim("security") * (shelter(w, f, to, from) + lifeline(w, d, to, from));
    match means {
        "nuclear" => [aim("security") * k.atom, 0.0],
        "sanctions" => [trade(trade_share(w, to, from)), 0.0],
        "break_relations" => [trade(bound(w, to, from)) + ties(), 0.0],
        "end_aid" => [ties(), 0.0],
        _ => {
            let lose = beaten(w, d, f, to, from);
            let effort = k.effort.iter().map(|e| aim(e.0) * e.1).sum::<f64>();
            [lose * (effort + aim("security") * k.defeat) + trade(trade_share(w, to, from)) + ties(), lose]
        }
    }
}
fn made(w: &World, region: Option<RegionId>, holder: CountryId) -> f64 {
    let c = w.country(holder);
    let all: f64 = c.regions.iter().map(|r| r.econ.gdp_y).sum();
    c.regions.iter().filter(|r| Some(r.id) == region).map(|r| r.econ.gdp_y).sum::<f64>() / all.max(1e-9)
}
fn named_region(d: &GameData, p: &Value) -> Option<RegionId> {
    match p["region"].as_str().map(|s| s.parse::<EntityRef>()) { Some(Ok(EntityRef::Region(r))) => Some(r), _ => p["region"].as_str().and_then(|s| d.find_region(s)) }
}
pub fn object_lost(w: &World, d: &GameData, from: CountryId, to: CountryId, demand: &str, p: &Value) -> f64 {
    let (k, c) = (rules(d), w.country(to));
    let aim = |g: &str| wish(d, c, g);
    let cost = object_cost(w, d, from, to, demand, p);
    let land = if demand == "cede_region" { aim("growth") * k.money * made(w, named_region(d, p), to) } else { 0.0 };
    land + cost * match demand {
        "stop_support" if backs_rebels(w, from, to, p) => 1.0,
        "yield_dispute" | "cede_region" => (k.claim[0] * aim("power") + k.claim[1] * aim("prestige")) / (k.claim[0] + k.claim[1]),
        "open_market" | "tribute" => aim("growth"),
        "end_atom" | "leave_alliance" | "stop_support" => aim("security"),
        "withdraw" | "lift_sanctions" => aim("power"),
        _ => aim("prestige"),
    }
}
pub fn humbled(w: &World, d: &GameData, c: CountryId) -> f64 { let x = w.country(c); pride(w, d, c) * (wish(d, x, "power") + wish(d, x, "prestige")) - rules(d).feeling.yielded * wish(d, x, "survival") }
pub fn giving(w: &World, d: &GameData, from: CountryId, to: CountryId, demand: &str, p: &Value) -> f64 { humbled(w, d, to) + object_lost(w, d, from, to, demand, p) }
pub fn refusing(w: &World, d: &GameData, f: &Field, from: CountryId, to: CountryId, means: &str, demand: &str, p: &Value) -> f64 { let [all, part] = blow(w, d, f, from, to, means); all + part * object_lost(w, d, from, to, demand, p) }
pub fn backed(w: &World, d: &GameData, me: CountryId, x: CountryId, p: &Value) -> Option<[f64; 2]> {
    if p["third"].as_str() != Some(w.country(me).iso3.as_str()) { return None; }
    let own = || w.conflict.movements.iter().filter(|m| m.alive() && m.against() == me);
    let all: f64 = own().map(|m| m.fighters).sum::<f64>().max(1.0);
    let bill = w.conflict.stances.get(&me).map_or(0.0, |s| s.spent) * 12.0 / w.country(me).econ.m.gdp.max(1e-9);
    own().filter_map(|m| m.backing.iter().find(|b| b.country == x && !b.state && b.known.contains(&me)).map(|b| [b.part * danger(d, m.held, m.toll()), b.part * bill * m.fighters / all])).reduce(|a, b| [a[0] + b[0], a[1] + b[1]])
}
pub fn patronage(w: &World, d: &GameData, me: CountryId, host: CountryId) -> f64 {
    let k = uprising(d).mind.back;
    let feud = w.conflict.disputes.iter().filter(|q| q.kind != "backing" && (q.by == me && q.holder == host || q.by == host && q.holder == me)).map(|q| q.weight).fold(0.0, f64::max);
    let tit = w.conflict.of(me).filter(|x| x.against() == me).any(|x| x.backing.iter().any(|b| b.country == host && !b.state && b.known.contains(&me)));
    (-w.diplomacy.score(me, host) / 100.0).max(0.0) * (k[0] + k[1] * feud) * (k[2] + k[3] * aggression(w, me)) + if tit { k[4] } else { 0.0 }
}
fn backs(w: &World, me: CountryId, x: CountryId, known: bool) -> bool { w.conflict.movements.iter().filter(|m| m.alive() && m.against() == me).any(|m| m.backing.iter().any(|b| b.country == x && !b.state && (!known || b.known.contains(&me)))) }
pub fn patron(w: &World, me: CountryId, x: CountryId) -> bool { backs(w, me, x, true) }
pub fn backs_rebels(w: &World, me: CountryId, x: CountryId, p: &Value) -> bool { p["third"].as_str() == Some(w.country(me).iso3.as_str()) && backs(w, me, x, false) }
fn subjects(w: &World, d: &GameData, me: CountryId, x: CountryId) -> Vec<(&'static str, Value)> {
    let iso = |c: CountryId| w.country(c).iso3.clone();
    let mut v = vec![];
    if wars_of(w, me).next().is_none() {
        v.extend([("open_market", json!({})), ("tribute", json!({}))]);
        if embargoed(w, x, me) > 0 { v.push(("lift_sanctions", json!({}))); }
    }
    if w.country(me).regions.iter().any(|r| r.occupied_by == Some(x)) || w.wars.iter().any(|z| z.until.is_none() && z.attackers.first() == Some(&x) && w.diplomacy.score(me, z.defenders[0]) > rules(d).friend) { v.push(("withdraw", json!({}))); }
    if w.country(x).regions.len() > 1 { v.extend(wanted(w, d, me, x).map(|r| ("cede_region", json!({"region": EntityRef::Region(r)})))); }
    if dispute(w, me, x) > 0.0 { v.push(("yield_dispute", json!({}))); }
    if program(w, me, x) > 0.0 { v.push(("end_atom", json!({}))); }
    if wars_of(w, me).next().is_none() && (!entering(w, me, x).is_empty() || w.diplomacy.treaties.iter().any(|t| matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && t.members.contains(&x) && !t.members.contains(&me))) { v.push(("leave_alliance", json!({}))); }
    for z in wars_of(w, me) { let foe = if z.attackers.contains(&me) { z.defenders[0] } else { z.attackers[0] }; if foe != x && supplies(w, x, foe) { v.push(("stop_support", json!({"third": iso(foe)}))); } }
    if patron(w, me, x) { v.push(("stop_support", json!({"third": iso(me)}))); }
    v
}
pub struct Weighed { pub ask: Ask, pub gain: f64, pub press: f64, pub price: f64, pub refused: f64, pub toll: f64 }
#[derive(Clone, Copy)]
pub struct Face { pub mine: f64, pub theirs: f64, pub shown: Option<f64> }
impl Face {
    pub fn now(w: &World, me: CountryId, x: CountryId) -> Face { Face { mine: w.diplomacy.resolve[me.i()], theirs: w.diplomacy.resolve[x.i()], shown: None } }
    pub fn of(w: &World, t: &Threat) -> Face { Face { shown: (t.action == "war").then_some(t.shown), ..Face::now(w, t.from, t.to) } }
    fn word(&self, d: &GameData, c: &Country) -> f64 {
        let k = rules(d);
        let Some(paid) = self.shown else { return self.mine };
        let bluff = chance(-crate::brain::effort(c, if paid > 0.0 { paid } else { k.capital.show }));
        let (meant, bluff) = if paid > 0.0 { (k.show_meant, bluff) } else { (k.show_meant, 1.0 - bluff) };
        meant * self.mine / (meant * self.mine + bluff * (1.0 - self.mine)).max(1e-9)
    }
}
pub fn price_seen(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, demand: &str, p: &Value, fear: f64, face: &Face) -> ni_people::Estimate {
    let n = w.countries.len().max(1) as f64;
    let ([usual, spread], known) = (f.pride, intel(w, me, x));
    let firm = w.diplomacy.resolve.iter().sum::<f64>() / n;
    let object = object_lost(w, d, me, x, demand, p);
    let rs = ni_people::rules::rules(d);
    let public = (usual + object) * face.theirs / firm.max(1e-6) + fear;
    let e = ni_people::blurred(w, me, x, "threat.price", [humbled(w, d, x) + object + fear, public, 1.0], known, rs);
    let off = ni_people::doubt(known, 1.0, spread, rs);
    ni_people::Estimate { low: (e.value - off).max(0.0), high: e.value + off, ..e }
}
pub fn odds(w: &World, d: &GameData, me: CountryId, x: CountryId, press: f64, price: &ni_people::Estimate) -> f64 {
    let off = (price.high - price.value).hypot(ni_people::doubt(intel(w, me, x), press, 0.0, ni_people::rules::rules(d)));
    if off <= 1e-9 { f64::from(u8::from(press > price.value)) } else { bell((press - price.value) / off) }
}
fn bell(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let tail = (-0.5 * z * z).exp() / std::f64::consts::TAU.sqrt() * t * (0.319381530 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    if z > 0.0 { 1.0 - tail } else { tail }
}
pub fn press_seen(w: &World, d: &GameData, me: CountryId, x: CountryId, press: f64) -> f64 { ni_people::blurred(w, me, x, "threat.press", [press; 3], intel(w, me, x), ni_people::rules::rules(d)).value.max(0.0) }
pub struct Next { pub demand: &'static str, pub odds: f64, pub price: f64, pub fear: f64 }
pub struct Ahead { yes: Vec<Weighed>, bluff: Vec<Weighed>, known: f64, faces: [Face; 2], from: CountryId, to: CountryId }
pub fn ahead(w: &World, d: &GameData, f: &Field, from: CountryId, to: CountryId) -> Ahead {
    let now = Face::now(w, from, to);
    let faces = [now.after_yes(d), now.after_bluff(d)];
    let [yes, bluff] = faces.map(|face| judge(w, d, f, from, to, &face, None));
    Ahead { yes, bluff, known: intel(w, to, from), faces, from, to }
}
impl Ahead {
    fn best<'a>(&self, d: &GameData, c: &Country, list: &'a [Weighed], face: &Face, demand: &str, p: &Value) -> Option<(f64, &'a Weighed)> {
        list.iter().filter(|z| z.ask.demand != demand || named_region(d, &z.ask.extra) != named_region(d, p) || z.ask.extra["third"] != p["third"]).max_by(|a, b| a.ask.net(c).total_cmp(&b.ask.net(c))).map(|z| (self.known * chance(z.ask.net(c)) + (1.0 - self.known) * face.mine, z))
    }
    pub fn after(&self, w: &World, d: &GameData, demand: &str, p: &Value) -> Option<Next> {
        let (odds, z) = self.best(d, w.country(self.from), &self.yes, &self.faces[0], demand, p)?;
        let again = self.best(d, w.country(self.from), &self.bluff, &self.faces[1], demand, p).map_or(0.0, |x| x.0);
        let price = giving(w, d, self.from, self.to, z.ask.demand, &z.ask.extra);
        Some(Next { demand: z.ask.demand, odds, price, fear: price * (odds - again).max(0.0) })
    }
}
pub fn next(w: &World, d: &GameData, f: &Field, from: CountryId, to: CountryId, demand: &str, p: &Value) -> Option<Next> { ahead(w, d, f, from, to).after(w, d, demand, p) }
impl Face {
    fn after_yes(self, d: &GameData) -> Face { let k = rules(d); Face { mine: self.mine, theirs: (self.theirs + k.yielded_word).max(k.word_least[1]), shown: None } }
    fn after_bluff(self, d: &GameData) -> Face { let k = rules(d); Face { mine: (self.mine - k.shame.war).max(k.word_least[0]), shown: None, ..self } }
}
pub fn yielding(w: &World, d: &GameData, f: &Field, from: CountryId, to: CountryId, demand: &str, p: &Value) -> f64 { giving(w, d, from, to, demand, p) + next(w, d, f, from, to, demand, p).map_or(0.0, |x| x.fear) }
pub fn weigh(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId) -> Vec<Weighed> {
    if !subjects(w, d, me, x).iter().any(|(q, p)| gain(w, d, f, me, x, q, p) > floor(w, d, me)) { return vec![]; }
    judge(w, d, f, me, x, &Face::now(w, me, x), Some(&ahead(w, d, f, me, x)))
}
fn floor(w: &World, d: &GameData, me: CountryId) -> f64 { rules(d).toll[1] * wish(d, w.country(me), "security") }
fn judge(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId, face: &Face, ahead: Option<&Ahead>) -> Vec<Weighed> {
    let k = rules(d);
    let c = w.country(me);
    let list: Vec<(&'static str, Value, Stake, f64)> = subjects(w, d, me, x).into_iter().map(|(q, p)| { let s = stake(w, d, f, me, x, q, &p); let g = s.iter().map(|z| wish(d, c, z.1) * z.2).sum(); (q, p, s, g) }).filter(|z| z.3 > floor(w, d, me)).collect();
    if list.is_empty() { return vec![]; }
    let mut ways = vec![("sanctions", None)];
    if !crate::pacts::broken(w, me, x) { ways.push(("break_relations", None)); }
    if supplies(w, me, x) { ways.push(("end_aid", None)); }
    let win = odds_of_force(w, d, f, me, x);
    if wars_of(w, me).next().is_none() {
        ways.push(("war", Some(0.0)));
        if c.military.mobilization == 0 && c.politics.capital >= k.capital.of("war", true) { ways.push(("war", Some(k.capital.show))); }
    }
    let prices: Vec<ni_people::Estimate> = list.iter().map(|(q, p, ..)| price_seen(w, d, f, me, x, q, p, ahead.and_then(|a| a.after(w, d, q, p)).map_or(0.0, |n| n.fear), face)).collect();
    let mut out = vec![];
    for (means, shown) in ways {
        let paid = shown.unwrap_or(0.0);
        let toll = wish(d, c, "security") * if means == "war" { k.toll[0] * (1.0 - win) + k.toll[1] } else { k.toll[1] };
        let hit = blow(w, d, f, me, x, means);
        for ((q, p, s, gain), price) in list.iter().zip(&prices) {
            let true_press = belief(w, d, f, me, x, means, *gain, &Face { shown, ..*face }).sure(means) * (hit[0] + hit[1] * object_lost(w, d, me, x, q, p));
            let press = press_seen(w, d, me, x, true_press);
            let odds = odds(w, d, me, x, press, price);
            let refused = refusal(w, d, f, me, x, means, *gain, paid);
            let ask = Ask { demand: q, means, show: paid > 0.0, extra: p.clone(), stake: s.clone(), odds, worth: odds * gain + (1.0 - odds) * refused - toll, capital: k.capital.of(means, paid > 0.0), sure: k.sure, wish: k.wish };
            out.push(Weighed { ask, gain: *gain, press, price: price.value, refused, toll });
        }
    }
    out
}
pub fn asked(w: &World, d: &GameData, me: CountryId, x: CountryId) -> bool { w.diplomacy.threats.iter().any(|t| t.from == me && t.to == x && (!t.resolved || w.date.months_since(t.made) < rules(d).wait)) }
pub fn asks(w: &World, d: &GameData, f: &Field, me: CountryId, x: CountryId) -> Option<Ask> {
    if asked(w, d, me, x) { return None; }
    let c = w.country(me);
    weigh(w, d, f, me, x).into_iter().map(|z| z.ask).filter(|a| a.net(c) > 0.0).rev().max_by(|a, b| a.net(c).total_cmp(&b.net(c)))
}
impl Ask {
    pub fn net(&self, c: &Country) -> f64 { self.worth - crate::brain::effort(c, self.capital) }
    pub fn value(&self, c: &Country) -> Vec<(&'static str, f64)> {
        let gain: f64 = self.stake.iter().map(|s| c.ai.goals.get(s.1).copied().unwrap_or(self.wish) * s.2).sum();
        let k = self.worth / (gain * (self.sure + (1.0 - self.sure) * self.odds)).max(1e-9);
        self.stake.iter().map(|s| (s.1, s.2 * k)).collect()
    }
}

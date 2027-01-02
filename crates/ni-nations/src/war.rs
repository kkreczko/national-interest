use crate::{diplomacy::*, power::*};
use crate::peace::{rules, Rules};
use ni_core::prelude::*;
use ni_military::{book::{book, holder, side_of}, nuclear::{self, Blow}};

pub fn bill(w: &World, me: CountryId, on: CountryId) -> f64 { (if w.country(me).politics.regime.democratic() { 45.0 } else { 25.0 }) * crate::orgs::war_price(w, on) }
pub fn declare(w: &mut World, ctx: &Ctx, a: CountryId, d: CountryId, goal: &str, targets: Vec<RegionId>, cause: CauseId) {
    if a == d || at_war(w, a, d) { return; }
    let since = w.date;
    w.wars.push(War { name: String::new(), attackers: vec![a], defenders: vec![d], since, until: None, goal: goal.into(), targets, score: 0.0, exhaustion: [0.0; 2], losses: [0.0; 2], civilian: 0.0, cause, front: vec![], outcome: None, ask: None });
    let i = w.wars.len() - 1;
    w.diplomacy.treaties.retain(|t| !(t.members.len() == 2 && t.members.contains(&a) && t.members.contains(&d)));
    shift(w, a, d, -90.0, 0.9);
    for x in w.country_ids().collect::<Vec<_>>() { if x != a && x != d { let s = w.diplomacy.score(x, d); shift(w, a, x, -4.0 - 0.3 * s.max(0.0) + 0.05 * (-s).max(0.0), 0.5); } }
    w.impact(cref(d), -0.6, 0.0, cause);
    w.impact(cref(a), -0.2, 0.0, cause);
    w.emit(Event::new("war_declared", 90.0).country(a).country(d).cause(cause).args(args! {"from" => cref(a), "to" => cref(d), "goal" => format!("#goal.{goal}")}));
    for m in [d, a] { let c = w.country_mut(m); c.military.mobilization = c.military.mobilization.max(1); }
    let near = neighbors(w);
    let friends: Vec<CountryId> = w.country_ids().filter(|x| *x != a && *x != d && allied(w, *x, d)).collect();
    for x in friends {
        if answers_himself(w, x) || by_model(w, x) && !allied(w, x, a) { offer(w, d, x, OfferKind::CallToArms { war: i as u32 }); }
        else if !allied(w, x, a) && sum(&apart(w, ctx.data, &near, i, x, d, "white")) <= 0.0 { join(w, i, x, d); }
        else { shift(w, d, x, -20.0, 0.5); }
    }
}
pub fn join(w: &mut World, war: usize, c: CountryId, side: CountryId) {
    let Some(x) = w.wars.get_mut(war).filter(|x| x.until.is_none() && !x.attackers.contains(&c) && !x.defenders.contains(&c)) else { return };
    let (ours, foes) = if x.defenders.contains(&side) { (&mut x.defenders, x.attackers.clone()) } else { (&mut x.attackers, x.defenders.clone()) };
    ours.push(c);
    let (cause, foe) = (x.cause, foes[0]);
    for f in foes { shift(w, c, f, -60.0, 0.7); }
    shift(w, c, side, 15.0, 0.7);
    let m = &mut w.country_mut(c).military;
    m.mobilization = m.mobilization.max(1);
    w.emit(Event::new("war_joined", 78.0).country(c).country(side).country(foe).cause(cause).args(args! {"country" => cref(c), "side" => cref(side), "foe" => cref(foe)}));
}
pub fn month(w: &mut World, ctx: &Ctx) {
    tribute(w);
    for (i, loser) in std::mem::take(&mut w.warfare.fallen) {
        let i = i as usize;
        let Some(x) = w.wars.get(i).filter(|x| x.until.is_none()) else { continue };
        let winner = if x.attackers.contains(&loser) { x.defenders[0] } else { x.attackers[0] };
        settle(w, ctx.data, i, "capitulation", winner, 0.0);
    }
}
fn tribute(w: &mut World) {
    for p in w.warfare.puppets.clone() {
        if wars_of(w, p.master).any(|x| x.attackers.contains(&p.country) || x.defenders.contains(&p.country)) && at_war(w, p.master, p.country) { w.warfare.puppets.retain(|q| q.country != p.country); continue; }
        let sum = 0.01 / 12.0 * w.country(p.country).econ.m.gdp;
        transfer(w, p.country, p.master, sum);
        let (me, boss) = (strength(w.country(p.country)), strength(w.country(p.master)));
        let years = w.date.months_since(p.since) as f64 / 12.0;
        if years > 3.0 && me > boss * 0.8 {
            let cause = w.cause(Some(p.country), "cause.puppet_revolt", args! {"country" => cref(p.country), "master" => cref(p.master)}, false);
            w.warfare.puppets.retain(|q| q.country != p.country);
            shift(w, p.country, p.master, -50.0, 0.8);
            w.diplomacy.treaties.retain(|t| !(t.members.len() == 2 && t.members.contains(&p.country) && t.members.contains(&p.master)));
            w.emit(Event::new("puppet_revolt", 76.0).country(p.country).country(p.master).cause(cause).args(args! {"country" => cref(p.country), "master" => cref(p.master)}));
        }
    }
}
pub(crate) fn cease(w: &mut World, i: usize, stays: bool) {
    let (today, k) = (w.date, i as u32);
    if stays { ni_military::front::freeze(w, i); }
    let mut done = vec![];
    for b in w.warfare.battles.iter_mut().filter(|b| b.war == k && b.active()) {
        b.verdict = Some(Verdict { winner: 1 - b.attacker, reason: "called_off".into(), km: 0.0, date: today, factors: vec![] });
        b.pieces.clear();
        b.cells.clear();
        done.push(b.id);
    }
    let gone: Vec<u32> = w.warfare.sectors.iter().filter(|s| s.war == k).map(|s| s.id).collect();
    w.warfare.sectors.retain(|s| s.war != k);
    w.warfare.gains.retain(|_, h| h.war != k);
    w.warfare.fallen.retain(|f| f.0 != k);
    for c in &mut w.countries { for u in &mut c.forces.units {
        if u.battle.is_some_and(|b| done.contains(&b)) { u.battle = None; }
        if u.sector.is_some_and(|s| gone.contains(&s)) { u.sector = None; if u.duty != Duty::Forming { u.duty = Duty::Reserve; } }
    } }
}
fn disarm(c: &mut Country, keep: f64) {
    c.military.regular *= keep;
    let f = &mut c.forces;
    for u in &mut f.units { u.men *= keep; for g in &mut u.gear { *g *= keep; } }
    for g in &mut f.stock { *g *= keep; }
    (f.other, f.other_gear, f.pool) = (f.other * keep, f.other_gear * keep, f.pool * keep);
}
fn worn(c: &Country, k: &Rules) -> f64 {
    let (men, full) = c.forces.units.iter().fold((0.0, 0.0), |a, u| (a.0 + u.men, a.1 + u.full));
    if full > 0.0 { (k.worn[0] - men / full).clamp(0.0, k.worn[1]) } else { 0.0 }
}
pub fn keeps(terms: &str) -> bool { matches!(terms, "status_quo" | "cession") }
fn aims(w: &World, i: usize) -> Option<f64> {
    let x = &w.wars[i];
    if x.goal == "regime" { return Some(0.0); }
    if x.goal != "regions" || x.targets.is_empty() { return None; }
    let (mut all, mut front) = (0.0, 0.0);
    for r in &x.targets {
        let n = w.region(*r).pop.total();
        let ours = x.attackers.contains(&w.owner(*r)) || w.region(*r).occupied_by.is_some_and(|o| x.attackers.contains(&o));
        all += n;
        front += if ours { n } else { w.warfare.gains.get(r).filter(|h| h.war == i as u32 && h.side == 0).map_or(0.0, |h| n * h.share) };
    }
    (all > 0.0).then(|| front / all)
}
pub fn met(w: &World, i: usize, terms: &str) -> Option<f64> {
    aims(w, i).map(|front| match terms { "status_quo" | "cession" => front, "white" => 0.0, _ => 1.0 })
}
fn hope(front: f64, trend: f64) -> f64 { front + if trend > 0.0 { (1.0 - front) * trend } else { front * trend } }
pub fn answers(c: &Country, data: &GameData) -> f64 { if c.politics.regime.democratic() { c.policy(data.policy("election_fairness")).clamp(0.0, 1.0) } else { 0.0 } }
fn circle(c: &Country) -> f64 { let p = c.politics.pillar_power; (p[0] + p[1]) / p.iter().sum::<f64>().max(1e-9) }

pub fn peace_value(w: &World, data: &GameData, i: usize, me: CountryId, terms: &str, reparations_for_me: f64) -> Vec<(&'static str, f64)> {
    let (x, k) = (&w.wars[i], rules(data));
    let attacker = x.attackers.contains(&me);
    let s = usize::from(!attacker);
    let d = x.defenders[0];
    let back = keeps(terms);
    let taken = |c: CountryId, by: &[CountryId]| { let c = w.country(c); c.regions.iter().filter(|r| !(back && r.id == c.capital && r.occupied_by.is_some())).map(|r| r.pop.total() * part(w, i, r, by)).sum::<f64>() / c.population().max(1e-9) };
    let own = [me];
    let held = if attacker { taken(d, if me == x.attackers[0] { &x.attackers } else { &own }) - taken(me, &x.defenders) } else { taken(me, &x.attackers) - taken(x.attackers[0], if me == d { &x.defenders } else { &own }) };
    let trend = x.score / 100.0 * if attacker { 1.0 } else { -1.0 };
    let met = if attacker { met(w, i, terms) } else { None };
    let deal = met.zip(aims(w, i)).filter(|_| terms != "cession" || held > 0.0).map_or_else(|| k.deal(terms, s, held), |(m, front)| k.aims * (m - hope(front, trend)) + if terms == "cession" { k.title } else { 0.0 }) - if terms == "demand" && !attacker { x.ask.as_ref().map_or(1.0, |q| q.price) } else { 0.0 };
    let months = w.date.months_since(x.since) as f64;
    let left = 1.0 - met.unwrap_or(if attacker { f64::from(u8::from(terms != "white")) } else { 1.0 - held.clamp(0.0, 1.0) * f64::from(u8::from(back)) });
    let (co, answers) = (w.country(me), answers(w.country(me), data));
    let will = will(w, home_rules(data), i, me) + w.info.sway(me).map_or(0.0, |s| s.war_support());
    vec![
        ("why.exhaustion", k.exhaustion * x.exhaustion[s]),
        ("why.war_support", -k.will * answers * will.clamp(-1.0, 1.0)),
        ("why.ruler_stake", -k.will * (1.0 - answers) * circle(co) * left),
        ("why.war_trend", if met.is_some() { 0.0 } else { -k.trend * trend }),
        ("why.terms", deal),
        ("why.reparations", reparations_for_me),
        ("why.held_income", crate::bond::returned(w, data, me, if attacker { &x.defenders } else { &x.attackers }, Kept::Return, 0.0)),
        ("why.pride", -(k.pride[0] + k.pride[1] * aggression(w, me)) * if met.is_some() { left } else { 1.0 }),
        ("why.army_worn", k.worn[2] * worn(co, k)),
        ("why.nuclear_risk", k.nuclear[0] * nuclear::limited(w, x) * (months / k.nuclear[1]).min(1.0)),
        ("why.conflict.limited", k.limited[0] * nuclear::aims(w, x) * (months / k.limited[1]).min(1.0)),
        ("why.conflict.stalemate", k.stalemate[0] * (months / k.stalemate[1]).powf(k.stalemate[2]) * (1.0 - trend.max(0.0))),
    ]
}
fn occupied(w: &World, of: CountryId, by: &[CountryId]) -> f64 { let c = w.country(of); c.regions.iter().filter(|r| r.occupied_by.is_some_and(|o| by.contains(&o))).map(|r| r.pop.total()).sum::<f64>() / c.population().max(1e-9) }
fn part(w: &World, i: usize, r: &Region, by: &[CountryId]) -> f64 {
    let s = u8::from(w.wars[i].defenders.contains(&by[0]));
    if r.occupied_by.is_some_and(|o| by.contains(&o)) { 1.0 } else { w.warfare.gains.get(&r.id).filter(|h| h.war == i as u32 && h.side == s).map_or(0.0, |h| h.share.clamp(0.0, 1.0)) }
}
fn taken(w: &World, i: usize, of: CountryId, by: &[CountryId]) -> f64 {
    let c = w.country(of);
    c.regions.iter().map(|r| r.pop.total() * part(w, i, r, by)).sum::<f64>() / c.population().max(1e-9)
}
fn sides(w: &World, i: usize, me: CountryId) -> (&Vec<CountryId>, &Vec<CountryId>) { let x = &w.wars[i]; if x.attackers.contains(&me) { (&x.attackers, &x.defenders) } else { (&x.defenders, &x.attackers) } }
pub fn invaded(w: &World, i: usize, me: CountryId) -> bool {
    let x = &w.wars[i];
    taken(w, i, me, sides(w, i, me).1) > 0.0 || x.defenders.contains(&me) && w.warfare.sectors.iter().any(|q| q.war == i as u32 && w.region_loc[q.ends[1].i()].0 == me)
}
pub fn member(w: &World, d: &GameData, i: usize, me: CountryId, terms: &str) -> Vec<(&'static str, f64)> {
    let mut v = peace_value(w, d, i, me, terms, 0.0);
    if !invaded(w, i, me) { let kept: f64 = sides(w, i, me).1.iter().map(|f| occupied(w, *f, &[me])).sum(); for p in v.iter_mut().filter(|p| p.0 == "why.terms") { p.1 = -rules(d).guest * kept; } }
    v
}
pub fn apart(w: &World, d: &GameData, near: &[std::collections::BTreeSet<CountryId>], i: usize, me: CountryId, friend: CountryId, terms: &str) -> Vec<(&'static str, f64)> {
    let foe = sides(w, i, me).1[0];
    let k = &rules(d).apart;
    let mut v = member(w, d, i, me, terms);
    v.push(("why.loyal", -k.loyal * w.diplomacy.score(me, friend) / 100.0));
    if allied(w, me, friend) {
        let mine = strength(w.country(me));
        let shield: f64 = w.country_ids().filter(|x| allied(w, me, *x)).map(|x| strength(w.country(x)) * reach(w, near, x, me)).sum();
        v.push(("why.alliance", -k.shield * shield / (shield + mine).max(1e-9)));
    }
    v.push(("why.left_exposed", -k.exposed * w.diplomacy.threat(me, foe)));
    v.push(("why.lost_trade", k.trade * trade_share(w, me, foe)));
    v
}
#[derive(Clone, Copy, Default)]
pub struct Bill { pub share: f64, pub held: Kept }
pub fn asked(w: &World, d: &GameData, i: usize, me: CountryId, terms: &str, bill: Bill) -> Vec<(&'static str, f64)> {
    let mut v = peace_value(w, d, i, me, terms, -rules(d).paid(bill.share));
    for p in v.iter_mut().filter(|p| p.0 == "why.held_income") { p.1 = crate::bond::returned(w, d, me, sides(w, i, me).1, bill.held, bill.share * crate::barter::gdp(w, me)); }
    v
}
pub fn verdict(w: &World, d: &GameData, i: usize, me: CountryId, terms: &str, bill: Bill) -> Vec<(&'static str, f64)> {
    let lead = sides(w, i, me).0[0];
    if me == lead { asked(w, d, i, me, terms, bill) } else { apart(w, d, &neighbors(w), i, me, lead, terms) }
}
pub fn follows(w: &World, d: &GameData, i: usize, me: CountryId, terms: &str) -> Vec<(&'static str, f64)> {
    let (x, k) = (&w.wars[i], &rules(d).quit);
    let (ours, foes) = if x.attackers.contains(&me) { (&x.attackers, &x.defenders) } else { (&x.defenders, &x.attackers) };
    let mine = strength(w.country(me));
    let theirs: f64 = foes.iter().map(|c| strength(w.country(*c))).sum();
    let terms = if terms == "white" { "white" } else { "status_quo" };
    let mut v = member(w, d, i, me, terms);
    v.push(("why.leader_quit", k.leader[0] + k.leader[1] * (w.diplomacy.score(me, ours[0]) / 100.0).max(0.0)));
    v.push(("why.alone", k.alone[0] * (1.0 - (mine / theirs.max(1e-6)).min(k.alone[1]))));
    v
}
pub fn released(w: &World, d: &GameData, i: usize, leader: CountryId, member: CountryId, terms: &str) -> Vec<(&'static str, f64)> {
    let (x, trend, k) = (&w.wars[i], rules(d).trend, &rules(d).released);
    let foes = if x.attackers.contains(&member) { &x.attackers } else { &x.defenders };
    let ours = if x.attackers.contains(&member) { &x.defenders } else { &x.attackers };
    let share = strength(w.country(member)) / foes.iter().map(|c| strength(w.country(*c))).sum::<f64>().max(1e-6);
    let (kept, lost) = (taken(w, i, member, ours), taken(w, i, leader, &[member]));
    let mut v = vec![("why.fewer_foes", k.fewer[0] + k.fewer[1] * share)];
    if x.defenders.contains(&member) && invaded(w, i, member) { v.extend([("why.terms", { let [a, b, c] = if terms == "white" { k.white } else { k.stay }; a + b * kept + c * lost }), ("why.war_trend", -trend * (x.score / 100.0).max(0.0))]); }
    else { v.push(("why.terms", { let [a, b] = if terms == "white" { k.guest_white } else { k.guest_stay }; a * kept + b * lost })); }
    v
}
fn holdouts(w: &World, d: &GameData, i: usize, terms: &str, winner: CountryId) -> [Vec<CountryId>; 2] {
    let x = &w.wars[i];
    let near = neighbors(w);
    [&x.attackers, &x.defenders].map(|side| {
        let able = |m: &CountryId| w.country(*m).alive() && !(side.contains(&winner) && matches!(terms, "capitulation" | "puppet"));
        let first: Vec<CountryId> = side.iter().skip(1).copied().filter(|m| able(m) && (answers_himself(w, *m) || sum(&follows(w, d, i, *m, terms)) <= 0.0)).collect();
        let held: Vec<CountryId> = first.iter().copied().filter(|m| invaded(w, i, *m)).collect();
        let stands = |m: &CountryId| held.iter().any(|p| allied(w, *m, *p) && sum(&apart(w, d, &near, i, *m, *p, if terms == "white" { "white" } else { "status_quo" })) <= 0.0);
        side.iter().skip(1).copied().filter(|m| first.contains(m) || able(m) && stands(m)).collect()
    })
}
fn carry(w: &mut World, i: usize, stay: [Vec<CountryId>; 2]) -> usize {
    let x = w.wars[i].clone();
    let [a, d] = stay;
    let attackers = if a.is_empty() { x.attackers.clone() } else { a };
    let defenders = if d.is_empty() { x.defenders.clone() } else { d };
    let targets = x.targets.iter().copied().filter(|r| defenders.contains(&w.owner(*r))).collect();
    let n = w.wars.len();
    let next = War { name: String::new(), attackers, defenders, targets, score: 0.0, losses: [0.0; 2], civilian: 0.0, front: vec![], until: None, outcome: None, ..x };
    let both = |ends: &[RegionId; 2], w: &World| side_of(&next, holder(w, ends[0])) == Some(0) && side_of(&next, holder(w, ends[1])) == Some(1);
    let kept: Vec<u32> = w.warfare.sectors.iter().filter(|s| s.war == i as u32 && both(&s.ends, w)).map(|s| s.id).collect();
    let land: Vec<RegionId> = w.warfare.gains.iter().filter(|(r, h)| h.war == i as u32 && side_of(&next, holder(w, **r)) == Some(1 - h.side as usize)).map(|g| *g.0).collect();
    for s in w.warfare.sectors.iter_mut().filter(|s| kept.contains(&s.id)) { s.war = n as u32; }
    for r in land { if let Some(h) = w.warfare.gains.get_mut(&r) { h.war = n as u32; } }
    for b in w.warfare.battles.iter_mut().filter(|b| b.active() && kept.contains(&b.sector)) { b.war = n as u32; }
    for c in w.countries.iter_mut().filter(|c| side_of(&next, c.id).is_none()) { idle(c, &kept); }
    w.wars.push(next);
    n
}
fn idle(c: &mut Country, sectors: &[u32]) {
    for u in c.forces.units.iter_mut().filter(|u| u.sector.is_some_and(|s| sectors.contains(&s))) { u.battle = None; u.sector = None; if u.duty != Duty::Forming { u.duty = Duty::Reserve; } }
}
pub fn leave(w: &mut World, d: &GameData, i: usize, me: CountryId, terms: &str) {
    let Some(x) = w.wars.get(i).filter(|x| x.until.is_none()).cloned() else { return };
    let side = usize::from(x.defenders.contains(&me));
    let (ours, foes) = if side == 0 { (&x.attackers, &x.defenders) } else { (&x.defenders, &x.attackers) };
    if !ours.contains(&me) { return; }
    let (lead, foe) = (ours[0], foes[0]);
    if lead == me { settle(w, d, i, terms, foe, 0.0); return; }
    if terms == "white" {
        for r in &mut w.country_mut(me).regions { if r.occupied_by.is_some_and(|o| foes.contains(&o)) { r.occupied_by = None; } }
        for f in foes { for r in &mut w.country_mut(*f).regions { if r.occupied_by == Some(me) { r.occupied_by = None; } } }
    }
    let z = &mut w.wars[i];
    if side == 0 { z.attackers.retain(|c| *c != me); } else { z.defenders.retain(|c| *c != me); }
    let front: Vec<u32> = w.warfare.sectors.iter().filter(|s| s.war == i as u32).map(|s| s.id).collect();
    idle(w.country_mut(me), &front);
    if wars_of(w, me).next().is_none() { w.country_mut(me).military.mobilization = 0; }
    let cause = w.cause(Some(me), "cause.peace", args! {"a" => cref(me), "b" => cref(foe)}, false);
    for f in foes { shift(w, me, *f, 8.0, 0.0); }
    let left: Vec<CountryId> = w.wars[i].attackers.iter().chain(&w.wars[i].defenders).copied().filter(|c| *c == lead || ours.contains(c) && allied(w, me, *c)).collect();
    for c in left { shift(w, me, c, -12.0, 0.4); }
    sign(w, me, foe, TreatyKind::NonAggression, false, Some(60));
    w.emit(Event::new("war_left", 74.0).country(me).country(foe).country(lead).cause(cause).args(args! {"country" => cref(me), "foe" => cref(foe), "side" => cref(lead), "terms" => format!("#peace.{terms}")}));
}
pub fn settle(w: &mut World, d: &GameData, i: usize, terms: &str, winner: CountryId, reparations: f64) { close(w, d, i, terms, winner, Bill { share: reparations, held: Kept::usual(terms) }); }
pub fn close(w: &mut World, d: &GameData, i: usize, terms: &str, winner: CountryId, bill: Bill) {
    if w.wars.get(i).is_none_or(|x| x.until.is_some()) { return; }
    let stay = holdouts(w, d, i, terms, winner);
    conclude(w, d, i, terms, winner, bill, stay);
}
pub fn conclude(w: &mut World, data: &GameData, i: usize, terms: &str, winner: CountryId, bill: Bill, stay: [Vec<CountryId>; 2]) {
    if w.wars.get(i).is_none_or(|x| x.until.is_some()) { return; }
    let mut x = w.wars[i].clone();
    let (a, d) = (x.attackers[0], x.defenders[0]);
    let on = !stay[0].is_empty() || !stay[1].is_empty();
    if on {
        let gone = [stay[0].clone(), stay[1].clone()];
        let n = carry(w, i, stay);
        x.attackers.retain(|c| !gone[0].contains(c));
        x.defenders.retain(|c| !gone[1].contains(c));
        for (s, list) in gone.iter().enumerate() { for m in list {
            let foe = if s == 0 { w.wars[n].defenders[0] } else { w.wars[n].attackers[0] };
            if answers_himself(w, *m) { offer(w, foe, *m, OfferKind::Peace { war: n as u32, terms: if terms == "white" { "white" } else { "status_quo" }.into(), reparations: 0.0, held: Kept::Return }); }
        } }
        let (p, q) = (w.wars[n].attackers[0], w.wars[n].defenders[0]);
        let cause = x.cause;
        w.emit(Event::new("war_goes_on", 76.0).country(p).country(q).cause(cause).args(args! {"a" => cref(p), "b" => cref(q), "first" => cref(a), "second" => cref(d)}));
    }
    let (today, cause) = (w.date, w.cause(Some(winner), "cause.peace", args! {"a" => cref(a), "b" => cref(d)}, false));
    w.wars[i].until = Some(today);
    w.wars[i].outcome = Some(terms.into());
    w.wars[i].front.clear();
    cease(w, i, keeps(terms));
    if terms == "cession" { for (by, of) in [(&x.attackers, &x.defenders), (&x.defenders, &x.attackers)] { let list = crate::territory::spoils(w, by, of); crate::territory::ceded(w, list, by[0], cause); } }
    if matches!(terms, "cession" | "status_quo") { for (by, of) in [(&x.attackers, &x.defenders), (&x.defenders, &x.attackers)] { for c in of { let c = w.country_mut(*c); let seat = c.capital; for r in &mut c.regions { if r.id == seat && r.occupied_by.is_some_and(|o| by.contains(&o)) { r.occupied_by = None; } } } } }
    if terms != "status_quo" && terms != "cession" { for c in &x.attackers { for r in &mut w.country_mut(*c).regions { if r.occupied_by.is_some_and(|o| x.defenders.contains(&o)) { r.occupied_by = None; } } } }
    if terms == "puppet" {
        for r in &mut w.country_mut(d).regions { if r.occupied_by.is_some_and(|o| x.attackers.contains(&o)) { r.occupied_by = None; } }
        w.warfare.puppets.retain(|p| p.country != d);
        w.warfare.puppets.push(Puppet { country: d, master: a, since: today });
        w.diplomacy.treaties.retain(|t| !(matches!(t.kind, TreatyKind::Alliance | TreatyKind::DefensePact) && t.members.len() == 2 && t.members.contains(&d)));
        sign(w, a, d, TreatyKind::Alliance, false, None);
        sign(w, a, d, TreatyKind::BasingRights, false, None);
        let r = w.diplomacy.rel_mut(a, d);
        (r.score, r.base) = (r.score.max(10.0), r.base.max(10.0));
        w.impact(cref(d), -0.6, 0.0, cause);
        w.emit(Event::new("puppet_state", 86.0).country(a).country(d).cause(cause).args(args! {"country" => cref(d), "master" => cref(a)}));
    }
    if matches!(terms, "white" | "demand") { for r in &mut w.country_mut(d).regions { if r.occupied_by.is_some_and(|o| x.attackers.contains(&o)) { r.occupied_by = None; } } }
    if terms == "capitulation" {
        if winner == a {
            let seat = w.country(d).capital;
            for r in &mut w.country_mut(d).regions { r.occupied_by = if x.targets.contains(&r.id) || (x.goal == "regions" && x.targets.is_empty() && r.id != seat && r.occupied_by.is_some()) { Some(a) } else { None }; }
            let list = if x.targets.is_empty() { crate::territory::spoils(w, &[a], &[d]) } else { crate::territory::held(w, &[a], &[d]) };
            crate::territory::ceded(w, list, a, cause);
            disarm(w.country_mut(d), 0.4);
        } else { for r in &mut w.country_mut(d).regions { if r.occupied_by.is_some_and(|o| x.attackers.contains(&o)) { r.occupied_by = None; } } }
        let loser = if winner == a { d } else { a };
        w.impact(cref(loser), -0.8, 0.0, cause);
    }
    if terms == "demand" || winner == a && matches!(terms, "capitulation" | "puppet") { if let Some(q) = &x.ask {
        grant(w, data, a, d, &q.demand, &q.params, cause);
        w.emit(Event::new("war_demand_met", 78.0).country(a).country(d).cause(cause).args(args! {"from" => cref(a), "to" => cref(d), "demand" => format!("#demand.{}", q.demand)}));
    } }
    let payer = if winner == a { d } else { a };
    let owed = bill.share.max(0.0) * crate::barter::gdp(w, payer);
    let kept = crate::bond::divide(w, &x, winner, bill.held, owed);
    if owed > kept { let sum = (owed - kept) * w.country(payer).econ.m.fx; transfer(w, payer, winner, sum); }
    for c in x.attackers.iter().chain(&x.defenders) { if wars_of(w, *c).next().is_none() { w.country_mut(*c).military.mobilization = 0; } }
    for p in &x.attackers { for q in &x.defenders { shift(w, *p, *q, 8.0, 0.0); let r = w.diplomacy.rel_mut(*p, *q); r.base = r.base.max(-85.0); } }
    sign(w, a, d, TreatyKind::NonAggression, false, Some(60));
    w.emit(Event::new("peace", 88.0).country(a).country(d).cause(cause).args(args! {"a" => cref(a), "b" => cref(d), "terms" => format!("#peace.{terms}")}));
}
pub fn withdraw(w: &mut World, data: &GameData, who: CountryId, from: CountryId, cause: CauseId) {
    let _ = cause;
    for i in 0..w.wars.len() { let x = &w.wars[i]; if x.until.is_none() && x.attackers[0] == who && (x.defenders.contains(&from) || w.diplomacy.score(from, x.defenders[0]) > 20.0) { let d = x.defenders[0]; settle(w, data, i, "white", d, 0.0); } }
    for c in &mut w.countries { for r in &mut c.regions { if r.occupied_by == Some(who) && c.id == from { r.occupied_by = None; } } }
    let land: Vec<RegionId> = w.country(from).regions.iter().map(|r| r.id).collect();
    w.warfare.lines.retain(|r, l| l.by != who || !land.contains(r));
}

pub fn strike(w: &mut World, ctx: &Ctx, from: CountryId, r: RegionId, scale: &str, cause: CauseId) -> Result<bool, String> {
    let to = w.region_loc[r.i()].0;
    let blow = match scale { "tactical" => Blow::Tactical, "counterforce" => Blow::Counterforce, _ => Blow::Cities };
    let works = nuclear::strike(w, ctx, &book(ctx.data), from, r, blow, cause)?;
    if !at_war(w, from, to) { declare(w, ctx, from, to, "punish", vec![], cause); }
    Ok(works)
}

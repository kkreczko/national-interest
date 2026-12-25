use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;
use ni_military::{book::{book, holder, side_of}, nuclear::{self, Blow}};

pub fn declare(w: &mut World, ctx: &Ctx, a: CountryId, d: CountryId, goal: &str, targets: Vec<RegionId>, cause: CauseId) {
    if a == d || at_war(w, a, d) { return; }
    let since = w.date;
    w.wars.push(War { name: String::new(), attackers: vec![a], defenders: vec![d], since, until: None, goal: goal.into(), targets, score: 0.0, exhaustion: [0.0; 2], losses: [0.0; 2], civilian: 0.0, cause, front: vec![], outcome: None });
    let i = w.wars.len() - 1;
    w.diplomacy.treaties.retain(|t| !(t.members.len() == 2 && t.members.contains(&a) && t.members.contains(&d)));
    shift(w, a, d, -90.0, 0.9);
    for x in w.country_ids().collect::<Vec<_>>() { if x != a && x != d { let s = w.diplomacy.score(x, d); shift(w, a, x, -4.0 - 0.3 * s.max(0.0) + 0.05 * (-s).max(0.0), 0.5); } }
    w.impact(cref(d), -0.6, 0.0, cause);
    w.impact(cref(a), -0.2, 0.0, cause);
    w.emit(Event::new("war_declared", 90.0).country(a).country(d).cause(cause).args(args! {"from" => cref(a), "to" => cref(d), "goal" => format!("#goal.{goal}")}));
    for m in [d, a] { let c = w.country_mut(m); c.military.mobilization = c.military.mobilization.max(1); }
    let friends: Vec<CountryId> = w.country_ids().filter(|x| *x != a && *x != d && allied(w, *x, d)).collect();
    for x in friends {
        if answers_himself(w, x) { offer(w, d, x, OfferKind::CallToArms { war: i as u32 }); }
        else if !allied(w, x, a) && w.diplomacy.score(x, d) > 15.0 { join(w, i, x, d); }
        else { shift(w, d, x, -20.0, 0.5); }
    }
    let _ = ctx;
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
    let _ = ctx;
    tribute(w);
    for (i, loser) in std::mem::take(&mut w.warfare.fallen) {
        let i = i as usize;
        let Some(x) = w.wars.get(i).filter(|x| x.until.is_none()) else { continue };
        let winner = if x.attackers.contains(&loser) { x.defenders[0] } else { x.attackers[0] };
        settle(w, i, "capitulation", winner, 0.0);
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
pub(crate) fn cease(w: &mut World, i: usize) {
    let (today, k) = (w.date, i as u32);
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
fn worn(c: &Country) -> f64 {
    let (men, full) = c.forces.units.iter().fold((0.0, 0.0), |a, u| (a.0 + u.men, a.1 + u.full));
    if full > 0.0 { (0.85 - men / full).clamp(0.0, 0.6) } else { 0.0 }
}
pub fn peace_value(w: &World, i: usize, me: CountryId, terms: &str, reparations_for_me: f64) -> Vec<(&'static str, f64)> {
    let x = &w.wars[i];
    let attacker = x.attackers.contains(&me);
    let s = usize::from(!attacker);
    let d = x.defenders[0];
    let back = matches!(terms, "status_quo" | "cession");
    let taken = |c: CountryId, by: &[CountryId]| { let c = w.country(c); c.regions.iter().filter(|r| r.occupied_by.is_some_and(|o| by.contains(&o)) && !(back && r.id == c.capital)).map(|r| r.pop.total()).sum::<f64>() / c.population().max(1e-9) };
    let own = [me];
    let held = if attacker { taken(d, if me == x.attackers[0] { &x.attackers } else { &own }) - taken(me, &x.defenders) } else { taken(me, &x.attackers) - taken(x.attackers[0], if me == d { &x.defenders } else { &own }) };
    let trend = x.score / 100.0 * if attacker { 1.0 } else { -1.0 };
    let deal = match (terms, attacker) {
        ("status_quo", true) => 0.1 + 1.2 * held, ("status_quo", false) => -0.15 - 2.2 * held,
        ("white", true) => -0.25 - 2.0 * held, ("white", false) => 0.45,
        ("cession", true) => if held > 0.0 { 0.35 + 1.4 * held } else { -0.9 + 2.0 * held }, ("cession", false) => if held > 0.0 { -0.75 - 2.4 * held } else { 0.35 - 1.2 * held },
        ("puppet", true) => 0.9, ("puppet", false) => -1.0 + 0.5 * held,
        (_, true) => 0.8, (_, false) => -1.1,
    };
    vec![("why.exhaustion", 0.95 * x.exhaustion[s]), ("why.war_support", -0.7 * w.info.sway(me).map_or(0.0, |s| s.war_support())), ("why.war_trend", -0.6 * trend), ("why.terms", deal), ("why.reparations", reparations_for_me), ("why.pride", -0.25 - 0.2 * aggression(w, me)), ("why.army_worn", 0.6 * worn(w.country(me))), ("why.nuclear_risk", 1.1 * nuclear::limited(w, x) * (w.date.months_since(x.since) as f64 / 3.0).min(1.0)), ("why.conflict.limited", 1.3 * nuclear::aims(w, x) * (w.date.months_since(x.since) as f64 / 4.0).min(1.0)), ("why.conflict.stalemate", 0.1 * (w.date.months_since(x.since) as f64 / 60.0).powi(3) * (1.0 - trend.max(0.0)))]
}
fn occupied(w: &World, of: CountryId, by: &[CountryId]) -> f64 { let c = w.country(of); c.regions.iter().filter(|r| r.occupied_by.is_some_and(|o| by.contains(&o))).map(|r| r.pop.total()).sum::<f64>() / c.population().max(1e-9) }
pub fn follows(w: &World, i: usize, me: CountryId, terms: &str) -> Vec<(&'static str, f64)> {
    let x = &w.wars[i];
    let (ours, foes) = if x.attackers.contains(&me) { (&x.attackers, &x.defenders) } else { (&x.defenders, &x.attackers) };
    let mine = strength(w.country(me));
    let theirs: f64 = foes.iter().map(|c| strength(w.country(*c))).sum();
    let terms = if terms == "white" { "white" } else { "status_quo" };
    let mut v = peace_value(w, i, me, terms, 0.0);
    v.push(("why.leader_quit", 0.3 + 0.3 * (w.diplomacy.score(me, ours[0]) / 100.0).max(0.0)));
    v.push(("why.alone", 0.5 * (1.0 - (mine / theirs.max(1e-6)).min(1.5))));
    v
}
pub fn released(w: &World, i: usize, leader: CountryId, member: CountryId, terms: &str) -> Vec<(&'static str, f64)> {
    let x = &w.wars[i];
    let foes = if x.attackers.contains(&member) { &x.attackers } else { &x.defenders };
    let ours = if x.attackers.contains(&member) { &x.defenders } else { &x.attackers };
    let share = strength(w.country(member)) / foes.iter().map(|c| strength(w.country(*c))).sum::<f64>().max(1e-6);
    let (kept, lost) = (occupied(w, member, ours), occupied(w, leader, &[member]));
    vec![("why.fewer_foes", 0.2 + 0.5 * share), ("why.terms", if terms == "white" { 2.0 * lost - 1.2 * kept } else { 0.8 * kept - 2.0 * lost })]
}
fn holdouts(w: &World, i: usize, terms: &str, winner: CountryId) -> [Vec<CountryId>; 2] {
    let x = &w.wars[i];
    [&x.attackers, &x.defenders].map(|side| side.iter().skip(1).copied().filter(|m| {
        if !w.country(*m).alive() || side.contains(&winner) && matches!(terms, "capitulation" | "puppet") { return false; }
        answers_himself(w, *m) || sum(&follows(w, i, *m, terms)) <= 0.0
    }).collect())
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
pub fn leave(w: &mut World, i: usize, me: CountryId, terms: &str) {
    let Some(x) = w.wars.get(i).filter(|x| x.until.is_none()).cloned() else { return };
    let side = usize::from(x.defenders.contains(&me));
    let (ours, foes) = if side == 0 { (&x.attackers, &x.defenders) } else { (&x.defenders, &x.attackers) };
    if !ours.contains(&me) { return; }
    let (lead, foe) = (ours[0], foes[0]);
    if lead == me { settle(w, i, terms, foe, 0.0); return; }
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
    shift(w, me, lead, -12.0, 0.4);
    sign(w, me, foe, TreatyKind::NonAggression, false, Some(60));
    w.emit(Event::new("war_left", 74.0).country(me).country(foe).country(lead).cause(cause).args(args! {"country" => cref(me), "foe" => cref(foe), "side" => cref(lead), "terms" => format!("#peace.{terms}")}));
}
pub fn settle(w: &mut World, i: usize, terms: &str, winner: CountryId, reparations: f64) {
    if w.wars.get(i).is_none_or(|x| x.until.is_some()) { return; }
    let stay = holdouts(w, i, terms, winner);
    conclude(w, i, terms, winner, reparations, stay);
}
pub fn conclude(w: &mut World, i: usize, terms: &str, winner: CountryId, reparations: f64, stay: [Vec<CountryId>; 2]) {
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
            if answers_himself(w, *m) { offer(w, foe, *m, OfferKind::Peace { war: n as u32, terms: if terms == "white" { "white" } else { "status_quo" }.into(), reparations: 0.0 }); }
        } }
        let (p, q) = (w.wars[n].attackers[0], w.wars[n].defenders[0]);
        let cause = x.cause;
        w.emit(Event::new("war_goes_on", 76.0).country(p).country(q).cause(cause).args(args! {"a" => cref(p), "b" => cref(q), "first" => cref(a), "second" => cref(d)}));
    }
    let (today, cause) = (w.date, w.cause(Some(winner), "cause.peace", args! {"a" => cref(a), "b" => cref(d)}, false));
    w.wars[i].until = Some(today);
    w.wars[i].outcome = Some(terms.into());
    w.wars[i].front.clear();
    cease(w, i);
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
    if terms == "white" { for r in &mut w.country_mut(d).regions { if r.occupied_by.is_some_and(|o| x.attackers.contains(&o)) { r.occupied_by = None; } } }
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
    if reparations > 0.0 { let payer = if winner == a { d } else { a }; let sum = reparations * w.country(payer).econ.m.gdp; transfer(w, payer, winner, sum); }
    for c in x.attackers.iter().chain(&x.defenders) { if wars_of(w, *c).next().is_none() { w.country_mut(*c).military.mobilization = 0; } }
    for p in &x.attackers { for q in &x.defenders { shift(w, *p, *q, 8.0, 0.0); let r = w.diplomacy.rel_mut(*p, *q); r.base = r.base.max(-85.0); } }
    sign(w, a, d, TreatyKind::NonAggression, false, Some(60));
    w.emit(Event::new("peace", 88.0).country(a).country(d).cause(cause).args(args! {"a" => cref(a), "b" => cref(d), "terms" => format!("#peace.{terms}")}));
}
pub fn withdraw(w: &mut World, who: CountryId, from: CountryId, cause: CauseId) {
    let _ = cause;
    for i in 0..w.wars.len() { let x = &w.wars[i]; if x.until.is_none() && x.attackers[0] == who && (x.defenders.contains(&from) || w.diplomacy.score(from, x.defenders[0]) > 20.0) { let d = x.defenders[0]; settle(w, i, "white", d, 0.0); } }
    for c in &mut w.countries { for r in &mut c.regions { if r.occupied_by == Some(who) && c.id == from { r.occupied_by = None; } } }
}

pub fn strike(w: &mut World, ctx: &Ctx, from: CountryId, r: RegionId, scale: &str, cause: CauseId) -> Result<bool, String> {
    let to = w.region_loc[r.i()].0;
    let blow = match scale { "tactical" => Blow::Tactical, "counterforce" => Blow::Counterforce, _ => Blow::Cities };
    let works = nuclear::strike(w, ctx, &book(ctx.data), from, r, blow, cause)?;
    if !at_war(w, from, to) { declare(w, ctx, from, to, "punish", vec![], cause); }
    Ok(works)
}

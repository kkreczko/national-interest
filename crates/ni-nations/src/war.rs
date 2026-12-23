use crate::{diplomacy::*, power::*};
use ni_core::prelude::*;

const DEFENSE: f64 = 1.55;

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
fn side(w: &World, near: &[std::collections::BTreeSet<CountryId>], members: &[CountryId], foe: CountryId, home: bool) -> f64 {
    let lead = members[0];
    members.iter().map(|c| {
        let commit = if *c == lead { 0.9 } else { (0.15 + 0.35 * (w.diplomacy.score(*c, lead) / 100.0).max(0.0)) * 0.8 };
        strength(w.country(*c)) * commit / (wars_of(w, *c).count().max(1) as f64).sqrt() * if home && *c == lead { 1.0 } else { reach(w, near, *c, if home { lead } else { foe }) }
    }).sum()
}

pub fn month(w: &mut World, ctx: &Ctx) {
    let near = neighbors(w);
    repair(w, ctx);
    for i in 0..w.wars.len() { if w.wars[i].until.is_none() { fight(w, ctx, &near, i); } }
}
fn repair(w: &mut World, ctx: &Ctx) {
    let infra = ctx.data.policy("spend_infrastructure").i();
    let hot: Vec<RegionId> = w.wars.iter().filter(|x| x.until.is_none()).flat_map(|x| x.front.iter().map(|f| f.0)).collect();
    for c in &mut w.countries { let k = 0.003 + 0.25 * c.policies[infra]; for r in &mut c.regions { if r.damage > 0.0 && !hot.contains(&r.id) { r.damage = (r.damage - k * 0.8).max(0.0); } } }
    for e in &mut w.network.edges { if e.damage > 0.0 { e.damage = (e.damage - 0.03).max(0.0); } }
}
fn fight(w: &mut World, ctx: &Ctx, near: &[std::collections::BTreeSet<CountryId>], i: usize) {
    let x = w.wars[i].clone();
    let (a, d) = (x.attackers[0], x.defenders[0]);
    let mut rng = ctx.rng("nations.war", i as u64);
    let (pa, pd) = (side(w, near, &x.attackers, d, false), side(w, near, &x.defenders, a, true) * DEFENSE * (0.9 + 0.3 * w.country(d).society.cohesion));
    let edge = (pa / pd.max(1e-6)).max(1e-3).ln().clamp(-1.6, 1.6) + rng.normal() * 0.1;
    let mut front = x.front.clone();
    if front.is_empty() { front = open_front(w, near, &x, a, d); }
    let contact = !front.is_empty();
    let heat = if contact { (1.0 - 0.35 * edge.abs()).clamp(0.4, 1.0) } else { 0.25 };
    let mut events = vec![];
    let mut opened = vec![];
    for (r, p) in &mut front {
        let reg = w.region(*r);
        let tough = 1.0 + reg.area / 120_000.0 + (reg.pop.total() / 3000.0).min(1.5);
        let held = reg.occupied_by.is_some();
        *p += edge * 0.11 / tough + rng.normal() * 0.012;
        if !held && *p >= 1.0 {
            opened.extend(adjacent_regions(w, *r).into_iter().filter(|n| w.region_loc[n.i()].0 == d && w.region(*n).occupied_by.is_none()));
            w.region_mut(*r).occupied_by = Some(a);
            events.push(("region_taken", *r, a, d));
        } else if held && *p <= 0.3 {
            w.region_mut(*r).occupied_by = None;
            events.push(("region_freed", *r, d, a));
        }
    }
    front.retain(|(r, p)| if w.region(*r).occupied_by.is_some() { *p < 1.0 } else { *p > 0.0 });
    if edge < -0.12 && front.iter().filter(|f| w.region(f.0).occupied_by.is_some()).count() == 0 {
        let held: Vec<RegionId> = w.country(d).regions.iter().filter(|r| r.occupied_by == Some(a)).map(|r| r.id).collect();
        if let Some(r) = held.into_iter().find(|r| adjacent_regions(w, *r).iter().any(|n| w.region_loc[n.i()].0 == d && w.region(*n).occupied_by.is_none())) { front.push((r, 0.95)); }
    }
    if edge > 0.0 { for r in opened { if front.len() < 6 && !front.iter().any(|f| f.0 == r) { front.push((r, 0.08)); } } }

    let mut losses = [0.0; 2];
    for (s, members, tilt) in [(0, &x.attackers, -0.45), (1, &x.defenders, 0.45)] {
        for c in members {
            let lead = *c == members[0];
            let share = if lead { 1.0 } else { 0.12 };
            let m = &mut w.country_mut(*c).military;
            let lost = m.personnel * 0.011 * heat * share * (tilt * edge).exp() * if s == 0 { 1.25 } else { 1.0 };
            m.personnel = (m.personnel - lost).max(100.0);
            m.equipment *= 1.0 - 0.011 * heat * share;
            m.supplies = (m.supplies + (0.7 - m.supplies) * 0.08 - 0.028 * heat * share).clamp(0.05, 1.0);
            m.morale = (m.morale - 0.004 * heat * share + if s == 0 { 0.006 } else { -0.006 } * edge * share).clamp(0.05, 1.0);
            losses[s] += lost;
            fallen(w.country_mut(*c), lost * 0.45);
        }
    }
    let mut civilian = 0.0;
    for (r, _) in &front { civilian += bomb(w, *r, 0.010 * heat, 0.00003); }
    let targets = w.country(d).regions.len();
    let deep = w.country(d).regions[rng.below(targets)].id;
    civilian += bomb(w, deep, 0.03 * (pa / (pa + pd)), 0.00001);
    let border: Vec<RegionId> = w.country(a).regions.iter().map(|r| r.id).filter(|r| adjacent_regions(w, *r).iter().any(|n| w.region_loc[n.i()].0 == d)).collect();
    if let Some(r) = rng.pick(&border).copied() { civilian += bomb(w, r, 0.012 * (pd / (pa + pd)), 0.000004); }
    let n = w.network.regions;
    let near_front: Vec<u16> = front.iter().map(|f| f.0.0).collect();
    for e in &mut w.network.edges { if e.a < n && e.b < n && (near_front.contains(&e.a) || near_front.contains(&e.b)) { e.damage = (e.damage + 0.06 * heat).min(0.75); } }

    let held = w.country(d).regions.iter().filter(|r| r.occupied_by == Some(a)).map(|r| r.pop.total()).sum::<f64>() / w.country(d).population().max(1e-9);
    let tired = |c: &Country, lost: f64| 0.0025 * heat + 0.5 * lost / c.military.personnel.max(1.0) * 0.12 + 0.004 * (0.45 - c.politics.approval).max(0.0);
    let (ta, td) = (tired(w.country(a), losses[0]), tired(w.country(d), losses[1]));
    let z = &mut w.wars[i];
    z.front = front;
    z.exhaustion[0] = (z.exhaustion[0] + ta).min(1.0);
    z.exhaustion[1] = (z.exhaustion[1] + td * 0.85).min(1.0);
    for s in 0..2 { z.losses[s] += losses[s]; }
    z.civilian += civilian;
    let goal = (edge * 30.0 + 160.0 * held + 25.0 * (z.exhaustion[1] - z.exhaustion[0])).clamp(-100.0, 100.0);
    z.score += (goal - z.score) * 0.15;
    let cause = z.cause;
    for (key, r, winner, loser) in events {
        w.emit(Event::new(key, 70.0).country(a).country(d).region(r).entity(EntityRef::Region(r)).cause(cause).args(args! {"region" => EntityRef::Region(r), "winner" => cref(winner), "loser" => cref(loser)}));
    }
    let cap = w.region(w.country(d).capital).occupied_by.is_some();
    if cap && pd < pa * 0.35 || pd < pa * 0.06 && contact { settle(w, i, "capitulation", a, 0.0); }
}
fn open_front(w: &World, near: &[std::collections::BTreeSet<CountryId>], x: &War, a: CountryId, d: CountryId) -> Vec<(RegionId, f64)> {
    let ours = |r: RegionId| w.region_loc[r.i()].0 == a || w.region(r).occupied_by == Some(a);
    let mut v: Vec<RegionId> = w.country(d).regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.id).filter(|r| adjacent_regions(w, *r).iter().any(|n| ours(*n))).collect();
    if v.is_empty() && !near[a.i()].contains(&d) && w.country(a).military.projection > 0.3 {
        v = w.country(d).regions.iter().filter(|r| r.coastal && r.occupied_by.is_none()).map(|r| r.id).take(1).collect();
    }
    v.sort_by_key(|r| (!x.targets.contains(r), *r));
    v.truncate(4);
    v.into_iter().map(|r| (r, 0.1)).collect()
}
fn fallen(c: &mut Country, dead: f64) {
    let base: f64 = c.regions.iter().map(|r| r.pop.aged(20, 45)).sum::<f64>().max(1e-9);
    let k = (dead / 1000.0 / base).min(0.05);
    for r in &mut c.regions { for b in &mut r.pop.ages[4..9] { for e in b { *e *= 1.0 - k; } } }
}
fn bomb(w: &mut World, r: RegionId, damage: f64, deaths: f64) -> f64 {
    let x = w.region_mut(r);
    x.damage = (x.damage + damage * (1.0 - x.damage)).min(1.0);
    let k = deaths * (1.0 + x.damage);
    let dead = x.pop.total() * k * 1000.0;
    for b in &mut x.pop.ages { for e in b { *e *= 1.0 - k; } }
    dead
}

pub fn peace_value(w: &World, i: usize, me: CountryId, terms: &str, reparations_for_me: f64) -> Vec<(&'static str, f64)> {
    let x = &w.wars[i];
    let attacker = x.attackers.contains(&me);
    let s = usize::from(!attacker);
    let d = x.defenders[0];
    let c = w.country(d);
    let held = c.regions.iter().filter(|r| r.occupied_by == Some(x.attackers[0])).map(|r| r.pop.total()).sum::<f64>() / c.population().max(1e-9);
    let trend = x.score / 100.0 * if attacker { 1.0 } else { -1.0 };
    let deal = match (terms, attacker) {
        ("status_quo", true) => 0.1 + 1.2 * held, ("status_quo", false) => -0.15 - 2.2 * held,
        ("white", true) => -0.25 - 2.0 * held, ("white", false) => 0.45,
        (_, true) => 0.8, (_, false) => -1.1,
    };
    vec![("why.exhaustion", 0.95 * x.exhaustion[s]), ("why.war_trend", -0.6 * trend), ("why.terms", deal), ("why.reparations", reparations_for_me), ("why.pride", -0.25 - 0.2 * aggression(w, me))]
}
pub fn settle(w: &mut World, i: usize, terms: &str, winner: CountryId, reparations: f64) {
    if w.wars.get(i).is_none_or(|x| x.until.is_some()) { return; }
    let x = w.wars[i].clone();
    let (a, d) = (x.attackers[0], x.defenders[0]);
    let (today, cause) = (w.date, w.cause(Some(winner), "cause.peace", args! {"a" => cref(a), "b" => cref(d)}, false));
    w.wars[i].until = Some(today);
    w.wars[i].outcome = Some(terms.into());
    w.wars[i].front.clear();
    if terms == "white" { for r in &mut w.country_mut(d).regions { if r.occupied_by.is_some_and(|o| x.attackers.contains(&o)) { r.occupied_by = None; } } }
    if terms == "capitulation" {
        if winner == a {
            for r in &mut w.country_mut(d).regions { r.occupied_by = if x.targets.contains(&r.id) || (x.goal == "regions" && x.targets.is_empty() && r.occupied_by.is_some()) { Some(a) } else { None }; }
            let c = w.country_mut(d);
            c.military.personnel *= 0.4;
            c.military.regular *= 0.4;
            c.military.equipment *= 0.4;
        } else { for r in &mut w.country_mut(d).regions { r.occupied_by = None; } }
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

pub fn strike(w: &mut World, ctx: &Ctx, from: CountryId, r: RegionId, strategic: bool, cause: CauseId) -> Result<bool, String> {
    let m = &mut w.country_mut(from).military;
    if m.nukes == 0 { return Err("to państwo nie ma broni jądrowej".into()); }
    let volley = if strategic { m.nukes.min(60) } else { 1 };
    m.nukes -= volley;
    let mut rng = ctx.rng("nations.nuke", (from.0 as u64) << 16 | r.0 as u64);
    let works = if strategic { true } else { rng.chance(m.nuke_reliability) };
    let to = w.region_loc[r.i()].0;
    if !works {
        w.diplomacy.resolve[from.i()] = 0.05;
        w.emit(Event::new("nuke_failed", 95.0).country(from).country(to).region(r).cause(cause).args(args! {"from" => cref(from), "to" => cref(to), "region" => EntityRef::Region(r)}));
    } else {
        let hit: Vec<RegionId> = if strategic { w.country(to).regions.iter().map(|x| x.id).collect() } else { vec![r] };
        let force = if strategic { (volley as f64 * w.country(from).military.nuke_reliability / hit.len() as f64).min(8.0) } else { 1.0 };
        let mut dead = 0.0;
        for h in hit { dead += bomb(w, h, (0.45 * force).min(0.95), (0.035 * force).min(0.35)); }
        w.emit(Event::new("nuke_strike", 100.0).country(from).country(to).region(r).cause(cause).args(args! {"from" => cref(from), "to" => cref(to), "region" => EntityRef::Region(r), "dead" => (dead / 1000.0).round()}));
        w.impact(cref(to), -1.0, 0.0, cause);
    }
    for x in w.country_ids().collect::<Vec<_>>() { if x != from { shift(w, from, x, if works { -70.0 } else { -45.0 }, 0.8); } }
    let avenger = if w.country(to).military.nukes > 0 { Some(to) } else { w.countries.iter().filter(|x| x.id != from && x.military.nukes > 0 && w.diplomacy.treaty(x.id, to, TreatyKind::Alliance)).max_by_key(|x| x.military.nukes).map(|x| x.id) };
    if let Some(v) = avenger.filter(|v| strategic || *v == to || works) {
        let first = !w.events.iter().rev().take_while(|e| e.date == w.date).any(|e| e.key.starts_with("nuke_") && e.countries.first() == Some(&v));
        if first {
            let answer = w.cause(Some(v), "cause.retaliation", args! {"from" => cref(v), "to" => cref(from)}, false);
            let target = w.country(from).capital;
            let _ = strike(w, ctx, v, target, strategic, answer);
        }
    }
    if !at_war(w, from, to) { declare(w, ctx, from, to, "punish", vec![], cause); }
    Ok(works)
}

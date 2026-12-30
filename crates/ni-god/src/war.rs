use crate::{power::*, rules::rules};
use ni_core::prelude::*;
use ni_nations::{god, war};

const PACTS: [(&str, TreatyKind); 6] = [("alliance", TreatyKind::Alliance), ("defense_pact", TreatyKind::DefensePact), ("non_aggression", TreatyKind::NonAggression), ("free_trade", TreatyKind::FreeTrade), ("customs_union", TreatyKind::CustomsUnion), ("intel_sharing", TreatyKind::IntelSharing)];

pub fn powers() -> Vec<Power> {
    use Scope::*;
    vec![
        power("war", WAR, States, vec![ask("by", Kind::State), pick("goal", &["regions", "regime", "punish"])], |w, a| others(w, a, "by", |w, x, y| !fighting(w, x, y), "these states are already at war"), begin),
        power("peace", WAR, States, vec![pick("terms", &["white", "status_quo", "cession", "puppet", "capitulation"]), maybe("winner", Kind::State)], |w, a| { let n = wars(w, a).len(); if n == 0 { Err("these states are not at war".into()) } else { Ok(guess(&[("wars", n as f64)])) } }, peace),
        power("relations", WAR, States, vec![ask("with", Kind::State), num("score", -100.0, 100.0, "points", 50.0)], |w, a| others(w, a, "with", |_, _, _| true, ""), |w, a| { let k = a.n("score"); for (x, y) in pairs(w, a, "with") { god::relate(w, x, y, k); } Ok(()) }),
        power("pact", WAR, States, vec![ask("with", Kind::State), pick("treaty", &PACTS.map(|p| p.0)), flag("on", true)], |w, a| { let k = pact(a); let on = a.on("on"); others(w, a, "with", |w, x, y| w.diplomacy.treaty(x, y, k) != on, "nothing would change between these states") }, |w, a| { let (k, on) = (pact(a), a.on("on")); for (x, y) in pairs(w, a, "with") { if w.diplomacy.treaty(x, y, k) != on { god::pact(w, x, y, k, on); } } Ok(()) }),
        power("army", WAR, States, vec![num("factor", 0.0, 5.0, "times", 0.5)], plain, army),
        power("warheads", WAR, States, vec![num("count", 0.0, 20_000.0, "warheads", 50.0)], plain, warheads),
        power("nuke", WAR, Regions, vec![ask("by", Kind::State), pick("scale", &["tactical", "counterforce", "cities"])], armed, launch),
        power("border", WAR, States, vec![ask("by", Kind::State), pick("lane", &Lane::ALL.map(Lane::id)), num("months", 0.0, 240.0, "months", 12.0)], |w, a| { let l = lane(a); let by = a.state(w, "by").ok_or("name the states")?; let why = a.aim.states.iter().filter(|c| **c != by).map(|c| ni_nations::borders::check(w, &BorderOrder::new(by, Some(*c), l, bar(l), w.date, "decision"))).collect::<Vec<_>>(); if why.iter().any(Result::is_ok) { Ok(Guess::new()) } else { Err(why.into_iter().find_map(Result::err).unwrap_or("choose another country".into())) } }, shut),
    ]
}
fn lane(a: &Cast) -> Lane { Lane::ALL.into_iter().find(|l| l.id() == a.s("lane")).unwrap_or(Lane::Goods) }
fn bar(l: Lane) -> Bar { l.levels().last().copied().unwrap_or(Bar::Closed) }
fn pact(a: &Cast) -> TreatyKind { PACTS.iter().find(|p| p.0 == a.s("treaty")).map_or(TreatyKind::Alliance, |p| p.1) }
pub fn fighting(w: &World, a: CountryId, b: CountryId) -> bool { w.wars.iter().any(|x| x.until.is_none() && (x.attackers.contains(&a) && x.defenders.contains(&b) || x.attackers.contains(&b) && x.defenders.contains(&a))) }
fn pairs(w: &World, a: &Cast, k: &str) -> Vec<(CountryId, CountryId)> { let Some(b) = a.state(w, k) else { return vec![] }; a.aim.states.iter().filter(|c| **c != b).map(|c| (b, *c)).collect() }
fn others(w: &World, a: &Cast, k: &str, fits: impl Fn(&World, CountryId, CountryId) -> bool, why: &str) -> Result<Guess, String> {
    let v = pairs(w, a, k);
    if v.is_empty() { return Err("choose another country".into()); }
    let n = v.iter().filter(|(x, y)| fits(w, *x, *y)).count();
    if n == 0 { Err(why.into()) } else { Ok(guess(&[("states", n as f64)])) }
}
fn begin(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let goal = a.s("goal").to_string();
    for (x, y) in pairs(w, a, "by") {
        if fighting(w, x, y) || !w.country(y).alive() { continue; }
        let targets = if goal == "regions" { a.aim.regions.iter().copied().filter(|r| w.owner(*r) == y && a.aim.regions.len() < w.country(y).regions.len()).collect() } else { vec![] };
        let cause = natural(w, "hatred", args! {"a" => EntityRef::Country(x), "b" => EntityRef::Country(y)});
        war::declare(w, a.ctx, x, y, &goal, targets, cause);
    }
    Ok(())
}
fn wars(w: &World, a: &Cast) -> Vec<usize> {
    let has = |v: &[CountryId]| v.iter().any(|c| a.aim.states.contains(c));
    let inner: Vec<usize> = (0..w.wars.len()).filter(|i| { let x = &w.wars[*i]; x.until.is_none() && has(&x.attackers) && has(&x.defenders) }).collect();
    if !inner.is_empty() { return inner; }
    (0..w.wars.len()).filter(|i| { let x = &w.wars[*i]; x.until.is_none() && (has(&x.attackers) || has(&x.defenders)) }).collect()
}
fn peace(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let terms = a.s("terms").to_string();
    let list = wars(w, a);
    a.note("wars", list.len());
    for i in list {
        let x = &w.wars[i];
        let winner = a.state(w, "winner").map(|c| if x.defenders.contains(&c) { x.defenders[0] } else { x.attackers[0] }).unwrap_or(if x.score < 0.0 { x.defenders[0] } else { x.attackers[0] });
        god::end(w, i, &terms, winner);
    }
    Ok(())
}
fn army(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let k = a.n("factor");
    for c in a.aim.states.clone() {
        let co = w.country_mut(c);
        let f = &mut co.forces;
        let mut home = 0.0;
        for u in &mut f.units {
            let men = (u.men * k).min(u.full);
            home += u.men - men;
            u.men = men;
            for i in 0..u.gear.len() { u.gear[i] = (u.gear[i] * k).min(u.need[i].max(u.gear[i].min(u.gear[i] * k))); }
        }
        for v in f.stock.iter_mut() { *v *= k; }
        for g in &mut f.wings { g.planes *= k; g.full = g.full.max(g.planes); }
        for s in &mut f.fleets { for i in 0..s.ships.len() { s.ships[i] *= k; s.full[i] = s.full[i].max(s.ships[i]); } }
        f.ammo *= k;
        f.other_gear *= k;
        let spare = f.other * (1.0 - k.min(1.0)) + f.pool * (1.0 - k.min(1.0));
        f.other *= k.min(1.0);
        f.pool *= k.min(1.0);
        f.reservists += (home + spare).max(0.0);
        co.military.regular *= k.max(rule.war.kept);
        co.military.equipment *= k.clamp(rule.war.kept, rule.war.kit_most);
        let args = args! {"country" => EntityRef::Country(c), "factor" => (100.0 * k).round()};
        let key = if k < 1.0 { "disarmed" } else { "armed" };
        let cause = natural(w, key, args.clone());
        seen(w, key, rule.war.news_army, Some(c), None, cause, args);
    }
    Ok(())
}
fn warheads(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let n = a.n("count").round() as u32;
    for c in a.aim.states.clone() {
        let co = w.country_mut(c);
        let was = co.military.nukes;
        co.military.nukes = n;
        if n > 0 {
            if co.military.nuke_reliability <= 0.0 { co.military.nuke_reliability = rule.war.reliability; }
            if co.forces.arsenal.legs.iter().sum::<f64>() <= 0.0 { co.forces.arsenal.legs = rule.war.legs; }
        } else { co.forces.arsenal.material = 0.0; co.military.nuke_program = 0.0; }
        ni_military::nuclear::publish(co);
        if (was > 0) == (n > 0) { continue; }
        let args = args! {"country" => EntityRef::Country(c), "count" => n};
        let key = if n > 0 { "bomb" } else { "no_bomb" };
        let cause = natural(w, key, args.clone());
        seen(w, key, rule.war.news_heads, Some(c), None, cause, args);
    }
    Ok(())
}
fn armed(w: &World, a: &Cast) -> Result<Guess, String> {
    let rule = rules(a.ctx.data);
    let by = a.state(w, "by").ok_or("name the states")?;
    if w.country(by).military.nukes == 0 { return Err("this country has no nuclear weapons".into()); }
    let hit: Vec<RegionId> = a.aim.regions.iter().copied().filter(|r| w.owner(*r) != by).collect();
    if hit.is_empty() { return Err("a state cannot strike its own land".into()); }
    if hit.len() > rule.war.strikes { return Err(format!("no more than {} regions can be struck at once", rule.war.strikes)); }
    Ok(guess(&[("strikes", hit.len() as f64), ("living_there", hit.iter().map(|r| w.region(*r).pop.total()).sum::<f64>() * 1000.0)]))
}
fn launch(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let Some(by) = a.state(w, "by") else { return Ok(()) };
    let scale = a.s("scale").to_string();
    let mut n = 0;
    let mut struck: Vec<CountryId> = vec![];
    for r in a.aim.regions.clone() {
        let to = w.owner(r);
        if scale != "tactical" { if struck.contains(&to) { continue; } struck.push(to); }
        if to == by || w.country(by).military.nukes == 0 { continue; }
        let cause = natural(w, "launch", args! {"a" => EntityRef::Country(by), "b" => EntityRef::Country(to)});
        if war::strike(w, a.ctx, by, r, &scale, cause).is_ok_and(|x| x) { n += 1; }
    }
    a.note("strikes", n);
    Ok(())
}
fn shut(w: &mut World, a: &mut Cast) -> Result<(), String> {
    let rule = rules(a.ctx.data);
    let (l, m) = (lane(a), a.n("months").round() as i32);
    for (by, on) in pairs(w, a, "by") { if let Err(e) = god::shut(w, a.ctx, by, on, l, bar(l), m) && a.aim.states.len() < rule.war.alone { return Err(e); } }
    a.until = a.last(w);
    Ok(())
}

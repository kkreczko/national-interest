use crate::{battle, book::*, field, staff, upkeep};
use ni_core::prelude::*;
use std::collections::BTreeMap;

fn r(x: f64, d: i32) -> f64 { let k = 10f64.powi(d); (x * k).round() / k }
fn gear(g: &Gear) -> Value { json!(GEAR.iter().zip(g).map(|(k, x)| (k.to_string(), json!(x.round()))).collect::<serde_json::Map<String, Value>>()) }
pub fn known(w: &World, v: Viewer, c: CountryId) -> f64 { if v.sees(c) { 1.0 } else { v.country.map_or(0.0, |m| w.country(m).services.intel.get(c.i()).copied().unwrap_or(0.2) as f64) } }
pub fn blur(w: &World, v: Viewer, c: CountryId, salt: u64) -> f64 {
    let k = known(w, v, c);
    if k >= 1.0 { return 1.0; }
    let mut rng = Rng::derive(w.seed, (w.date.0 / 6) as u64, "military.estimate", salt << 20 | (c.0 as u64) << 8 | v.country.map_or(0, |x| x.0 as u64 % 251));
    (1.0 + rng.normal() * 0.35 * (1.0 - k)).clamp(0.3, 2.0)
}
fn round_to(x: f64, k: f64) -> f64 { if k >= 1.0 { x.round() } else { (x / 500.0).round() * 500.0 } }

pub fn title(w: &World, ctx: &Ctx, u: &Unit) -> String {
    let size = if u.size == Echelon::Division { "division" } else { "brigade" };
    w.render(ctx.data, &w.settings.lang, &format!("unit.{size}.{}", u.arm.id()), &args! {"n" => u.number})
}
fn unit(w: &World, ctx: &Ctx, b: &Book, c: &Country, u: &Unit, full: bool) -> Value {
    let mut o = json!({
        "id": u.id, "name": title(w, ctx, u), "arm": u.arm.id(), "size": u.size, "corps": u.corps, "men": u.men.round(), "full": u.full.round(), "equipped": r(equipped(b, u), 2),
        "training": r(u.training, 2), "experience": r(u.experience, 2), "morale": r(u.morale, 2), "org": r(u.org, 2), "supply": r(u.supply, 2), "ammo": r(u.ammo, 2), "fuel": r(u.fuel, 2), "dug": r(u.dug, 2),
        "region": u.region, "region_name": w.name(ctx.data, EntityRef::Region(u.region), &w.settings.lang), "sector": u.sector, "duty": u.duty, "battle": u.battle, "manual": u.manual, "cut": u.cut, "power": r(power(b, u), 2),
        "goal": u.goal, "travel": r(u.travel.max(0.0), 1),
    });
    if full {
        o["gear"] = gear(&u.gear);
        o["need"] = gear(&u.need);
        o["generation"] = json!(GEAR.iter().zip(&u.year).map(|(k, y)| (k.to_string(), json!(y.round()))).collect::<serde_json::Map<String, Value>>());
        let boss = c.forces.corps.iter().find(|q| q.id == u.corps).and_then(|q| q.commander);
        o["commander"] = boss.map_or(Value::Null, |p| person(w, c.id, p));
    }
    o
}
fn person(w: &World, c: CountryId, p: PersonId) -> Value { let x = w.person(p); json!({"id": EntityRef::Person(p), "name": x.called(&w.settings.lang), "competence": r(w.shown_ability(Viewer { country: Some(c), omniscient: false }, p, Office::ArmyChief), 2), "courage": r(x.traits.courage, 2), "cunning": r(x.traits.cunning, 2), "loyalty": r(0.5 * x.traits.loyalty + 0.5 * (0.5 + 0.5 * x.opinion_of(cref(c))), 2), "influence": r(x.influence, 2)}) }

fn sector(w: &World, ctx: &Ctx, b: &Book, s: &Sector, v: Viewer) -> Value {
    let x = &w.wars[s.war as usize];
    let lang = &w.settings.lang;
    let name = |q: RegionId| w.name(ctx.data, EntityRef::Region(q), lang);
    let mine = v.country.and_then(|c| side_of(x, c));
    let see = |k: usize| v.omniscient || mine == Some(k);
    let look = |k: usize, y: f64, step: f64| if see(k) { json!(r(y, 1)) } else if let Some(m) = mine { let eye = s.recon[m]; let mut rng = Rng::derive(w.seed, w.date.0 as u64, "military.look", (s.id as u64) << 2 | k as u64); json!((y * (1.0 + 0.4 * (1.0 - eye) * rng.normal()).max(0.2) / step).round() * step) } else { Value::Null };
    json!({
        "id": s.id, "war": s.war, "ends": s.ends, "names": [name(s.ends[0]), name(s.ends[1])], "holders": [holder(w, s.ends[0]), holder(w, s.ends[1])], "km": s.km.round(), "river": r(s.river, 2), "hills": r(s.hills, 2), "sea": s.sea,
        "side": mine, "posture": [if see(0) { json!(s.posture[0]) } else { Value::Null }, if see(1) { json!(s.posture[1]) } else { Value::Null }], "manual": mine.map(|k| s.manual[k]),
        "men": [look(0, s.men[0], 1000.0), look(1, s.men[1], 1000.0)], "power": [look(0, s.power[0], 1.0), look(1, s.power[1], 1.0)], "supply": [if see(0) { json!(r(s.supply[0], 2)) } else { Value::Null }, if see(1) { json!(r(s.supply[1], 2)) } else { Value::Null }],
        "recon": mine.map(|k| r(s.recon[k], 2)), "air": s.air, "blockade": s.blockade, "losses": s.losses.map(|l| (l / 100.0).round() * 100.0), "moved": r(s.moved, 3), "battle": s.battle,
        "works": s.ends.map(|q| r(w.warfare.works.get(&q).copied().unwrap_or(0.0), 2)), "gains": s.ends.map(|q| w.warfare.gains.get(&q).map_or(0.0, |h| r(h.share, 3))),
        "terrain": s.ends.map(|q| { let g = b.ground[q.i()]; json!({"hills": r(g.hills, 2), "forest": r(g.forest, 2), "town": r(g.town, 2), "river": r(g.river, 2), "marsh": r(g.low, 2)}) }),
        "chance": mine.filter(|k| s.men[*k] > 0.0).map(|k| r(battle::odds(&battle::forecast(w, b, s, k)), 2)),
        "why": mine.map(|k| battle::forecast(w, b, s, k).into_iter().map(|(t, y)| json!({"key": t, "text": ctx.data.text(lang, t), "value": r(y, 2)})).collect::<Vec<_>>()),
    })
}
fn brief(w: &World, ctx: &Ctx, x: &Battle, v: Viewer) -> Value {
    let lang = &w.settings.lang;
    let mine = v.country.and_then(|c| side_of(&w.wars[x.war as usize], c));
    let near = v.omniscient || mine.is_some();
    json!({
        "id": x.id, "war": x.war, "sector": x.sector, "region": x.region, "name": w.render(ctx.data, lang, "battle.name", &args! {"region" => EntityRef::Region(x.region)}), "attacker": x.attacker, "lead": x.lead, "side": mine, "limited": x.limited,
        "started": x.started, "hour": x.hour, "active": x.active(), "men": x.men.map(|m| (m / 500.0).round() * 500.0), "losses": x.losses.map(|m| (m / if near { 10.0 } else { 500.0 }).round() * if near { 10.0 } else { 500.0 }), "front_km": r((x.front - field::START).max(0.0), 1),
        "gear_lost": x.gear_lost.iter().map(gear).collect::<Vec<_>>(), "civilian": x.civilian.round(), "commanders": x.commanders.map(|p| p.map(|p| w.person(p).called(lang))),
        "verdict": x.verdict.as_ref().map(|q| json!({"winner": q.winner, "country": x.lead[q.winner as usize], "reason": q.reason, "text": ctx.data.text(lang, &format!("battle.reason.{}", q.reason)), "km": r(q.km, 1), "date": q.date, "factors": q.factors.iter().map(|(k, y)| json!({"key": k, "text": ctx.data.text(lang, k), "value": y})).collect::<Vec<_>>()})),
    })
}
fn outlook(x: &Battle, mine: Option<usize>) -> f64 {
    let (a, d) = (x.attacker, 1 - x.attacker);
    let fog = mine.map_or(0.0, |k| 1.0 - x.recon[k]);
    let mut rng = Rng::derive(x.seed, (x.hour / 24) as u64, "battle.outlook", mine.map_or(2, |k| k as u64));
    let edge = (field::strength(x, a).max(1.0) / field::strength(x, d).max(1.0)).ln() + 0.35 * fog * rng.normal();
    let ground = (field::front(x) - field::START) / 9.0;
    let sum = 2.6 * edge + 3.2 * ground + 3.0 * (field::grade(x, a) - field::grade(x, d)) - if x.limited { 2.1 } else { 0.2 };
    (1.0 / (1.0 + (-sum).exp())).clamp(0.05, 0.95)
}
fn paint(p: &Plan) -> Value { json!({"intent": p.intent, "axis": r(p.axis, 1), "breadth": r(p.breadth, 1), "line": r(p.line, 1), "commit": p.commit, "reserve_x": r(p.reserve_x, 1), "fire": p.fire.map(|f| f.map(|z| r(z, 1))), "air": p.air, "manual": p.manual}) }
fn scene(w: &World, ctx: &Ctx, x: &Battle, v: Viewer, since: Option<u32>) -> Value {
    let lang = &w.settings.lang;
    let mut o = brief(w, ctx, x, v);
    let mine = v.country.and_then(|c| side_of(&w.wars[x.war as usize], c));
    let names: BTreeMap<u32, String> = w.countries.iter().flat_map(|c| &c.forces.units).filter(|u| x.pieces.iter().any(|p| p.unit == u.id)).map(|u| (u.id, title(w, ctx, u))).collect();
    let over = !x.active();
    let sees = |i: usize| v.omniscient || over || mine == Some(x.pieces[i].side as usize);
    let look = |i: usize| { let p = &x.pieces[i]; if sees(i) { return [p.x, p.y]; } let fuzz = 3.0 * (1.0 - p.seen); let mut rng = Rng::derive(x.seed, 0, "battle.look", i as u64); [(p.x + fuzz * rng.normal()).clamp(0.0, x.width), (p.y + fuzz * rng.normal()).clamp(0.0, x.depth)] };
    let mut hidden = 0;
    let units: Vec<Value> = x.pieces.iter().enumerate().filter_map(|(i, p)| {
        let own = sees(i);
        if !own && p.seen < 0.25 { hidden += 1; return None; }
        let at = look(i);
        let mut q = json!({"id": i, "side": p.side, "owner": p.owner, "arm": p.arm.id(), "x": r(at[0], 2), "y": r(at[1], 2), "strength": r(p.men / p.full.max(1.0), if own { 2 } else { 1 }), "fate": p.fate, "seen": r(p.seen, 2), "hit": p.hit > 0.5, "range": p.range});
        if own {
            for (k, y) in [("men", json!(p.men.round())), ("morale", json!(r(p.morale, 2))), ("org", json!(r(p.org, 2))), ("ammo", json!(r(p.ammo, 2))), ("dug", json!(r(p.dug, 2))), ("task", json!(p.task)), ("goal", json!([r(p.tx, 1), r(p.ty, 1)])), ("unit", json!(p.unit)), ("name", json!(names.get(&p.unit))), ("order", p.own.map_or(Value::Null, |o| paint(&o)))] { q[k] = y; }
        } else { q["men"] = json!((p.men / 100.0).round() * 100.0); }
        Some(q)
    }).collect();
    let plan = |k: usize| paint(&x.plans[k]);
    let trail: Vec<Value> = x.trace.iter().filter(|t| since.is_none_or(|h| t.hour >= h)).filter_map(|t| {
        let ours = v.omniscient || over || mine == Some(t.side as usize);
        let known = |i: Option<u16>| i.map(|i| i as usize).filter(|i| x.pieces.get(*i).is_some_and(|p| sees(*i) || p.seen >= 0.25));
        let from = known(t.from);
        if !ours && matches!(t.act, Act::Broken | Act::Destroyed | Act::Retreat) && from.is_none() { return None; }
        let at = if ours || t.act == Act::Air || t.act == Act::Breach { Some(t.at.map(|z| r(z as f64, 1))) } else { from.map(|i| look(i).map(|z| r(z, 1))) };
        let to = known(t.to);
        let goal = if ours && !v.omniscient && !over { to.map(|i| look(i).map(|z| r(z, 1))).unwrap_or(t.goal.map(|z| (z as f64 / 3.0).round() * 3.0)) } else { t.goal.map(|z| r(z as f64, 1)) };
        Some(json!({"hour": t.hour, "kind": t.act, "side": t.side, "from": from, "to": to, "at": at, "goal": goal, "area": r(t.area as f64, 1), "n": if t.act == Act::Air || ours { json!(r(t.n as f64, 1)) } else { Value::Null }}))
    }).collect();
    let line = |v: &Vec<Vec<[f32; 2]>>| json!(v.iter().map(|l| l.iter().map(|p| [r(p[0] as f64, 1), r(p[1] as f64, 1)]).collect::<Vec<_>>()).collect::<Vec<_>>());
    o["field"] = json!({"width": x.width, "depth": x.depth, "cols": x.cols, "rows": x.rows, "cells": x.cells, "legend": field::CELLS.iter().map(|k| json!({"id": k, "text": ctx.data.text(lang, &format!("ground.{k}"))})).collect::<Vec<_>>(), "start": field::START, "gain": 9.0, "breakthrough": field::DEPTH - 12.0, "mud": r(x.mud, 2), "snow": r(x.snow, 2), "fort": r(x.fort, 2), "tick_hours": field::TICK, "limit": field::limit(x), "roads": line(&x.roads), "rivers": line(&x.rivers), "night": matches!(x.hour % 24, 0..=4 | 20..=23)});
    o["units"] = json!(units);
    o["events"] = json!(trail);
    o["planes_lost"] = json!(x.downed.map(|n| n.round()));
    o["held"] = json!(battle::held(w, x));
    o["hidden"] = if v.omniscient { json!(0) } else { json!(hidden > 0) };
    o["plans"] = json!([0, 1].map(|k| if v.omniscient || mine == Some(k) { plan(k) } else { Value::Null }));
    o["grade"] = json!([0u8, 1].map(|k| r(field::grade(x, k), 2)));
    o["supply"] = json!([0, 1].map(|k| if v.omniscient || mine == Some(k) { json!(r(x.supply[k], 2)) } else { Value::Null }));
    o["recon"] = json!(mine.map(|k| r(x.recon[k], 2)));
    o["air"] = json!(x.air);
    o["outlook"] = if x.active() { json!((outlook(x, mine) * 20.0).round() / 20.0) } else { Value::Null };
    o["advance_left"] = json!(if x.active() { (x.due + battle::REACH).saturating_sub(x.hour) } else { 0 });
    o["log"] = json!(x.log.iter().rev().take(30).filter(|l| v.omniscient || mine.is_some_and(|k| !l.1.contains("order_") || l.2.get("side").and_then(Value::as_u64) == Some(k as u64))).map(|(h, k, a)| { let mut a = a.clone(); if let Some(n) = a.get("unit").and_then(Value::as_u64) { a.insert("unit".into(), json!(names.get(&(n as u32)).cloned().unwrap_or_else(|| ctx.data.text(lang, "battle.unit").to_string()))); } if let Some(s) = a.get("side").and_then(Value::as_u64) { a.insert("side".into(), json!(cref(x.lead[s.min(1) as usize]))); } json!({"hour": h, "text": w.render(ctx.data, lang, k, &a)}) }).collect::<Vec<_>>());
    o
}

pub fn query(w: &World, ctx: &Ctx, b: &Book, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    let lang = &w.settings.lang;
    let who = |k: &str| p[k].as_str().and_then(|x| ctx.data.find_country(x)).or_else(|| p[k].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16)));
    let me = who("country").or(v.country);
    let id = |k: &str| p[k].as_u64().or_else(|| p[k].as_f64().map(|x| x as u64)).map(|x| x as u32);
    Some(match method {
        "overview" => {
            let Some(c) = me else { return Some(Err("choose a country".into())) };
            let co = w.country(c);
            let new = &w.late().country(c).forces;
            let f = &co.forces;
            let own = v.sees(c);
            let mut arms: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
            for u in &f.units { let e = arms.entry(u.arm.id()).or_default(); e.0 += 1.0; e.1 += u.men; }
            let list: Vec<Value> = arms.iter().enumerate().map(|(i, (k, (n, m)))| { let z = blur(w, v, c, i as u64); json!({"arm": k, "text": ctx.data.text(lang, &format!("arm.{k}")), "units": (n * z).round(), "men": round_to(m * z, known(w, v, c))}) }).collect();
            let sum: Gear = std::array::from_fn(|i| f.units.iter().map(|u| u.gear[i]).sum::<f64>());
            let need: Gear = std::array::from_fn(|i| f.units.iter().map(|u| u.need[i]).sum::<f64>());
            let z = blur(w, v, c, 40);
            let mut o = json!({"country": c, "estimated": !own, "certainty": r(known(w, v, c), 2), "units": (f.units.len() as f64 * z).round(), "personnel": round_to(co.military.personnel * z, known(w, v, c)), "mobilization": co.military.mobilization, "arms": list,
                "gear": GEAR.iter().enumerate().map(|(i, k)| { let y = blur(w, v, c, 50 + i as u64); json!({"id": k, "text": ctx.data.text(lang, &format!("gear.{k}")), "have": (sum[i] * y).round(), "need": if own { json!(need[i].round()) } else { Value::Null }, "stock": if own { json!(f.stock[i].round()) } else { Value::Null }, "shop": if own { json!(f.shop[i].round()) } else { Value::Null }, "monthly": if own { json!(r(new.delivered[i], 1)) } else { Value::Null }, "generation": if own { json!((f.units.iter().map(|u| u.year[i] * u.gear[i]).sum::<f64>() / sum[i].max(1e-9)).round()) } else { Value::Null }}) }).collect::<Vec<_>>()});
            if own {
                let m = &co.military;
                let size = f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0;
                let used = if fights(w, c).next().is_some() { f.units.iter().filter(|u| u.duty == Duty::Front).map(|u| 0.45 * u.men / 4000.0 * 0.5).sum::<f64>() } else { 0.0 };
                o["detail"] = json!({"strength": r(m.strength(), 1), "training": r(m.training, 2), "morale": r(m.morale, 2), "readiness": r(m.readiness, 2), "supplies": r(m.supplies, 2), "other": f.other.round(), "pool": f.pool.round(), "school": f.school.iter().map(|x| x.round()).collect::<Vec<_>>(), "reservists": f.reservists.round(), "wounded": f.wounded.round(), "called": new.called.round(), "dead": f.dead.round(),
                    "ammo": r(f.ammo / size.max(0.1), 2), "ammo_made": r(new.ammo_made / size.max(0.1), 3), "ammo_used": r(used / size.max(0.1), 3), "fuel": r(f.fuel, 2), "extra_cost": r(f.extra_cost, 1), "salary": r(upkeep::salary(co), 3), "budget_musd": r(upkeep::budget(co, ctx.data), 0), "need": crate::need::shown(co, ctx.data, lang), "staff": !f.staff_off, "projection": r(m.projection, 2),
                    "reserve": f.units.iter().filter(|u| u.duty == Duty::Reserve).count(), "front": f.units.iter().filter(|u| u.duty == Duty::Front).count(), "moving": f.units.iter().filter(|u| u.duty == Duty::Moving).count(), "garrison": f.units.iter().filter(|u| u.duty == Duty::Garrison).count(), "forming": f.units.iter().filter(|u| u.duty == Duty::Forming).count()});
            }
            o["puppets"] = json!(w.warfare.puppets.iter().filter(|p| p.master == c || p.country == c).map(|p| json!({"country": p.country, "master": p.master, "since": p.since})).collect::<Vec<_>>());
            Ok(o)
        }
        "forces" => {
            let Some(c) = me else { return Some(Err("choose a country".into())) };
            if !v.sees(c) { return Some(Err("we do not know the details of these forces".into())); }
            let co = w.country(c);
            let bench: Vec<Value> = staff::officers(w).remove(&c).unwrap_or_default().into_iter().filter(|x| !co.forces.corps.iter().any(|q| q.commander == Some(x.1))).take(12).map(|x| person(w, c, x.1)).collect();
            let corps: Vec<Value> = co.forces.corps.iter().map(|q| json!({"id": q.id, "name": w.render(ctx.data, lang, "unit.corps", &args! {"n" => q.id + 1}), "commander": q.commander.map(|p| person(w, c, p)), "since": q.since, "won": q.won, "lost": q.lost, "units": co.forces.units.iter().filter(|u| u.corps == q.id).map(|u| unit(w, ctx, b, co, u, false)).collect::<Vec<_>>()})).collect();
            Ok(json!({"corps": corps, "officers": bench, "staff": !co.forces.staff_off}))
        }
        "unit" => {
            let Some(u) = id("unit") else { return Some(Err("name a formation".into())) };
            let Some((c, x)) = w.countries.iter().find_map(|c| c.forces.units.iter().find(|x| x.id == u).map(|x| (c, x))) else { return Some(Err("there is no such formation".into())) };
            if v.sees(c.id) { Ok(unit(w, ctx, b, c, x, true)) } else { Err("we do not know the details of this formation".into()) }
        }
        "fronts" => Ok(json!(w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()).map(|(i, x)| json!({"war": i, "attackers": x.attackers, "defenders": x.defenders, "side": v.country.and_then(|c| side_of(x, c)), "score": r(x.score, 1), "sectors": w.warfare.sectors.iter().filter(|s| s.war == i as u32).map(|s| sector(w, ctx, b, s, v)).collect::<Vec<_>>(), "gains": w.warfare.gains.iter().filter(|(_, h)| h.war == i as u32).map(|(q, h)| json!({"region": q, "side": h.side, "share": r(h.share, 3)})).collect::<Vec<_>>()})).collect::<Vec<_>>())),
        "lines" => {
            let near = |q: &RegionId, by: CountryId| b.borders[q.i()].iter().map(|y| y.to).filter(|y| holder(w, *y) == by).collect::<Vec<_>>();
            Ok(json!(w.warfare.lines.iter().map(|(q, l)| json!({"region": q, "name": w.name(ctx.data, EntityRef::Region(*q), lang), "holder": holder(w, *q), "by": l.by, "share": r(l.share, 3), "since": l.since, "beside": near(q, l.by)})).collect::<Vec<_>>()))
        }
        "battles" => {
            let war = id("war");
            let mut l: Vec<&Battle> = w.warfare.battles.iter().filter(|x| war.is_none_or(|k| k == x.war) && who("country").is_none_or(|c| side_of(&w.wars[x.war as usize], c).is_some()) && (x.men[0] > 0.0 && x.men[1] > 0.0)).collect();
            l.sort_by_key(|x| (!x.active(), std::cmp::Reverse(x.id)));
            Ok(json!(l.into_iter().take(60).map(|x| brief(w, ctx, x, v)).collect::<Vec<_>>()))
        }
        "battle" => { let Some(k) = id("battle") else { return Some(Err("name a battle".into())) }; let Some(x) = w.warfare.battle(k) else { return Some(Err("unknown battle".into())) }; if !v.omniscient && v.country.and_then(|c| side_of(&w.wars[x.war as usize], c)).is_none() { Ok(brief(w, ctx, x, v)) } else { Ok(scene(w, ctx, x, v, id("since"))) } }
        "occupation" => {
            let own = |o: &Occupation| { let k = w.region_loc[o.region.i()].0; v.sees(o.by) || v.sees(k) };
            Ok(json!(w.warfare.occupations.iter().filter(|o| who("country").is_none_or(|c| o.by == c || w.region_loc[o.region.i()].0 == c)).map(|o| { let mut x = json!({"region": o.region, "name": w.name(ctx.data, EntityRef::Region(o.region), lang), "owner": w.region_loc[o.region.i()].0, "by": o.by, "since": o.since, "annexed": o.annexed, "policy": o.rule, "population": w.region(o.region).pop.total(), "damage": r(w.region(o.region).damage, 2)});
                if own(o) { for (k, y) in [("resistance", json!(r(o.resistance, 2))), ("collaboration", json!(r(o.collaboration, 2))), ("attacks", json!(r(o.attacks, 2)))] { x[k] = y; } }
                if v.sees(o.by) { x["garrison"] = json!(o.garrison.round()); x["wanted"] = json!(o.wanted.round()); x["why"] = json!(o.why.iter().map(|(k, y)| json!({"key": k, "text": ctx.data.text(lang, k), "value": y})).collect::<Vec<_>>()); }
                x }).collect::<Vec<_>>()))
        }
        _ => return None,
    })
}

pub fn calls(w: &World, me: CountryId) -> Vec<Call> {
    w.warfare.battles.iter().filter(|x| x.active()).filter_map(|x| {
        let k = (0..2).find(|k| x.lead[*k] == me)?;
        let foe = x.lead[1 - k];
        let attack = k == x.attacker as usize;
        let round = |m: f64| ((m / 500.0).round() * 500.0) as i64;
        let a = args! {"country" => EntityRef::Country(me), "foe" => EntityRef::Country(foe), "region" => EntityRef::Region(x.region), "men" => round(x.men[1 - k]), "ours" => round(x.men[k])};
        let staff = if x.plans[k].manual { Answer::new("staff", "reply.leave_staff", "military.battle_order", json!({"battle": x.id, "order": "auto"})) } else { Answer::quiet("staff", "reply.leave_staff") };
        let mut c = Call::new(format!("battle:{}", x.id), "battle", if attack { "call.battle_attack" } else { "call.battle_defend" }, a, w.date, w.date).from(x.commanders[k].map_or(EntityRef::Country(me), EntityRef::Person), x.commanders[k]).room("battle", json!({"battle": x.id})).reply(staff).lapses("lapse.battle");
        let hurt = args! {"ours" => round(x.losses[k]), "theirs" => round(x.losses[1 - k]), "region" => EntityRef::Region(x.region), "people" => w.region(x.region).pop.total().round()};
        c = c.now("call.why.battle", args! {"n" => w.date.months_since(x.started).max(0), "war" => w.wars[x.war as usize].attackers.first().map_or(json!(""), |a| json!(EntityRef::Country(*a)))}).stake(if attack { "call.stake.battle_attack" } else { "call.stake.battle_defend" }, hurt).see("military", json!({"tab": "military_battles"}));
        c.grave = true;
        Some(c)
    }).collect()
}

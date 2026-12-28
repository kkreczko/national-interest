use crate::{arsenal, book::*, nuclear, sea, strategic, view::{blur, known}};
use ni_core::prelude::*;
use std::collections::BTreeMap;

fn r(x: f64, d: i32) -> f64 { let k = 10f64.powi(d); (x * k).round() / k }
fn list<T>(v: &[T], id: impl Fn(&T) -> &'static str, n: impl Fn(&T) -> f64) -> Value { json!(v.iter().map(|x| (id(x).to_string(), json!(n(x)))).collect::<serde_json::Map<String, Value>>()) }

fn giants(c: &Country) -> Vec<Value> {
    let mut z: Vec<&Firm> = c.firms.iter().filter(|x| !x.bankrupt).collect();
    z.sort_by(|a, q| q.revenue_y.total_cmp(&a.revenue_y).then(a.id.cmp(&q.id)));
    z.into_iter().take(12).map(|x| json!({"id": EntityRef::Firm(x.id), "name": x.name, "industry": x.industry})).collect()
}
fn ruins(w: &World, c: CountryId) -> Vec<((RegionId, u16), f64)> {
    let mut m: BTreeMap<(RegionId, u16), f64> = BTreeMap::new();
    for q in w.warfare.wrecks.iter().filter(|q| w.region_loc[q.region.i()].0 == c) { *m.entry((q.region, q.industry.0)).or_default() += q.lost; }
    let mut z: Vec<_> = m.into_iter().collect();
    z.sort_by(|a, q| q.1.total_cmp(&a.1).then(a.0.cmp(&q.0)));
    z.truncate(20);
    z
}

pub fn query(w: &World, ctx: &Ctx, b: &Book, v: Viewer, method: &str, p: &Value) -> Option<Result<Value, String>> {
    let lang = &w.settings.lang;
    let text = |k: &str| ctx.data.text(lang, k).to_string();
    let name = |q: RegionId| w.name(ctx.data, EntityRef::Region(q), lang);
    let basin = |z: u16| { let d = ctx.data.network.basins.get(z.saturating_sub(w.network.regions) as usize); json!({"id": z.saturating_sub(w.network.regions), "name": d.map(|d| if lang == "pl" { d.name_pl.clone() } else { d.name_en.clone() })}) };
    let who = p["country"].as_str().and_then(|k| ctx.data.find_country(k)).or(p["country"].as_u64().filter(|i| (*i as usize) < w.countries.len()).map(|i| CountryId(i as u16))).or(v.country);
    let need = || who.ok_or("choose a country".to_string());
    let foes = |c: CountryId| -> Vec<(usize, CountryId)> { fights(w, c).flat_map(|(i, x)| members(x, 1 - side_of(x, c).unwrap_or(0)).iter().map(move |f| (i, *f)).collect::<Vec<_>>()).collect() };
    let result = match method {
        "air" => need().map(|c| {
            let co = w.country(c);
            let full = v.sees(c);
            let k = blur(w, v, c, 31);
            let eye = known(w, v, c);
            let sum: BTreeMap<&str, Value> = Craft::ALL.into_iter().map(|q| {
                let own = || co.forces.wings.iter().filter(move |x| x.craft == q);
                let n: f64 = own().map(|x| x.planes).sum();
                (q.id(), json!({"planes": if full { n.round() } else { (n * k / 5.0).round() * 5.0 }, "generation": if full || eye > 0.4 { json!((own().map(|x| x.year * x.planes).sum::<f64>() / n.max(1e-9)).round()) } else { Value::Null }, "lost": if full || eye > 0.5 { json!(own().map(|x| x.lost).sum::<f64>().round()) } else { Value::Null }}))
            }).collect();
            json!({
                "country": c, "estimated": !full, "intel": r(eye, 2), "total": sum,
                "wings": if full { json!(co.forces.wings.iter().map(|x| json!({"id": x.id, "name": w.render(ctx.data, lang, &format!("wing.{}", x.craft.id()), &args! {"n" => x.number}), "craft": x.craft, "planes": x.planes.round(), "full": x.full.round(), "generation": x.year.round(), "pilots": r(x.pilots, 2), "ready": r(x.ready, 2), "base": x.base, "base_name": name(x.base), "range": b.kit.roles[x.craft.i()].range, "task": x.task, "war": x.war, "manual": x.manual, "lost": r(x.lost, 1), "tasks": Sortie::ALL.iter().filter(|t| crate::orders::fits(x.craft, **t)).map(|t| t.id()).collect::<Vec<_>>()})).collect::<Vec<_>>()) } else { Value::Null },
                "air_defense": {"power": r(arsenal::sam(co) * k, 0), "launchers": if full { json!(co.forces.units.iter().map(|u| u.gear[4]).sum::<f64>().round()) } else { Value::Null }, "interceptors": if full { json!(co.forces.stores[4].round()) } else { Value::Null }, "stopped": r(co.forces.sky, 2)},
                "sectors": w.warfare.sectors.iter().filter(|s| side_of(&w.wars[s.war as usize], c).is_some()).map(|s| { let k = side_of(&w.wars[s.war as usize], c).unwrap_or(0); json!({"id": s.id, "war": s.war, "names": [name(s.ends[0]), name(s.ends[1])], "side": k, "sky": s.sky.map(|x| r(x, 2)), "support": s.air.map(|x| r(x, 2)), "eyes": r(s.eyes[k], 2)}) }).collect::<Vec<_>>(),
                "orders": if full { json!(co.forces.yard.iter().filter(|q| !q.naval).map(|q| json!({"kind": Craft::ALL[q.kind.min(7) as usize], "n": q.n, "due": q.due})).collect::<Vec<_>>()) } else { Value::Null },
                "stores": if full { list(&Store::ALL, |s| s.id(), |s| co.forces.stores[s.i()].round()) } else { Value::Null }, "made": if full { list(&Store::ALL, |s| s.id(), |s| r(w.late().country(c).forces.made[s.i()], 1)) } else { Value::Null },
            })
        }),
        "navy" => need().map(|c| {
            let co = w.country(c);
            let full = v.sees(c);
            let k = blur(w, v, c, 32);
            json!({
                "country": c, "estimated": !full, "projection": r(co.military.projection, 2), "lift": if full { json!((co.forces.lift.max(0.0) / 100.0).round() * 100.0) } else { Value::Null },
                "total": list(&Ship::ALL, |s| s.id(), |s| { let n: f64 = co.forces.fleets.iter().map(|f| f.ships[s.i()]).sum(); if full { n.round() } else { (n * k).round() } }),
                "fleets": if full { json!(co.forces.fleets.iter().map(|f| json!({"id": f.id, "name": w.render(ctx.data, lang, "fleet.name", &args! {"n" => f.number}), "ships": list(&Ship::ALL, |s| s.id(), |s| f.ships[s.i()].round()), "lost": list(&Ship::ALL, |s| s.id(), |s| r(f.lost[s.i()], 1)), "crew": r(f.crew, 2), "ready": r(f.ready, 2), "generation": f.year.round(), "port": f.port, "port_name": name(f.port), "sea": f.sea.map(basin), "mission": f.mission, "war": f.war, "manual": f.manual, "reach": sea::ways(w, b, c, f).into_iter().map(basin).collect::<Vec<_>>()})).collect::<Vec<_>>()) } else { Value::Null },
                "orders": if full { json!(co.forces.yard.iter().filter(|q| q.naval).map(|q| json!({"kind": Ship::ALL[q.kind.min(5) as usize], "n": q.n, "due": q.due})).collect::<Vec<_>>()) } else { Value::Null },
                "waters": w.warfare.waters.iter().filter(|q| side_of(&w.wars[q.war as usize], c).is_some()).map(|q| { let k = side_of(&w.wars[q.war as usize], c).unwrap_or(0); json!({"war": q.war, "sea": basin(q.sea), "control": r(q.control[k], 2), "enemy": r(q.control[1 - k], 2), "ours": r(q.power[k] + 0.5 * q.under[k] + q.air[k], 1), "theirs": r(q.power[1 - k] + 0.5 * q.under[1 - k] + q.air[1 - k], 0)}) }).collect::<Vec<_>>(),
                "blockades": w.warfare.sieges.iter().filter(|q| v.omniscient || q.country == c || q.by == c || q.level > 0.3).map(|q| json!({"war": q.war, "country": q.country, "by": q.by, "level": r(q.level, 2), "since": q.since})).collect::<Vec<_>>(),
                "straits": b.kit.straits.iter().map(|s| { let g = w.warfare.gates.iter().find(|g| g.id == s.id); json!({"id": s.id, "name": text(&format!("strait.{}", s.id)), "keys": s.keys, "ours": s.keys.contains(&c), "mode": g.map_or(Passage::Open, |g| g.mode), "by": g.map(|g| g.by), "since": g.map(|g| g.since)}) }).collect::<Vec<_>>(),
            })
        }),
        "strikes" => need().map(|c| {
            let co = w.country(c);
            let full = v.sees(c);
            let show = |q: &Campaign, ours: bool| json!({"id": q.id, "war": q.war, "by": q.by, "foe": q.foe, "target": q.target, "firm": q.firm.map(|f| w.name(ctx.data, EntityRef::Firm(f), lang)), "effort": if ours { json!(r(q.effort, 2)) } else { Value::Null }, "manual": q.manual, "since": q.since, "fired": q.fired.round(), "stopped": if q.fired > 0.0 { r(q.stopped / q.fired, 2) } else { 0.0 }, "planes": q.planes.round(), "damage": r(q.damage, 3), "total": r(q.total, 3), "civilian": (q.civilian / 10.0).round() * 10.0});
            json!({
                "ours": w.warfare.campaigns.iter().filter(|q| q.by == c).map(|q| show(q, full)).collect::<Vec<_>>(), "theirs": w.warfare.campaigns.iter().filter(|q| q.foe == c).map(|q| show(q, false)).collect::<Vec<_>>(),
                "foes": if full { json!(foes(c).into_iter().map(|(i, f)| { let y = strategic::volley(w, b, i, c, f, 1.0); let h = strategic::defend(w, b, f, &y); json!({"war": i, "country": f, "shots": list(&Store::ALL[..3], |s| s.id(), |s| y.shots[s.i()].round()), "planes": y.planes.round(), "stopped": if h.fired > 0.0 { r(h.stopped / h.fired, 2) } else { 0.0 }, "targets": Target::ALL.iter().map(|t| json!({"id": t.id(), "damage": r(strategic::share(w.country(f), *t, h.load), 3)})).collect::<Vec<_>>(), "firms": giants(w.country(f))}) }).collect::<Vec<_>>()) } else { Value::Null },
                "defense": {"shelter": r(co.forces.shelter, 2), "dispersed": co.forces.dispersed, "stopped": r(co.forces.sky, 2), "arms_damage": r(co.forces.ruin, 2), "shield": r(arsenal::shield(co), 2)},
                "wrecks": ruins(w, c).into_iter().map(|((q, i), n)| json!({"region": q, "region_name": name(q), "industry": i, "industry_name": w.name(ctx.data, EntityRef::Industry(c, IndustryId(i)), lang), "lost": r(n, 2)})).collect::<Vec<_>>(),
                "stores": if full { list(&Store::ALL, |s| s.id(), |s| co.forces.stores[s.i()].round()) } else { Value::Null }, "made": if full { list(&Store::ALL, |s| s.id(), |s| r(w.late().country(c).forces.made[s.i()], 1)) } else { Value::Null },
            })
        }),
        "nuclear" => need().map(|c| {
            let co = w.country(c);
            let arsenal = |x: CountryId| {
                let co = w.country(x);
                let a = &co.forces.arsenal;
                let full = v.sees(x);
                let eye = known(w, v, x);
                let n = co.military.nukes as f64;
                let sum: f64 = a.legs.iter().sum::<f64>().max(1e-9);
                let k = blur(w, v, x, 33);
                json!({
                    "country": x, "estimated": !full, "intel": r(eye, 2), "warheads": if full { n } else { (n * k / 5.0).round() * 5.0 }, "legs": if full || eye > 0.35 { json!({"land": (n * a.legs[0] / sum * k).round(), "sea": (n * a.legs[1] / sum * k).round(), "air": (n * a.legs[2] / sum * k).round(), "tactical": (n * a.legs[3] / sum * k).round()}) } else { Value::Null },
                    "boats": if full || eye > 0.3 { json!(a.boats) } else { Value::Null }, "doctrine": a.doctrine, "alert": if full || eye > 0.45 || a.alert >= 2 { json!(a.alert) } else { Value::Null }, "reliability": if full { json!(r(co.military.nuke_reliability, 2)) } else { Value::Null }, "tested": co.military.tested, "scares": if full { json!(a.scares) } else { Value::Null }, "shield": if full || eye > 0.5 { json!(r(arsenal::shield(co), 2)) } else { Value::Null },
                    "warning": if full { json!(r(nuclear::quality(co), 2)) } else { Value::Null },
                })
            };
            let own = v.sees(c);
            json!({
                "country": c, "ours": if co.military.nukes > 0 { arsenal(c) } else { Value::Null },
                "program": if own && co.military.nukes == 0 { json!({"progress": r(co.military.nuke_program, 2), "material": r(co.forces.arsenal.material, 2), "design": nuclear::designed(co), "obstacle": nuclear::obstacle(co)}) } else { Value::Null },
                "powers": w.countries.iter().filter(|x| x.id != c && x.military.nukes > 0).map(|x| { let mut o = arsenal(x.id); if own { let (a, d) = (nuclear::survival(w, x.id, c), nuclear::survival(w, c, x.id)); let k = blur(w, v, x.id, 33); o["their_answer"] = json!((a.delivered * k).round()); o["our_answer"] = json!((d.delivered * k).round()); o["fear"] = json!(r(nuclear::fear(w, c, x.id), 2)); } o["threat"] = json!(r(w.diplomacy.threat(c, x.id), 2)); o }).collect::<Vec<_>>(),
                "ladders": w.late().warfare.ladders.iter().filter(|l| v.omniscient || l.who == c || l.foe == c || l.rung > Rung::Calm).map(|l| json!({"war": l.war, "who": l.who, "foe": l.foe, "rung": l.rung, "step": l.rung.i(), "since": l.since, "used": l.used, "steps": l.steps, "want": if v.sees(l.who) { json!(l.want) } else { Value::Null }, "pressure": if v.sees(l.who) { json!(r(l.pressure, 2)) } else { Value::Null }, "why": if v.sees(l.who) { json!(l.why.iter().map(|(k, x)| json!({"key": k, "text": text(k), "value": r(*x, 2)})).collect::<Vec<_>>()) } else { Value::Null }})).collect::<Vec<_>>(),
                "rungs": Rung::ALL.iter().map(|q| json!({"id": q.id(), "name": text(&format!("rung.{}", q.id()))})).collect::<Vec<_>>(),
                "fallout": w.warfare.dust.iter().map(|(q, d)| json!({"region": q, "name": name(*q), "level": r(d.level, 2), "since": d.since, "by": d.by})).collect::<Vec<_>>(), "cooling": r(w.warfare.chill, 2),
            })
        }),
        _ => return None,
    };
    Some(result)
}

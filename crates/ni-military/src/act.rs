use crate::{battle, book::*, occupy, sea, staff, upkeep};
use ni_core::prelude::*;

pub const ORDERS: [&str; 7] = ["axis", "line", "reserve", "artillery", "air", "retreat", "auto"];
pub fn choice(v: &[&str]) -> ParamKind { ParamKind::Choice { options: v.iter().map(|x| x.to_string()).collect() } }
pub fn num(min: f64, max: f64, unit: &str) -> ParamKind { ParamKind::Number { min, max, unit: unit.into() } }

pub fn list() -> Vec<ActionDef> {
    let arms: Vec<&str> = Arm::ALL.iter().map(|a| a.id()).collect();
    let postures: Vec<&str> = Posture::ALL.iter().map(|a| a.id()).chain(["staff"]).collect();
    let grips: Vec<&str> = Grip::ALL.iter().map(|a| a.id()).collect();
    let id = || num(0.0, 4.3e9, "id");
    let d = |k: &str, p| action(&format!("military.{k}"), "defense", false, p);
    vec![
        d("sector", vec![param("sector", id()), param("posture", choice(&postures))]),
        d("deploy", vec![param("corps", id()), optional("sector", id()), optional("region", ParamKind::Region)]),
        d("move", vec![param("unit", id()), optional("sector", id()), optional("region", ParamKind::Region)]),
        d("staff", vec![param("on", ParamKind::Bool)]),
        d("fortify", vec![param("region", ParamKind::Region), param("share", num(0.0001, 0.005, "gdp"))]),
        d("landing", vec![param("region", ParamKind::Region)]),
        d("battle_order", vec![param("battle", id()), param("order", choice(&ORDERS)), optional("x", num(0.0, 60.0, "km")), optional("y", num(0.0, 56.0, "km")), optional("units", ParamKind::Text)]),
        d("battle_advance", vec![param("battle", id()), param("hours", num(4.0, 1000.0, "hours"))]),
        d("raise", vec![param("arm", choice(&arms)), optional("region", ParamKind::Region)]),
        d("disband", vec![param("unit", id())]),
        d("commander", vec![param("corps", id()), param("person", ParamKind::Entity { kinds: vec!["person".into()] })]),
        d("occupation", vec![param("region", ParamKind::Region), param("policy", choice(&grips))]),
        d("annex", vec![param("region", ParamKind::Region)]),
        d("release", vec![param("region", ParamKind::Region)]),
        d("free_puppet", vec![param("country", ParamKind::Country)]),
    ]
}

pub fn region(w: &World, ctx: &Ctx, cmd: &Command) -> Result<RegionId, String> {
    let r = match cmd.entity("region") { Ok(EntityRef::Region(r)) => r, _ => ctx.data.find_region(cmd.str("region")?).ok_or("unknown region")? };
    if r.i() < w.region_loc.len() { Ok(r) } else { Err("unknown region".into()) }
}
fn sector(w: &World, cmd: &Command) -> Result<(u32, usize), String> {
    let id = cmd.num("sector")? as u32;
    let s = w.warfare.sector(id).ok_or("this sector of the front no longer exists")?;
    let k = side_of(&w.wars[s.war as usize], cmd.actor).ok_or("this is not our sector of the front")?;
    Ok((id, k))
}
fn leads(w: &World, war: usize, k: usize, c: CountryId) -> bool { members(&w.wars[war], k)[0] == c }
fn fight(w: &World, cmd: &Command) -> Result<(usize, usize), String> {
    let id = cmd.num("battle")? as u32;
    let i = w.warfare.battles.iter().position(|b| b.id == id).ok_or("unknown battle")?;
    let b = &w.warfare.battles[i];
    if !b.active() { return Err("this battle is already decided".into()); }
    let k = side_of(&w.wars[b.war as usize], cmd.actor).ok_or("we are not taking part in this battle")?;
    if b.lead[k] != cmd.actor && !leads(w, b.war as usize, k, cmd.actor) { return Err("an ally commands this battle".into()); }
    Ok((i, k))
}
fn place(w: &World, ctx: &Ctx, cmd: &Command) -> Result<Place, String> {
    if cmd.params.get("sector").is_some_and(|v| !v.is_null()) { let (id, k) = sector(w, cmd)?; return Ok(Place::Sector(id, w.warfare.sector(id).map_or(RegionId(0), |s| s.ends[k]))); }
    let r = region(w, ctx, cmd)?;
    let h = holder(w, r);
    if h != cmd.actor && !w.diplomacy.treaty(h, cmd.actor, TreatyKind::Alliance) && !w.diplomacy.treaty(h, cmd.actor, TreatyKind::BasingRights) && !fights(w, cmd.actor).any(|(_, x)| side_of(x, h).is_some() && side_of(x, h) == side_of(x, cmd.actor)) { return Err("we cannot deploy troops there: it takes our own territory, an alliance or basing rights".into()); }
    Ok(Place::Region(r))
}
enum Place { Sector(u32, RegionId), Region(RegionId) }
fn unit(c: &Country, cmd: &Command) -> Result<usize, String> { let id = cmd.num("unit")? as u32; c.forces.units.iter().position(|u| u.id == id).ok_or("there is no such formation".into()) }
fn corps(c: &Country, cmd: &Command) -> Result<u16, String> { let id = cmd.num("corps")?; c.forces.corps.iter().map(|q| q.id).find(|q| *q as f64 == id).ok_or("there is no such corps".into()) }
fn price(c: &Country, b: &Book, arm: Arm) -> f64 {
    let full = c.forces.units.iter().find(|u| u.arm == arm).map_or(b.arms[arm.i()].men, |u| u.full);
    ((full * 0.012 + 20.0) * c.econ.m.fx).min(0.004 * c.econ.m.gdp)
}
fn occupied(w: &World, ctx: &Ctx, cmd: &Command) -> Result<usize, String> {
    let r = region(w, ctx, cmd)?;
    w.warfare.occupations.iter().position(|o| o.region == r && o.by == cmd.actor).ok_or("we are not occupying this region".into())
}

pub fn preview(w: &World, ctx: &Ctx, b: &Book, cmd: &Command) -> Result<Preview, String> {
    let c = w.country(cmd.actor);
    let mut p = Preview::default();
    let mut cost = |capital: f64, money: f64| p.cost = Cost { capital, money, covert: 0.0 };
    match cmd.action.trim_start_matches("military.") {
        "sector" => {
            let (id, k) = sector(w, cmd)?;
            let s = w.warfare.sector(id).ok_or("this sector does not exist")?;
            if !leads(w, s.war as usize, k, cmd.actor) && s.men[k] < 1.0 { return Err("an ally commands this sector".into()); }
            let x = cmd.str("posture")?;
            if x != "staff" && !Posture::ALL.iter().any(|p| p.id() == x) { return Err("unknown posture".into()); }
            cost(match x { "attack" => 3.0, "withdraw" => 2.0, _ => 0.5 }, 0.0);
            let v = battle::forecast(w, b, s, k);
            if matches!(x, "attack" | "limited") {
                p.success = Some(battle::odds(&v));
                if s.men[k] < 1.0 { return Err("we have no troops in this sector".into()); }
                if s.supply[k] < 0.35 { p.warnings.push("warn.low_supply".into()); }
                if s.recon[k] < 0.3 { p.warnings.push("warn.poor_recon".into()); }
            }
            p.effects = v.into_iter().map(|(k, x)| (k.to_string(), (x * 100.0).round() / 100.0)).collect();
        }
        "deploy" => {
            let q = corps(c, cmd)?;
            place(w, ctx, cmd)?;
            if c.forces.units.iter().any(|u| u.corps == q && u.battle.is_some()) { p.warnings.push("warn.in_battle".into()); }
            cost(1.0, 0.0);
        }
        "move" => { let i = unit(c, cmd)?; place(w, ctx, cmd)?; if c.forces.units[i].battle.is_some() { return Err("this formation is in combat".into()); } if c.forces.units[i].duty == Duty::Forming { return Err("this formation is still being raised".into()); } cost(0.3, 0.0); }
        "staff" => { if cmd.flag("on") != c.forces.staff_off { return Err("this state is already in force".into()); } if !cmd.flag("on") { p.warnings.push("warn.staff_off".into()); } }
        "fortify" => {
            let r = region(w, ctx, cmd)?;
            if holder(w, r) != cmd.actor { return Err("we can only fortify ground we control".into()); }
            let money = cmd.num("share")?.clamp(0.0001, 0.005) * c.econ.m.gdp;
            p.effects.insert("works".into(), works(w, c, r, money));
            cost(2.0, money);
        }
        "landing" => {
            let r = region(w, ctx, cmd)?;
            let (i, k) = shore(w, cmd.actor, r)?;
            let x = sea::crossing(w, b, i, k, r);
            if x.wave < 1000.0 { return Err("we have no landing ships or aircraft able to carry a landing force".into()); }
            p.success = Some(x.odds);
            for (key, v) in [("control", x.control), ("sky", x.sky), ("wave", x.wave.round()), ("guard", x.guard.round())] { p.effects.insert(key.into(), (v * 100.0).round() / 100.0); }
            if x.control < 0.5 { p.warnings.push("warn.no_sea_control".into()); }
            if x.sky < 0.4 { p.warnings.push("warn.no_air_cover".into()); }
            p.warnings.push("warn.landing".into());
            cost(10.0, 0.0005 * c.econ.m.gdp);
        }
        "battle_order" => {
            let (i, k) = fight(w, cmd)?;
            let o = cmd.str("order")?;
            if !ORDERS.contains(&o) { return Err("unknown order".into()); }
            let x = &w.warfare.battles[i];
            if matches!(o, "axis" | "reserve" | "artillery") && cmd.num("x").is_err() { return Err("give the point on the battlefield (x)".into()); }
            if matches!(o, "line" | "artillery") && cmd.num("y").is_err() { return Err("give the depth on the battlefield (y)".into()); }
            if o == "air" && x.air[k] <= 0.0 { p.warnings.push("warn.no_air".into()); }
            let some = group(x, k, cmd)?;
            cost(match &some { None if o == "retreat" => 1.0, None => 0.2, Some(_) => 0.05 }, 0.0);
        }
        "battle_advance" => { let (i, _) = fight(w, cmd)?; let x = &w.warfare.battles[i]; if x.hour >= x.due + battle::REACH { return Err("no more can be played this turn: the battle will resume next turn with the troops where they are".into()); } }
        "raise" => {
            let arm = Arm::parse(cmd.str("arm")?).ok_or("unknown type of troops")?;
            if c.forces.units.len() >= 160 { return Err("we already have too many formations".into()); }
            if c.forces.pool + c.forces.reservists < 800.0 { return Err("not enough men: mobilise or conscript first".into()); }
            cost(3.0, price(c, b, arm));
            p.effects.insert("men".into(), b.arms[arm.i()].men);
            if c.forces.pool < b.arms[arm.i()].men * 0.5 { p.warnings.push("warn.few_recruits".into()); }
        }
        "disband" => { let i = unit(c, cmd)?; if c.forces.units[i].battle.is_some() { return Err("this formation is in combat".into()); } cost(2.0, 0.0); }
        "commander" => {
            corps(c, cmd)?;
            let x = w.person(cmd.person(w, "person")?);
            if x.country != cmd.actor || !x.active() || !x.roles.contains(&Role::Officer) { return Err("this is not one of our serving officers".into()); }
            if x.office == Some(Office::ArmyChief) { return Err("the chief of staff does not command a corps".into()); }
            let q = corps(c, cmd)?;
            if let Some(o) = c.forces.corps.iter().find(|k| k.id == q).and_then(|k| k.commander) { p.losers.push((EntityRef::Person(o), -0.4, "why.demoted".into())); }
            p.winners.push((EntityRef::Person(x.id), 0.3, "why.promoted".into()));
            cost(2.0, 0.0);
        }
        "occupation" => {
            let i = occupied(w, ctx, cmd)?;
            let g = grip(cmd)?;
            let mut o = w.warfare.occupations[i].clone();
            if o.rule == g { return Err("this policy is already in force".into()); }
            o.rule = g;
            for (k, x) in occupy::causes(w, &o) { p.effects.insert(k.into(), (x * 100.0).round() / 100.0); }
            if g == Grip::Harsh { p.warnings.push("warn.harsh_rule".into()); }
            cost(3.0, 0.0);
        }
        "annex" => {
            let i = occupied(w, ctx, cmd)?;
            if w.warfare.occupations[i].annexed.is_some() { return Err("this region has already been declared ours".into()); }
            p.warnings.push("warn.annexation".into());
            cost(12.0, 0.0);
        }
        "release" => { let i = occupied(w, ctx, cmd)?; if w.warfare.sectors.iter().any(|s| s.battle.is_some() && s.ends.contains(&w.warfare.occupations[i].region)) { return Err("a battle is under way in this region".into()); } cost(5.0, 0.0); }
        "free_puppet" => { let t = cmd.country(ctx.data, "country")?; if !w.warfare.puppets.iter().any(|p| p.country == t && p.master == cmd.actor) { return Err("this country is not our dependency".into()); } cost(6.0, 0.0); }
        a => return Err(format!("unknown action {a}")),
    }
    Ok(p)
}
fn grip(cmd: &Command) -> Result<Grip, String> { let g = cmd.str("policy")?; Grip::ALL.into_iter().find(|x| x.id() == g).ok_or("unknown occupation policy".into()) }
fn works(w: &World, c: &Country, r: RegionId, money: f64) -> f64 { let usd = money / c.econ.m.fx.max(1e-9); let now = w.warfare.works.get(&r).copied().unwrap_or(0.0); (now + (1.0 - now) * (1.0 - (-usd / (0.02 * w.region(r).area.clamp(4000.0, 60_000.0))).exp()) * 0.8).min(0.95) }
pub fn shore(w: &World, me: CountryId, r: RegionId) -> Result<(usize, usize), String> {
    let h = holder(w, r);
    let (i, x) = fights(w, me).find(|(_, x)| side_of(x, h).is_some() && side_of(x, h) != side_of(x, me)).ok_or("this region is not held by a country we are fighting")?;
    if !w.region(r).coastal { return Err("this region has no coast".into()); }
    if !members(x, side_of(x, me).unwrap_or(0)).iter().any(|c| w.country(*c).regions.iter().any(|q| q.coastal && q.occupied_by.is_none())) { return Err("we have no port a landing force could sail from".into()); }
    Ok((i, side_of(x, me).unwrap_or(0)))
}
pub fn spend(c: &mut Country, amount: f64) -> f64 {
    if amount <= 0.0 || !amount.is_finite() { return 0.0; }
    let cap = c.regions.iter().position(|r| r.id == c.capital).unwrap_or(0);
    let gov = c.econ.gov;
    c.regions[cap].econ.small_acc.map_or(0.0, |a| c.econ.ledger.pay(gov, a, amount, Flow::MilitarySpend))
}
fn put(w: &mut World, me: CountryId, ids: &[usize], to: &Place, manual: bool) {
    let (r, sector) = match to { Place::Sector(s, r) => (*r, Some(*s)), Place::Region(r) => (*r, None) };
    let far: Vec<f64> = ids.iter().map(|i| apart(w, w.country(me).forces.units[*i].region, r)).collect();
    let f = &mut w.country_mut(me).forces;
    for (i, d) in ids.iter().zip(far) {
        let u = &mut f.units[*i];
        u.manual = manual;
        let t = staff::travel(d, false);
        match sector {
            Some(s) => staff::send(u, s, r, t),
            None => { u.sector = None; u.dug = 0.0; if t < 0.6 { u.region = r; u.duty = Duty::Reserve; u.goal = None; } else { u.duty = Duty::Moving; u.goal = Some(r); u.travel = t; } }
        }
    }
}

pub fn apply(w: &mut World, ctx: &Ctx, b: &Book, cmd: &Command) -> Result<Outcome, String> {
    let me = cmd.actor;
    let cost = preview(w, ctx, b, cmd)?.cost;
    let what = cmd.action.trim_start_matches("military.").to_string();
    let quiet = matches!(what.as_str(), "battle_order" | "battle_advance" | "move" | "deploy" | "staff" | "sector");
    let cause = w.cause(Some(me), &format!("cause.military.{what}"), args! {"country" => cref(me)}, quiet);
    let mut out = Outcome::ok(&format!("result.military.{what}"), cause);
    match what.as_str() {
        "sector" => {
            let (id, k) = sector(w, cmd)?;
            let x = cmd.str("posture")?;
            let p = Posture::ALL.into_iter().find(|p| p.id() == x);
            if let Some(s) = w.warfare.sectors.iter_mut().find(|s| s.id == id) { s.manual[k] = p.is_some(); if let Some(p) = p { s.posture[k] = p; } }
        }
        "deploy" => { let q = corps(w.country(me), cmd)?; let to = place(w, ctx, cmd)?; let v: Vec<usize> = w.country(me).forces.units.iter().enumerate().filter(|(_, u)| u.corps == q && u.battle.is_none() && u.duty != Duty::Forming).map(|x| x.0).collect(); out.data = json!({"units": v.len()}); put(w, me, &v, &to, true); }
        "move" => { let i = unit(w.country(me), cmd)?; let to = place(w, ctx, cmd)?; put(w, me, &[i], &to, true); }
        "staff" => { let on = cmd.flag("on"); let f = &mut w.country_mut(me).forces; f.staff_off = !on; if on { for u in &mut f.units { u.manual = false; } for i in 0..w.warfare.sectors.len() { let x = &w.wars[w.warfare.sectors[i].war as usize]; if let Some(k) = side_of(x, me).filter(|k| members(x, *k)[0] == me) { w.warfare.sectors[i].manual[k] = false; } } } }
        "fortify" => { let r = region(w, ctx, cmd)?; let paid = spend(w.country_mut(me), cost.money); let v = works(w, w.country(me), r, paid); w.warfare.works.insert(r, v); w.emit(Event::new("military.fortified", 28.0).country(me).region(r).cause(cause).args(args! {"country" => cref(me), "region" => EntityRef::Region(r), "level" => (v * 100.0).round()})); }
        "landing" => {
            let r = region(w, ctx, cmd)?;
            let (i, k) = shore(w, me, r)?;
            spend(w.country_mut(me), cost.money);
            let ok = sea::assault(w, ctx, b, i, k, r, cause);
            if ok { if let Some(s) = w.warfare.sectors.last_mut() { s.manual[k] = true; } }
            out.data = json!({"accepted": ok});
        }
        "battle_order" => { let (i, k) = fight(w, cmd)?; order(&mut w.warfare.battles[i], k, cmd)?; }
        "battle_advance" => {
            let (i, _) = fight(w, cmd)?;
            let x = &w.warfare.battles[i];
            let left = (x.due + battle::REACH).saturating_sub(x.hour).min(cmd.num("hours")?.max(4.0) as u32);
            let id = x.id;
            w.warfare.battles[i].idle = 0;
            battle::push(w, b, i, left);
            out.data = json!({"battle": id, "hour": w.warfare.battle(id).map(|x| x.hour), "finished": w.warfare.battle(id).is_none_or(|x| !x.active())});
        }
        "raise" => {
            let arm = Arm::parse(cmd.str("arm")?).ok_or("unknown type of troops")?;
            let home = region(w, ctx, cmd).ok().filter(|r| holder(w, *r) == me).unwrap_or(w.country(me).capital);
            let year = w.date.year();
            let c = w.country_mut(me);
            spend(c, cost.money);
            if c.forces.pool < b.arms[arm.i()].men { let q = (b.arms[arm.i()].men - c.forces.pool).min(c.forces.reservists * 0.05); c.forces.reservists -= q; c.forces.pool += q; }
            let id = upkeep::raise_new(c, b, arm, home, false, year);
            out.data = json!({"unit": id});
        }
        "disband" => { let i = unit(w.country(me), cmd)?; let f = &mut w.country_mut(me).forces; let u = f.units.remove(i); f.reservists += u.men; for g in 0..8 { upkeep::store(f, g, u.gear[g], u.year[g]); } }
        "commander" => {
            let (q, p) = (corps(w.country(me), cmd)?, cmd.person(w, "person")?);
            let today = w.date;
            let f = &mut w.country_mut(me).forces;
            for k in &mut f.corps { if k.commander == Some(p) { k.commander = None; } }
            let old = f.corps.iter_mut().find(|k| k.id == q).and_then(|k| { k.since = Some(today); (k.won, k.lost) = (0, 0); k.commander.replace(p) });
            for (x, d) in old.into_iter().map(|x| (x, -0.3)).chain([(p, 0.18)]) {
                let y = w.person_mut(x);
                let o = y.opinion.entry(cref(me)).or_insert(0.0);
                *o = (*o + d).clamp(-1.0, 1.0);
                y.influence = (y.influence + d * 0.25).clamp(0.02, 1.0);
                let mut m = Memory::new(today, cref(me), d, if d > 0.0 { "memory.military.promoted" } else { "memory.military.demoted" });
                m.cause = Some(cause);
                y.memories.push(m);
            }
            w.emit(Event::new("military.commander", 34.0).country(me).entity(EntityRef::Person(p)).cause(cause).args(args! {"country" => cref(me), "who" => EntityRef::Person(p), "corps" => q + 1}));
        }
        "occupation" => {
            let i = occupied(w, ctx, cmd)?;
            let g = grip(cmd)?;
            let o = &mut w.warfare.occupations[i];
            o.rule = g;
            o.chosen = true;
            let r = o.region;
            let owner = w.region_loc[r.i()].0;
            w.emit(Event::new("military.occupation_policy", 40.0).country(me).country(owner).region(r).cause(cause).args(args! {"by" => cref(me), "region" => EntityRef::Region(r), "policy" => format!("#grip.{}", g.id())}));
        }
        "annex" => {
            let i = occupied(w, ctx, cmd)?;
            let (r, today) = (w.warfare.occupations[i].region, w.date);
            w.warfare.occupations[i].annexed = Some(today);
            let owner = w.region_loc[r.i()].0;
            for x in w.country_ids().collect::<Vec<_>>() { if x != me { let warm = w.diplomacy.score(x, me); w.diplomacy.add_score(x, me, if x == owner { -25.0 } else if warm > 55.0 { -1.0 } else { -5.0 }); } }
            w.emit(Event::new("military.annexed", 82.0).country(me).country(owner).region(r).cause(cause).args(args! {"by" => cref(me), "region" => EntityRef::Region(r), "country" => cref(owner)}));
        }
        "release" => {
            let i = occupied(w, ctx, cmd)?;
            let o = w.warfare.occupations.remove(i);
            let owner = w.region_loc[o.region.i()].0;
            w.region_mut(o.region).occupied_by = None;
            w.warfare.gains.remove(&o.region);
            w.diplomacy.add_score(me, owner, 12.0);
            w.emit(Event::new("military.released", 64.0).country(me).country(owner).region(o.region).cause(cause).args(args! {"by" => cref(me), "region" => EntityRef::Region(o.region), "country" => cref(owner)}));
        }
        _ => {
            let t = cmd.country(ctx.data, "country")?;
            w.warfare.puppets.retain(|p| !(p.country == t && p.master == me));
            w.diplomacy.add_score(me, t, 20.0);
            w.emit(Event::new("military.puppet_freed", 66.0).country(me).country(t).cause(cause).args(args! {"by" => cref(me), "country" => cref(t)}));
        }
    }
    Ok(out)
}

fn order(b: &mut Battle, k: usize, cmd: &Command) -> Result<(), String> {
    let (x, y) = (cmd.num("x").ok().map(|x| x.clamp(0.0, b.width)), cmd.num("y").ok().map(|y| y.clamp(2.0, b.depth - 2.0)));
    let attacker = b.attacker as usize == k;
    let hour = b.hour;
    let kind = cmd.str("order")?.to_string();
    b.idle = 0;
    let some = group(b, k, cmd)?;
    let (width, limited) = (b.width, b.limited);
    let mut plan = b.plans[k];
    if let Some(ids) = &some {
        if kind == "auto" { for i in ids { b.pieces[*i].own = None; } }
        else {
            let breadth = (ids.len() as f64 * 1.3).clamp(2.0, width * 0.42);
            for i in ids {
                let mut p = b.pieces[*i].own.unwrap_or(plan);
                command(&mut p, &kind, x, y, attacker, breadth)?;
                p.commit = true;
                if kind == "reserve" { p.axis = p.reserve_x; p.breadth = breadth; }
                b.pieces[*i].own = Some(p);
                if b.pieces[*i].task == Task::Fallback && kind != "retreat" && b.pieces[*i].org >= 0.26 { b.pieces[*i].task = Task::Hold; }
            }
        }
        b.log.push((hour, format!("battle.log.order_group_{kind}"), args! {"side" => k, "n" => ids.len()}));
        return Ok(());
    }
    command(&mut plan, &kind, x, y, attacker, width * if limited { 0.3 } else { 0.42 })?;
    b.plans[k] = plan;
    if matches!(kind.as_str(), "auto" | "retreat") { for p in b.pieces.iter_mut().filter(|p| p.side as usize == k) { p.own = None; } }
    b.log.push((hour, format!("battle.log.order_{kind}"), args! {"side" => k}));
    Ok(())
}
fn group(b: &Battle, k: usize, cmd: &Command) -> Result<Option<Vec<usize>>, String> {
    let ids: Vec<usize> = match cmd.params.get("units") {
        None | Some(Value::Null) => return Ok(None),
        Some(Value::Array(v)) => v.iter().filter_map(|x| x.as_f64()).map(|x| x as usize).collect(),
        Some(v) => v.as_str().unwrap_or("").split([',', ' ']).filter_map(|x| x.trim().parse().ok()).collect(),
    };
    let mut ids: Vec<usize> = ids.into_iter().filter(|i| b.pieces.get(*i).is_some_and(|p| p.side as usize == k && p.fate == Fate::Fighting)).collect();
    ids.sort();
    ids.dedup();
    if ids.is_empty() { Err("none of the selected units can carry out the order any more".into()) } else { Ok(Some(ids)) }
}
fn command(p: &mut Plan, kind: &str, x: Option<f64>, y: Option<f64>, attacker: bool, breadth: f64) -> Result<(), String> {
    p.manual = kind != "auto";
    match kind {
        "axis" => { p.intent = Intent::Assault; p.axis = x.ok_or("podaj x")?; p.breadth = breadth; }
        "line" => { if p.intent == Intent::Assault && attacker { p.intent = Intent::Defend; } p.line = y.ok_or("podaj y")?; if p.intent == Intent::Retreat { p.intent = Intent::Defend; } }
        "reserve" => { p.commit = true; p.reserve_x = x.ok_or("podaj x")?; }
        "artillery" => p.fire = Some([x.ok_or("podaj x")?, y.ok_or("podaj y")?]),
        "air" => { p.air = true; if let (Some(x), Some(y)) = (x, y) { p.fire = Some([x, y]); } }
        "retreat" => p.intent = Intent::Retreat,
        _ => { p.intent = if attacker { Intent::Assault } else { Intent::Defend }; }
    }
    Ok(())
}

pub fn candidates(w: &World, ctx: &Ctx, me: CountryId) -> Vec<Candidate> {
    let c = w.country(me);
    let mut out = vec![];
    let mut add = |action: &str, params: Value, key: &str, a: Args, v: &[(&str, f64)]| out.push(Candidate { action: format!("military.{action}"), params, key: format!("option.military.{key}"), args: a, value: v.iter().map(|(k, x)| (k.to_string(), *x)).collect() });
    let name = |r: RegionId| ctx.data.regions[r.i()].id.clone();
    let free = c.politics.regime.democratic();
    for o in w.warfare.occupations.iter().filter(|o| o.by == me) {
        let tag = args! {"region" => EntityRef::Region(o.region)};
        let best = if free { Grip::Mild } else if o.resistance > 0.5 && o.garrison < 0.6 * o.wanted { Grip::Harsh } else { Grip::Firm };
        if best != o.rule && !o.chosen { add("occupation", json!({"region": name(o.region), "policy": best.id()}), &format!("grip_{}", best.id()), tag.clone(), &[("security", 0.35), ("stability", 0.1)]); }
        let owner = w.region_loc[o.region.i()].0;
        let goal = w.wars.iter().any(|x| x.goal == "regions" && x.attackers.first() == Some(&me) && x.defenders.first() == Some(&owner));
        if !free && goal && o.annexed.is_none() && w.date.months_since(o.since) > 8 && w.country(w.owner(o.region)).capital != o.region { add("annex", json!({"region": name(o.region)}), "annex", tag, &[("power", 0.45), ("prestige", 0.25), ("security", -0.1)]); }
    }
    let weak = w.warfare.sectors.iter().filter_map(|s| { let k = side_of(&w.wars[s.war as usize], me)?; let r = s.ends[k]; (holder(w, r) == me && s.power[1 - k] > s.power[k] && w.warfare.works.get(&r).copied().unwrap_or(0.0) < 0.45).then_some((s.power[1 - k] - s.power[k], r)) }).max_by(|a, z| a.0.total_cmp(&z.0));
    if let Some((_, r)) = weak { add("fortify", json!({"region": name(r), "share": 0.0008}), "fortify", args! {"region" => EntityRef::Region(r)}, &[("security", 0.45)]); }
    out
}

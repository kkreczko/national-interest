use crate::{book::*, field, front};
use ni_core::prelude::*;

pub fn commander(w: &World, units: &[(CountryId, usize)], lead: CountryId) -> (Option<PersonId>, f64) {
    let mut count = std::collections::BTreeMap::<u16, usize>::new();
    for (c, i) in units { if *c == lead { *count.entry(w.country(*c).forces.units[*i].corps).or_default() += 1; } }
    let own = units.iter().filter(|(c, _)| *c == lead).find_map(|(c, i)| w.country(*c).forces.units[*i].commander);
    let who = count.iter().max_by_key(|x| (*x.1, std::cmp::Reverse(*x.0))).and_then(|x| w.country(lead).forces.corps.iter().find(|q| q.id == *x.0)).and_then(|q| q.commander).or(own);
    let Some(p) = who.and_then(|p| w.people.get(p.i())).filter(|p| p.active()) else { return (None, 1.0) };
    let t = &p.traits;
    let will = p.opinion_of(cref(lead)).min(0.0) * 0.25;
    (Some(p.id), (0.8 + 0.22 * p.ability(Office::ArmyChief) + 0.1 * t.cunning + 0.08 * t.courage + will).clamp(0.6, 1.25))
}

pub fn forecast(w: &World, b: &Book, s: &Sector, side: usize) -> Vec<(&'static str, f64)> {
    let r = front::field(w, s, side);
    let g = b.ground[r.i()];
    let fort = w.warfare.works.get(&r).copied().unwrap_or(0.0);
    let wet = sky(w, r);
    let (mud, snow) = weather(&wet);
    let river = if r == s.ends[1 - side] { (0.7 * s.river + 0.3 * g.river).min(1.0) } else { g.river * 0.6 };
    vec![
        ("why.battle.power", (s.power[side].max(1e-3) / s.power[1 - side].max(1e-3)).ln().clamp(-2.5, 2.5)),
        ("why.battle.terrain", -(0.45 * g.hills + 0.25 * g.forest + 0.6 * g.town)),
        ("why.battle.river", -0.35 * river - if front::beach(w, s) { 0.5 } else { 0.0 }),
        ("why.battle.works", -0.5 * fort),
        ("why.battle.supply", (s.supply[side] - s.supply[1 - side]) * 0.8),
        ("why.battle.weather", -(0.3 * mud + 0.15 * snow)),
        ("why.battle.recon", (s.recon[side] - s.recon[1 - side]) * 0.5),
        ("why.battle.air", 0.8 * (s.air[side] - s.air[1 - side])),
        ("why.battle.defence", -0.25),
    ].into_iter().filter(|x| x.1.abs() > 0.02).collect()
}
pub fn odds(v: &[(&str, f64)]) -> f64 { let x: f64 = v.iter().map(|x| x.1).sum(); 1.0 / (1.0 + (-2.6 * x).exp()) }

fn sky(w: &World, r: RegionId) -> climate::Weather { if w.climate.calm { climate::Weather::default() } else { w.climate.now.get(r.i()).copied().unwrap_or_default() } }
pub fn weather(x: &climate::Weather) -> (f64, f64) {
    let soft = if x.temp > 1.0 { ((x.soil as f64 - 0.6) / 0.35).clamp(0.0, 1.0) * (0.5 + 0.5 * (x.rain as f64 / 80.0).min(1.0)) } else { 0.0 };
    (soft, (x.snow as f64 / 60.0).clamp(0.0, 1.0))
}

pub fn recon(w: &World, b: &Book, s: &Sector, side: usize) -> f64 {
    let x = &w.wars[s.war as usize];
    let foe = members(x, 1 - side)[0];
    let (mut eyes, mut intel, mut seen) = (0.0, 0.0f64, 0.0f64);
    for c in members(x, side) {
        let co = w.country(*c);
        intel = intel.max(co.services.intel.get(foe.i()).copied().unwrap_or(0.0) as f64);
        seen = seen.max(age(co.tech.year("sensors")) * 0.2 * co.tech.effect("military.sensors"));
        for u in co.forces.units.iter().filter(|u| u.sector == Some(s.id)) { eyes += u.gear[5]; }
    }
    let _ = b;
    (0.12 + 0.3 * (eyes / (eyes + 12.0 * s.km)).min(1.0) + 0.27 * intel + seen.min(0.27) + 0.3 * s.eyes[side]).clamp(0.05, 0.95)
}

pub fn open(w: &mut World, ctx: &Ctx, b: &Book, sector: u32, side: usize, limited: bool) -> Option<u32> {
    let s = w.warfare.sector(sector)?.clone();
    if s.battle.is_some() { return None; }
    let x = w.wars[s.war as usize].clone();
    let region = front::field(w, &s, side);
    let width = (s.km * 0.4).clamp(18.0, 48.0);
    let id = w.warfare.id();
    let mut rng = ctx.rng("military.battle", id as u64);
    let mut picked: [Vec<(CountryId, usize)>; 2] = [vec![], vec![]];
    for k in 0..2 {
        let mut v: Vec<(f64, CountryId, usize)> = members(&x, k).iter().flat_map(|c| w.country(*c).forces.units.iter().enumerate().filter(|(_, u)| u.sector == Some(sector) && u.duty == Duty::Front && u.battle.is_none() && u.men > 0.3 * u.full).map(|(i, u)| (u.org + u.men / u.full.max(1.0) + 0.15 * rng.f(), *c, i)).collect::<Vec<_>>()).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        if k == side { v.retain(|x| { let u = &w.country(x.1).forces.units[x.2]; u.org > 0.4 && u.supply > 0.15 }); }
        let part = if k == side { if limited { 0.4 } else { 0.75 } } else { (width / s.km.max(1.0) * 0.9 + 0.3).clamp(0.3, 1.0) };
        let n = ((v.len() as f64 * part).ceil() as usize).min(if limited { 8 } else { 14 });
        let (guns, line): (Vec<_>, Vec<_>) = v.into_iter().partition(|x| field::support(w.country(x.1).forces.units[x.2].arm));
        if k == side && line.is_empty() { return None; }
        let few = n.div_ceil(4);
        picked[k] = line.into_iter().take(n - few.min(guns.len())).chain(guns.into_iter().take(few)).map(|x| (x.1, x.2)).collect();
    }
    if picked[side].is_empty() { return None; }
    let lead = [0, 1].map(|k| { let mut n = std::collections::BTreeMap::<CountryId, usize>::new(); for (c, _) in &picked[k] { *n.entry(*c).or_default() += 1; } n.into_iter().max_by_key(|x| (x.1, std::cmp::Reverse(x.0))).map_or(members(&x, k)[0], |x| x.0) });
    let g = b.ground[region.i()];
    let fort = w.warfare.works.get(&region).copied().unwrap_or(0.0);
    let (mud, snow) = weather(&sky(w, region));
    let river = if region == s.ends[1 - side] { (0.7 * s.river + 0.3 * g.river + if front::beach(w, &s) { 0.8 } else { 0.0 }).min(1.0) } else { g.river * 0.6 };
    let (cols, rows) = ((width / KM_PER_CELL).round().max(6.0) as usize, (field::DEPTH / KM_PER_CELL) as usize);
    let seed = rng.next_u64();
    let (cells, rivers) = field::relief(seed, cols, rows, &field::Site { hills: g.hills, forest: g.forest, town: g.town, river, low: g.low, fort });
    let paved: Vec<&Edge> = w.network.edges.iter().filter(|e| e.mode == Mode::Road && (e.a == region.0 || e.b == region.0)).collect();
    let wear = paved.iter().map(|e| e.damage).sum::<f64>() / paved.len().max(1) as f64;
    let (roads, ways) = field::roads(seed, cols, rows, &cells, 1 + (paved.len() / 3).min(2), usize::from(paved.len() > 1) + usize::from(g.town > 0.12), wear < 0.35);
    let mut pieces = vec![];
    let mut men = [0.0; 2];
    let mut feed = [0.0; 2];
    let mut who = [None; 2];
    let mut command = [1.0; 2];
    for k in 0..2 {
        (who[k], command[k]) = commander(w, &picked[k], lead[k]);
        let attack = k == side;
        let line: usize = picked[k].iter().filter(|(c, i)| !field::support(w.country(*c).forces.units[*i].arm)).map(|(c, i)| b.arms[w.country(*c).forces.units[*i].arm.i()].pieces).sum();
        let hold = (line as f64 * if attack { 0.3 } else { 0.25 }) as usize;
        let mut seen = 0usize;
        for (c, i) in &picked[k] {
            let u = &w.country(*c).forces.units[*i];
            let a = &b.arms[u.arm.i()];
            let f = fire(b, u).map(|x| x * edge(w.country(*c)));
            let n = a.pieces as f64;
            men[k] += u.men;
            feed[k] += u.supply * u.men;
            for _ in 0..a.pieces {
                let back = field::support(u.arm);
                let reserve = !back && { seen += 1; seen > line - hold.min(line) };
                let px = width * (0.08 + 0.84 * ((pieces.len() * 37 % 100) as f64 / 100.0 + 0.06 * rng.normal()).clamp(0.0, 1.0));
                let py = match (attack, back, reserve) { (true, true, _) => 2.0, (true, _, true) => 3.0, (true, ..) => field::START - 3.0 + rng.range(-1.0, 1.0), (_, true, _) => field::START + 17.0, (_, _, true) => field::START + 14.0, _ => field::START + 2.0 + if seen % 3 == 0 { 5.0 } else { 0.0 } };
                pieces.push(Piece {
                    unit: u.id, owner: *c, side: k as u8, arm: u.arm, x: px, y: py, tx: px, ty: py, men: u.men / n, full: u.full / n, soft: f[0] / n, hard: f[1] / n, armor: f[2] / n,
                    range: a.range, speed: a.speed * (0.5 + 0.5 * (u.gear[6] / u.need[6].max(1.0)).min(1.0)) * (0.4 + 0.6 * u.fuel), skill: skill(u) / 0.8, morale: u.morale, org: u.org, ammo: u.ammo.max(0.05), dug: if attack { 0.0 } else { (0.4 * u.dug + 0.6 * fort).min(1.0) },
                    seen: if attack { 0.3 } else { 0.15 + 0.4 * s.recon[side] }, task: if back { Task::Support } else if reserve { Task::Reserve } else if attack { Task::Advance } else { Task::Hold }, ..Default::default()
                });
            }
        }
        feed[k] /= men[k].max(1.0);
    }
    let plan = |k: usize| if k == side { Plan { intent: Intent::Assault, axis: width * 0.5, breadth: width * 0.42, line: field::START, ..Default::default() } } else { Plan { line: field::START + 3.0, axis: width * 0.5, breadth: width, ..Default::default() } };
    for k in 0..2 { for (c, i) in &picked[k] { w.country_mut(*c).forces.units[*i].battle = Some(id); } }
    let empty = picked[1 - side].is_empty();
    let date = w.date;
    let battle = Battle {
        id, war: s.war, sector, region, attacker: side as u8, lead, started: date, hour: 0, due: 0, limit: if limited { 336 } else { 600 }, seed, limited, width, depth: field::DEPTH, cols: cols as u16, rows: rows as u16, cells,
        pieces, plans: [plan(0), plan(1)], supply: feed, recon: s.recon, air: s.air, command, commanders: who, mud, snow, fort, front: field::START, men, rivers, roads, ways, ..Default::default()
    };
    w.warfare.battles.push(battle);
    if let Some(x) = w.warfare.sectors.iter_mut().find(|x| x.id == sector) { x.battle = Some(id); }
    if !empty {
        let weight = if limited { 24.0 } else { 52.0 };
        let cause = x.cause;
        w.emit(Event::new(if limited { "military.probe" } else { "military.offensive" }, weight).country(lead[side]).country(lead[1 - side]).region(region).cause(cause).args(args! {"from" => cref(lead[side]), "to" => cref(lead[1 - side]), "region" => EntityRef::Region(region), "men" => ((men[side]) / 1000.0).round(), "battle" => id}));
    }
    Some(id)
}

const WRECK: Gear = [1.5, 1.4, 0.5, 0.35, 0.35, 3.0, 1.1, 1.0];

pub fn sync(w: &mut World, b: &Book, i: usize) {
    let lost = std::mem::take(&mut w.warfare.battles[i].planes);
    let lead = w.warfare.battles[i].lead;
    for s in 0..2 {
        let wings = &mut w.country_mut(lead[s]).forces.wings;
        let all: f64 = wings.iter().filter(|q| q.task == Sortie::Support).map(|q| q.planes).sum();
        if lost[s] <= 0.0 || all <= 0.0 { continue; }
        let k = (lost[s] / all).min(0.2);
        for q in wings.iter_mut().filter(|q| q.task == Sortie::Support) { let n = q.planes * k; q.planes -= n; q.lost += n; }
    }
    let x = &mut w.warfare.battles[i];
    let mut hurt: Vec<(CountryId, u32, u8, f64, f64, f64, f64)> = vec![];
    for p in &mut x.pieces {
        let lost = std::mem::take(&mut p.lost);
        match hurt.iter_mut().find(|h| h.1 == p.unit) { Some(h) => { h.3 += lost; h.4 += p.org * p.full; h.5 += p.ammo * p.full; h.6 += p.full; } None => hurt.push((p.owner, p.unit, p.side, lost, p.org * p.full, p.ammo * p.full, p.full)) }
    }
    let spent = std::mem::take(&mut x.ammo_spent);
    let place = x.region;
    let (war, total) = (x.war as usize, [0u8, 1].map(|s| hurt.iter().filter(|h| h.2 == s).map(|h| h.6).sum::<f64>()));
    let mut wrecks = [[0.0; 8]; 2];
    for (c, unit, side, lost, org, ammo, full) in hurt {
        let f = &mut w.country_mut(c).forces;
        f.ammo_used += spent[side as usize] * full / total[side as usize].max(1.0) / 4000.0 * 0.5;
        let Some(u) = f.units.iter_mut().find(|u| u.id == unit) else { continue };
        let k = (lost / u.men.max(1.0)).min(1.0);
        u.men = (u.men - lost).max(0.0);
        u.org = (org / full.max(1e-9)).clamp(0.05, 1.0);
        u.ammo = (ammo / full.max(1e-9)).clamp(0.0, 1.0);
        for g in 0..8 {
            let q = u.gear[g] * (k * WRECK[g]).min(1.0);
            u.gear[g] -= q;
            wrecks[side as usize][g] += q;
            if g != 5 { f.shop[g] += q * 0.35; }
        }
        casualties(w, b.home, war, side as usize, c, place, lost);
    }
    for s in 0..2 { for g in 0..8 { w.warfare.battles[i].gear_lost[s][g] += wrecks[s][g]; } }
}
use front::casualties;

pub fn finish(w: &mut World, b: &Book, i: usize) {
    let date = w.date;
    let x = w.warfare.battles[i].clone();
    let Some(v) = x.verdict.clone() else { return };
    let a = x.attacker as usize;
    let won = v.winner as usize;
    let cause = w.wars[x.war as usize].cause;
    let sector = w.warfare.sector(x.sector).cloned();
    let factors = sector.as_ref().map(|s| forecast(w, b, s, a)).unwrap_or_default().into_iter().map(|(k, x)| (k.to_string(), (x * 100.0).round() / 100.0)).collect();
    let loss = [0, 1].map(|s| x.losses[s] / x.men[s].max(1.0));
    for c in [0, 1].iter().flat_map(|s| members(&w.wars[x.war as usize], *s).clone()).collect::<Vec<_>>() {
        let mine = side_of(&w.wars[x.war as usize], c).unwrap_or(0);
        let good = mine == won;
        let f = &mut w.country_mut(c).forces;
        for u in f.units.iter_mut().filter(|u| u.battle == Some(x.id)) {
            u.battle = None;
            u.experience = (u.experience + 0.05 * (1.0 - u.experience)).min(1.0);
            u.morale = (u.morale + if good { 0.03 } else { -0.045 } - 0.1 * loss[mine]).clamp(0.05, 1.0);
            u.dug *= if good && mine != a { 1.0 } else { 0.3 };
        }
        if x.commanders[mine].is_some() { for q in f.corps.iter_mut().filter(|q| q.commander == x.commanders[mine]) { if good { q.won += 1 } else { q.lost += 1 } } }
    }
    for g in 0..8 { let q = x.gear_lost[1 - won][g] * 0.08; if q > 0.0 && g != 5 { let y = w.country(x.lead[1 - won]).forces.units.first().map_or(2000.0, |u| u.year[g]); crate::upkeep::store(&mut w.country_mut(x.lead[won]).forces, g, q, y); } }
    let ground = b.ground[x.region.i()];
    let dead = front::bomb(w, x.region, 0.02 + 0.05 * ground.town, 0.00005 * (0.5 + ground.town), x.width * 4.0);
    w.wars[x.war as usize].civilian += dead;
    let beach = w.warfare.sector(x.sector).is_some_and(|s| front::beach(w, s));
    if let Some(s) = w.warfare.sectors.iter_mut().find(|s| s.id == x.sector) { s.battle = None; s.rest = if beach { 6 } else if x.limited { 0 } else { 1 }; s.losses = [s.losses[0] + x.losses[0], s.losses[1] + x.losses[1]]; }
    let mut km = v.km;
    if v.reason == "breakthrough" && !x.limited {
        let fast = x.pieces.iter().filter(|p| p.side as usize == a && p.fate == Fate::Fighting && matches!(p.arm, Arm::Armored | Arm::Mechanized | Arm::Airborne)).map(|p| p.org * p.men / p.full.max(1.0)).sum::<f64>();
        km = km.max(20.0) + (6.0 * fast).min(90.0) * x.supply[a] * (1.0 - 0.5 * x.mud) * (1.0 - 0.6 * ground.hills);
    }
    if km > 0.0 { front::advance(w, x.sector, a, km * x.width * if x.limited { 0.4 } else { 1.3 }, cause); }
    let y = &mut w.warfare.battles[i];
    y.civilian = dead;
    y.verdict = Some(Verdict { km, date, factors, ..v.clone() });
    if x.men[1 - a] <= 0.0 { return; }
    let big = !x.limited || v.reason == "breakthrough";
    let tone = 0.08 + 0.25 * (loss[1 - won] + if v.reason == "breakthrough" { 0.4 } else { 0.0 }).min(1.0);
    if big { w.impact(EntityRef::Agency(x.lead[won], 6), tone * 0.6, 0.0, cause); w.impact(EntityRef::Agency(x.lead[1 - won], 6), -tone, 0.0, cause); }
    let key = if won == a { "military.battle_won" } else { "military.battle_held" };
    let mut e = Event::new(key, if v.reason == "breakthrough" { 62.0 } else if big { 46.0 } else { 26.0 }).country(x.lead[won]).country(x.lead[1 - won]).region(x.region).cause(cause).args(args! {
        "winner" => cref(x.lead[won]), "loser" => cref(x.lead[1 - won]), "region" => EntityRef::Region(x.region), "km" => km.round(), "reason" => format!("#battle.reason.{}", v.reason),
        "losses_a" => (x.losses[a] / 100.0).round() * 100.0, "losses_b" => (x.losses[1 - a] / 100.0).round() * 100.0, "battle" => x.id, "attacker" => cref(x.lead[a]), "defender" => cref(x.lead[1 - a])});
    if let Some(p) = x.commanders[won] { e = e.entity(EntityRef::Person(p)); }
    w.emit(e);
}

pub fn week(w: &mut World, b: &Book) {
    for i in 0..w.warfare.battles.len() {
        if !w.warfare.battles[i].active() { continue; }
        let held = held(w, &w.warfare.battles[i]);
        let x = &mut w.warfare.battles[i];
        if held && x.idle < 13 { x.idle += 1; x.due = x.hour; continue; }
        x.due += 168;
        let left = x.due.saturating_sub(x.hour);
        push(w, b, i, left);
    }
    let today = w.date;
    for i in 0..w.warfare.battles.len() {
        let x = &w.warfare.battles[i];
        let Some(v) = &x.verdict else { continue };
        if x.pieces.is_empty() { continue; }
        let mine = x.lead.iter().any(|c| matches!(w.country(*c).controller, Controller::Player { .. }));
        if today.months_since(v.date) > if mine { 12 } else { 1 } { let x = &mut w.warfare.battles[i]; x.pieces = vec![]; x.cells = vec![]; x.ways = vec![]; x.roads = vec![]; x.rivers = vec![]; x.trace = vec![]; }
    }
    w.warfare.battles.retain(|x| x.verdict.as_ref().is_none_or(|v| today.months_since(v.date) < 18));
    let done = w.warfare.battles.iter().filter(|x| !x.active()).count();
    if done > 90 { let mut cut = done - 90; w.warfare.battles.retain(|x| x.active() || if cut > 0 { cut -= 1; false } else { true }); }
}
pub const REACH: u32 = 672;
pub fn held(w: &World, x: &Battle) -> bool { [0usize, 1].iter().any(|k| matches!(w.country(x.lead[*k]).controller, Controller::Player { .. }) && (x.plans[*k].manual || x.pieces.iter().any(|p| p.side as usize == *k && p.own.is_some()))) }
pub fn push(w: &mut World, b: &Book, i: usize, hours: u32) {
    field::run(&mut w.warfare.battles[i], hours);
    sync(w, b, i);
    if !w.warfare.battles[i].active() { finish(w, b, i); }
}

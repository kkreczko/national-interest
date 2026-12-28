use crate::{book::*, raise, upkeep::*};
use ni_core::prelude::*;

const WING: [f64; 8] = [36.0, 24.0, 14.0, 24.0, 8.0, 14.0, 48.0, 40.0];

pub fn era(c: &Country, k: Craft) -> f64 { let y = c.tech.year("air"); if k == Craft::Drone { y + 4.0 } else { y } }
pub fn craft(c: &Country, x: &Wing) -> f64 {
    let sharp = c.tech.effect("military.air").clamp(0.5, 2.0).sqrt() * if x.craft == Craft::Fighter && c.tech.has("stealth") { 1.12 } else { 1.0 };
    age(x.year) * (0.35 + 0.8 * x.pilots) * sharp
}
pub fn hulls(b: &Book, c: &Country, f: &Fleet, under: bool) -> f64 {
    let k = age(f.year) * (0.4 + 0.7 * f.crew) * f.ready * c.tech.effect("military.naval").clamp(0.5, 2.0).sqrt();
    f.ships.iter().zip(&b.kit.ships).map(|(n, s)| n * if under { s.under } else { s.surface }).sum::<f64>() * k
}
pub fn worth_all(b: &Book, c: &Country) -> f64 {
    c.forces.wings.iter().map(|x| x.planes * b.kit.roles[x.craft.i()].price).sum::<f64>() + c.forces.fleets.iter().flat_map(|f| f.ships.iter().zip(&b.kit.ships)).map(|(n, s)| n * s.price * 0.5).sum::<f64>()
}
pub fn dent(b: &Book, c: &mut Country, lost: f64) { let all = worth_all(b, c) + lost; if all > 0.0 && lost > 0.0 { c.forces.other_gear *= 1.0 - (0.7 * lost / all).min(0.9); } }

pub fn sam(c: &Country) -> f64 {
    let f = &c.forces;
    let n: f64 = f.units.iter().map(|u| u.gear[4] * age(u.year[4]) * (0.4 + 0.6 * u.org)).sum::<f64>() + 0.15 * f.stock[4] * age(f.stock_year[4]);
    let full = (f.stores[Store::Interceptors.i()] / (n * 3.0).max(1.0)).min(1.0);
    n * (0.2 + 0.8 * full) * c.tech.effect("military.missiles").clamp(0.5, 2.0).sqrt()
}
pub fn shield(c: &Country) -> f64 { (0.05 * (sam(c) / 300.0).min(1.0) + 0.75 * (c.tech.effect("defense.missile") - 1.0)).clamp(0.0, 0.75) }

fn number(v: impl Iterator<Item = u16>) -> u16 { v.max().unwrap_or(0) + 1 }
pub fn new_wing(c: &mut Country, k: Craft, n: f64, year: f64, pilots: f64, base: RegionId) {
    let id = raise::unit_id(c);
    let number = number(c.forces.wings.iter().filter(|x| x.craft == k).map(|x| x.number));
    c.forces.wings.push(Wing { id, number, craft: k, planes: n, full: n, year, pilots, ready: 0.5 + 0.3 * pilots, base, ..Default::default() });
}
pub fn new_fleet(c: &mut Country, ships: Hulls, year: f64, crew: f64, port: RegionId) {
    let id = raise::unit_id(c);
    let number = number(c.forces.fleets.iter().map(|x| x.number));
    c.forces.fleets.push(Fleet { id, number, ships, full: ships, year, crew, ready: 0.5 + 0.3 * crew, port, ..Default::default() });
}

fn planes(b: &Book, c: &Country, usd: f64) -> crate::kit::AirForce {
    b.kit.air.get(&c.iso3).cloned().unwrap_or_else(|| {
        let n = |k: f64, most: f64| (usd / k).min(most).floor();
        crate::kit::AirForce { lag: 28.0, skill: (0.3 + 0.08 * (usd / 100.0).max(1.0).ln()).min(0.65), planes: [if usd > 700.0 { n(110.0, 40.0) } else { 0.0 }, n(200.0, 16.0), 0.0, n(120.0, 12.0), n(1500.0, 3.0), 0.0, 0.0, n(45.0, 60.0)] }
    })
}
fn ships(b: &Book, c: &Country, usd: f64, shore: bool) -> crate::kit::Navy {
    if !shore { return crate::kit::Navy { lag: 30.0, skill: 0.4, ships: [0.0; 6], ports: vec![] }; }
    b.kit.navy.get(&c.iso3).cloned().unwrap_or_else(|| crate::kit::Navy { lag: 30.0, skill: 0.45, ships: [0.0, 0.0, 0.0, (usd / 1500.0).min(4.0).floor(), (usd / 2500.0).min(2.0).floor(), (usd.sqrt() / 4.0).min(24.0).ceil()], ports: vec![] })
}
pub fn aim(b: &Book, c: &Country) -> Stores {
    let size = c.forces.plan.as_ref().map_or(1.0, |p| p.size());
    b.kit.depot.get(&c.iso3).map(|v| v.map(|x| x * size)).unwrap_or_else(|| { let s: f64 = c.forces.units.iter().map(|u| u.gear[4]).sum(); [0.0, 0.0, 0.0, c.forces.wings.iter().map(|x| x.planes * b.kit.roles[x.craft.i()].ground).sum::<f64>() * 4.0, s * 3.0] })
}

pub fn build(w: &mut World, d: &GameData, b: &Book, id: CountryId) {
    let def = &d.countries[id.i()];
    let usd = def.ind("gdp_musd") * def.ind("mil_gdp");
    let free: Vec<RegionId> = { let c = w.country(id); let mut v: Vec<&Region> = c.regions.iter().filter(|r| r.occupied_by.is_none()).collect(); if v.is_empty() { v = c.regions.iter().collect(); } v.sort_by(|x, y| y.pop.total().total_cmp(&x.pop.total()).then(x.id.cmp(&y.id))); v.iter().map(|r| r.id).collect() };
    let shores: Vec<RegionId> = free.iter().copied().filter(|r| w.region(*r).coastal).collect();
    let fighting = fights(w, id).next().is_some();
    let c = w.country_mut(id);
    let (air, sea) = (planes(b, c, usd), ships(b, c, usd, !shores.is_empty()));
    c.forces.wings.clear();
    c.forces.fleets.clear();
    for (i, k) in Craft::ALL.into_iter().enumerate() {
        let n = air.planes[i];
        if n < 1.0 { continue; }
        let count = (n / WING[i].max(n / 9.0)).ceil().max(1.0) as usize;
        let year = if k == Craft::Drone { era(c, k) - 0.3 * air.lag } else { era(c, k) - air.lag };
        let near = free.len().min(8);
        for j in 0..count { let share = ((n * (j + 1) as f64 / count as f64).floor() - (n * j as f64 / count as f64).floor()).max(1.0); new_wing(c, k, share, year, air.skill, free[(j * 3 + i) % near]); }
    }
    let mut ports: Vec<(RegionId, f64)> = sea.ports.iter().filter(|p| shores.contains(&p.0)).copied().collect();
    if ports.is_empty() { ports = shores.first().map(|r| (*r, 1.0)).into_iter().collect(); }
    let sum: f64 = ports.iter().map(|p| p.1).sum::<f64>().max(1e-9);
    let mut told = [0.0; 6];
    let mut upto = 0.0;
    for (r, s) in ports {
        upto += s / sum;
        let part: Hulls = std::array::from_fn(|i| { let q = (sea.ships[i] * upto).round() - told[i]; told[i] += q; q });
        if part.iter().sum::<f64>() > 0.0 { let year = c.tech.year("naval") - sea.lag; new_fleet(c, part, year, sea.skill, r); }
    }
    c.forces.stores = aim(b, c);
    if fighting { for x in &mut c.forces.stores { *x *= 0.9; } }
    let regime = c.politics.regime.democratic();
    let n = b.kit.nukes.get(&c.iso3);
    c.forces.arsenal = Arsenal {
        legs: n.map_or([0.5, 0.0, 0.4, 0.1], |n| n.legs), boats: n.map_or(0.0, |n| n.boats), growth: n.map_or(0.2, |n| n.growth),
        doctrine: n.map_or(if regime { Doctrine::NoFirstUse } else { Doctrine::Retaliation }, |n| n.doctrine), alert: u8::from(fighting && c.military.nukes > 0), ..Default::default()
    };
    c.forces.arsenal.material = if c.military.nukes > 0 { 1.0 } else { b.kit.programs.get(&c.iso3).copied().unwrap_or(0.0).max((c.military.nuke_program / 0.6).min(1.0)) };
    crate::nuclear::publish(c);
    c.forces.shelter = if fighting { 0.45 } else { 0.15 };
    c.forces.armed = true;
}

fn renew(have: &mut f64, full: f64, wear: f64, price: f64, pay: f64, most: f64) -> f64 {
    *have *= 1.0 - wear;
    let q = ((full - *have).max(0.0) * pay).min(full * most);
    *have += q;
    q * price
}
pub fn month(c: &mut Country, d: &GameData, b: &Book, a: &Around) {
    if !c.forces.armed { return; }
    let money = budget(c, d);
    let fill = |g: usize| c.econ.x.fill.get(g).copied().unwrap_or(1.0).clamp(0.0, 1.0);
    let (high, robots, fuel) = (fill(b.missiles), fill(b.kit.drones), c.forces.fuel);
    let pay = (c.policies[d.policy("spend_military").i()] / c.military.spend0.max(1e-4)).clamp(0.2, 2.5);
    let skill = b.kit.air.get(&c.iso3).map_or(0.45, |x| x.skill) * 0.7 + 0.3 * c.military.training;
    let salt = b.kit.navy.get(&c.iso3).map_or(0.45, |x| x.skill) * 0.7 + 0.3 * c.military.training;
    let whole = 1.0 - c.forces.ruin;
    let target = aim(b, c);
    let eras: [f64; 8] = Craft::ALL.map(|k| era(c, k));
    let wet = c.tech.year("naval");
    let allowed: [f64; 5] = std::array::from_fn(|i| { let s = &b.kit.stores[i]; ((c.tech.year(&s.field) - s.year + 12.0) / 6.0).clamp(0.0, 1.0) });
    let f = &mut c.forces;
    let gap: f64 = f.wings.iter().map(|x| { let r = &b.kit.roles[x.craft.i()]; (x.full - x.planes * (1.0 - r.wear)).max(0.0) * r.price }).sum();
    let purse = money * 0.05 * whole * (0.3 + 0.7 * high);
    let share = (purse / gap.max(1e-9)).min(1.0);
    let mut spent = 0.0;
    for x in &mut f.wings {
        let r = &b.kit.roles[x.craft.i()];
        let cost = renew(&mut x.planes, x.full, r.wear, r.price, share * if x.craft == Craft::Drone { 0.3 + 0.7 * robots } else { 1.0 }, if x.craft == Craft::Drone { 0.25 } else { 0.02 });
        x.year += (eras[x.craft.i()] - x.year) * (cost / r.price / x.planes.max(1.0)).min(1.0);
        spent += cost;
        x.pilots += (skill * pay.powf(0.15) - x.pilots) * 0.025;
        let goal = (0.36 + 0.22 * pay.min(1.3) + 0.2 * fuel + 0.15 * x.pilots) * if a.fighting { 1.05 } else { 1.0 };
        x.ready += (goal.min(0.92) - x.ready) * 0.3;
    }
    let value: f64 = f.wings.iter().map(|x| x.planes * b.kit.roles[x.craft.i()].price).sum::<f64>().max(1.0);
    let fresh = ((purse - spent).max(0.0) * 0.6 / value).min(0.02);
    for x in &mut f.wings { x.year += (eras[x.craft.i()] - x.year).max(0.0) * fresh; x.lost *= 0.985; }
    let purse = money * 0.045 * whole * (0.3 + 0.7 * high);
    let gap: f64 = f.fleets.iter().flat_map(|x| (0..6).map(|i| { let s = &b.kit.ships[i]; (x.full[i] - x.ships[i] * (1.0 - s.wear)).max(0.0) * s.price })).sum();
    let share = (purse / gap.max(1e-9)).min(1.0);
    let mut spent = 0.0;
    for x in &mut f.fleets {
        let mut new = 0.0;
        for i in 0..6 { let s = &b.kit.ships[i]; new += renew(&mut x.ships[i], x.full[i], s.wear, s.price, share, if i == 5 { 0.02 } else { 0.005 }); x.lost[i] *= 0.985; }
        let all: f64 = x.ships.iter().zip(&b.kit.ships).map(|(n, s)| n * s.price).sum::<f64>().max(1.0);
        x.year += (wet - x.year).max(0.0) * (new / all).min(1.0);
        spent += new;
        x.crew += (salt * pay.powf(0.15) - x.crew) * 0.025;
        let goal = 0.4 + 0.25 * pay.min(1.3) + 0.15 * fuel + 0.1 * x.crew - if x.mission != SeaTask::Port { 0.05 } else { 0.0 };
        x.ready += (goal.min(0.9) - x.ready) * 0.25;
    }
    let value: f64 = f.fleets.iter().flat_map(|x| x.ships.iter().zip(&b.kit.ships)).map(|(n, s)| n * s.price).sum::<f64>().max(1.0);
    let fresh = ((purse - spent).max(0.0) * 0.6 / value).min(0.01);
    for x in &mut f.fleets { x.year += (wet - x.year).max(0.0) * fresh; }
    for i in 0..5 {
        let s = &b.kit.stores[i];
        let made = money * s.share * 0.5 * whole * allowed[i] * if i == 2 { robots } else { high } / s.price;
        let want = if i == 2 && a.fighting && a.year >= 2022 { target[i].max(money * 0.6) } else { target[i] };
        let made = made * if a.fighting && i == 4 && f.stores[i] < 0.6 * want { 3.0 } else { 1.0 };
        let made = if want <= 0.0 { 0.0 } else if a.fighting { if f.stores[i] < want * 3.0 { made } else { 0.0 } } else { made.min((want - f.stores[i]).max(0.0) * 0.06) };
        f.made[i] = made;
        f.stores[i] = (f.stores[i] + made).max(0.0);
        f.used[i] = 0.0;
    }
    f.ruin *= if f.dispersed { 0.9 } else { 0.93 };
    f.shelter *= if a.fighting { 1.0 } else { 0.997 };
}
pub fn yard(c: &mut Country, today: Date) {
    let due: Vec<Build> = c.forces.yard.iter().filter(|x| x.due <= today).cloned().collect();
    if due.is_empty() { return; }
    c.forces.yard.retain(|x| x.due > today);
    let home = c.regions.iter().filter(|r| r.occupied_by.is_none()).max_by(|p, q| p.pop.total().total_cmp(&q.pop.total())).map_or(c.capital, |r| r.id);
    let port = c.regions.iter().filter(|r| r.coastal && r.occupied_by.is_none()).max_by(|p, q| p.pop.total().total_cmp(&q.pop.total())).map(|r| r.id);
    let (sky, wet) = (Craft::ALL.map(|k| era(c, k)), c.tech.year("naval"));
    for x in due {
        let i = x.kind as usize;
        if x.naval {
            if let Some(f) = c.forces.fleets.iter_mut().max_by(|p, q| p.ships.iter().sum::<f64>().total_cmp(&q.ships.iter().sum::<f64>()).then(q.id.cmp(&p.id))) {
                let n: f64 = f.ships.iter().sum();
                f.year += (wet - f.year) * x.n / (n + x.n).max(1.0);
                f.ships[i] += x.n;
                f.full[i] += x.n;
            } else if let Some(p) = port { let mut s = [0.0; 6]; s[i] = x.n; new_fleet(c, s, wet, 0.4, p); }
        } else {
            let k = Craft::ALL[i.min(7)];
            let most = WING[i.min(7)] * 2.0;
            if let Some(q) = c.forces.wings.iter_mut().filter(|q| q.craft == k && q.full + x.n <= most.max(q.full * 0.5 + 2.0 * x.n)).min_by(|p, q| p.full.total_cmp(&q.full).then(p.id.cmp(&q.id))) {
                q.year += (sky[i.min(7)] - q.year) * x.n / (q.planes + x.n).max(1.0);
                q.planes += x.n;
                q.full += x.n;
            } else { new_wing(c, k, x.n, sky[i.min(7)], 0.4, home); }
        }
    }
}

pub fn projection(c: &Country, bases: f64) -> f64 {
    let f = &c.forces;
    let n = |k: Craft| f.wings.iter().filter(|x| x.craft == k).map(|x| x.planes * (0.4 + 0.8 * x.ready)).sum::<f64>();
    let s = |i: usize| f.fleets.iter().map(|x| x.ships[i] * (0.4 + 0.8 * x.ready) * (0.5 + 0.5 * age(x.year))).sum::<f64>();
    let x = 0.09 * s(0) + 0.007 * s(1) + 0.002 * s(2) + 0.0024 * s(3) + 0.0036 * s(4) + 0.0005 * n(Craft::Transport) + 0.0011 * n(Craft::Tanker) + 0.0006 * n(Craft::Bomber) + 0.01 * bases.min(12.0);
    (0.02 + 0.93 * (1.0 - (-0.8 * x).exp())).clamp(0.02, 0.95)
}
pub fn lift(b: &Book, c: &Country) -> f64 {
    let sea: f64 = c.forces.fleets.iter().map(|x| x.ready * x.ships.iter().zip(&b.kit.ships).map(|(n, s)| n * s.lift).sum::<f64>()).sum();
    let air: f64 = c.forces.wings.iter().filter(|x| x.craft == Craft::Transport).map(|x| x.planes * x.ready * 45.0).sum();
    sea + air
}

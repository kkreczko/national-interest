use crate::{act::spend, air, arsenal::*, book::*, front, nuclear, wear};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const MOST: usize = 3;

pub fn size(c: &Country) -> f64 { (c.econ.m.gdp / c.econ.m.fx.max(1e-9) / 1000.0).max(1.0).sqrt().max(4.0) }

fn nearest(w: &World, war: usize, by: CountryId, foe: CountryId) -> f64 {
    let ours: Vec<(f64, f64)> = air::fields(w, by, Some(war)).iter().map(|r| { let q = w.region(*r); (q.lat, q.lon) }).collect();
    w.country(foe).regions.iter().map(|r| ours.iter().map(|p| km(*p, (r.lat, r.lon))).fold(f64::MAX, f64::min) * r.pop.total()).sum::<f64>() / w.country(foe).population().max(1e-9)
}
#[derive(Clone, Debug, Default)]
pub struct Volley { pub shots: Stores, pub planes: f64, pub weight: f64, pub covert: f64 }
pub fn volley(w: &World, b: &Book, war: usize, by: CountryId, foe: CountryId, share: f64) -> Volley {
    let c = w.country(by);
    let far = nearest(w, war, by, foe);
    let ships: f64 = c.forces.fleets.iter().filter(|f| f.sea.is_some()).map(|f| f.ships[1] + 0.4 * f.ships[2] + 0.5 * f.ships[3]).sum();
    let mut v = Volley::default();
    for i in 0..3 {
        let s = &b.kit.stores[i];
        let mut reach = (1.7 - far / (s.reach * if i == 1 && c.tech.has("icbm") { 2.5 } else { 1.0 })).clamp(0.0, 1.0);
        if i == 0 { reach = reach.max((ships / 25.0).min(1.0)); }
        v.shots[i] = c.forces.stores[i] * [0.13, 0.12, 0.3][i] * share * reach;
    }
    let side = side_of(&w.wars[war], by).unwrap_or(0);
    let t = air::theatre(w, b, war);
    let free = air::sky(t.force[side][1], t.force[1 - side][1], t.sam[1 - side] * (1.0 - t.calm[side]));
    let lead = members(&w.wars[war], side)[0] == by;
    let force = if lead { t.force[side][Sortie::Strategic.i()] } else { 0.0 } * share;
    v.planes = if lead { t.count[side][Sortie::Strategic.i()] * share } else { 0.0 };
    let bombs = force * 8.0;
    v.weight = force * (0.15 + 0.85 * free) * (0.35 + 0.65 * (c.forces.stores[3] / bombs.max(1.0)).min(1.0)) * 1.3;
    let (a, d) = (&c.services, &w.country(foe).services);
    v.covert = share * (12.0 * a.cyber * (1.0 - 0.6 * d.cyber) * c.tech.effect("military.cyber").clamp(0.5, 2.0) + 6.0 * a.foreign * (1.0 - 0.5 * d.counter));
    v
}
pub struct Hit { pub load: f64, pub fired: f64, pub stopped: f64, pub used: f64 }
pub fn defend(w: &World, b: &Book, foe: CountryId, v: &Volley) -> Hit {
    let d = w.country(foe);
    let help: f64 = fights(w, foe).flat_map(|(_, x)| members(x, side_of(x, foe).unwrap_or(0)).iter()).filter(|c| **c != foe).map(|c| sam(w.country(*c)) * 0.12).sum();
    let guard = (0.7 * sam(d) + help + 0.05 * d.forces.wings.iter().filter(|x| x.craft == Craft::Fighter).map(|x| x.planes * x.ready * age(x.year)).sum::<f64>()) * 2.6;
    let volume = v.shots[0] + 1.3 * v.shots[1] + 0.2 * v.shots[2];
    let cap = guard / (guard + 0.5 * volume + 3.0);
    let far = shield(d);
    let (mut load, mut fired, mut stopped, mut used) = (v.weight + v.covert, 0.0, 0.0, 0.0);
    for i in 0..3 {
        let s = &b.kit.stores[i];
        let pk = ((1.0 - s.dodge) * cap + if i == 1 { 0.7 * far } else { 0.25 * far }).min(0.95);
        fired += v.shots[i];
        stopped += v.shots[i] * pk;
        used += v.shots[i] * pk * [0.6, 1.2, 0.015][i];
        load += v.shots[i] * (1.0 - pk) * s.bang;
    }
    Hit { load, fired, stopped, used }
}
pub fn share(d: &Country, t: Target, load: f64) -> f64 {
    let hide = if d.forces.dispersed && matches!(t, Target::Arms | Target::Airfields | Target::Command) { 0.55 } else { 1.0 };
    (1.0 - (-load / (170.0 * size(d))).exp()) * hide
}

fn wreck(w: &mut World, foe: CountryId, pick: impl Fn(&Plant) -> bool, x: f64) -> BTreeMap<FirmId, f64> {
    let mut hit: BTreeMap<FirmId, f64> = BTreeMap::new();
    let mut list = vec![];
    let free: Vec<bool> = w.country(foe).regions.iter().map(|r| r.occupied_by.is_none()).collect();
    let ids: Vec<RegionId> = w.country(foe).regions.iter().map(|r| r.id).collect();
    for p in w.country_mut(foe).econ.plants.iter_mut().filter(|p| pick(p)) {
        if !free.get(p.region as usize).copied().unwrap_or(false) || p.capacity <= 0.0 { continue; }
        let lost = p.capacity * x;
        p.capacity -= lost;
        if let Some(f) = p.owner { *hit.entry(f).or_default() += x; }
        list.push(Wreck { region: ids[p.region as usize], industry: p.industry, firm: p.owner, lost });
    }
    for n in list {
        match w.warfare.wrecks.iter_mut().find(|q| q.region == n.region && q.industry == n.industry && q.firm == n.firm) { Some(q) => q.lost += n.lost, None => w.warfare.wrecks.push(n) }
    }
    hit
}
fn roads(w: &mut World, foe: CountryId, modes: &[Mode], x: f64) {
    let own: Vec<bool> = w.region_loc.iter().enumerate().map(|(i, l)| l.0 == foe && w.region(RegionId(i as u16)).occupied_by.is_none()).collect();
    let taken: Vec<bool> = w.region_loc.iter().enumerate().map(|(i, l)| l.0 == foe && w.region(RegionId(i as u16)).occupied_by.is_some()).collect();
    let at = |list: &[bool], n: u16| list.get(n as usize).copied().unwrap_or(false);
    for e in &mut w.network.edges { if modes.contains(&e.mode) && (at(&own, e.a) || at(&own, e.b)) && !at(&taken, e.a) && !at(&taken, e.b) { e.damage = (e.damage + x * (1.0 - e.damage)).min(0.92); } }
}
pub fn kill(w: &mut World, r: RegionId, n: f64) -> f64 {
    let x = w.region_mut(r);
    let k = (n / 1000.0 / x.pop.total().max(1e-9)).min(0.6);
    let dead = x.pop.total() * k * 1000.0;
    for b in &mut x.pop.ages { for e in b { *e *= 1.0 - k; } }
    dead
}

pub fn staff(w: &mut World, b: &Book) {
    let today = w.date;
    w.warfare.campaigns.retain(|c| w.wars.get(c.war as usize).is_some_and(|x| x.until.is_none() && side_of(x, c.by).is_some()));
    for i in 0..w.wars.len() {
        let x = w.wars[i].clone();
        if x.until.is_some() || today.months_since(x.since) < 1 { continue; }
        for s in 0..2 {
            let (me, foe) = (members(&x, s)[0], members(&x, 1 - s)[0]);
            let c = w.country(me);
            if c.forces.staff_off || w.warfare.campaigns.iter().any(|q| q.war == i as u32 && q.by == me && q.manual) { continue; }
            let old = w.warfare.campaigns.iter().filter(|q| q.war == i as u32 && q.by == me).map(|q| q.since).max();
            if old.is_some_and(|d| today.months_since(d) < 4) { continue; }
            let v = volley(w, b, i, me, foe, 1.0);
            let h = defend(w, b, foe, &v);
            let power = share(w.country(foe), Target::Energy, h.load);
            if power < 0.004 { w.warfare.campaigns.retain(|q| !(q.war == i as u32 && q.by == me)); continue; }
            let long = today.months_since(x.since) as f64;
            let hawk = nuclear::temper(w, me);
            let free = c.politics.regime.democratic();
            let land = w.warfare.sectors.iter().any(|q| q.war == i as u32);
            let fear = nuclear::fear(w, me, foe);
            let losing = if s == 0 { -x.score } else { x.score } / 100.0;
            let f = &w.country(foe).forces;
            let planes: f64 = f.wings.iter().filter(|q| matches!(q.craft, Craft::Fighter | Craft::Strike)).map(|q| q.planes).sum();
            let mut m = vec![
                (0.42 + 0.35 * hawk + 0.15 * (long / 12.0).min(1.0), Target::Energy), (0.45 + 0.1 * (long / 12.0).min(1.0), Target::Fuel), (if land { 0.62 } else { 0.35 }, Target::Transport),
                (0.35 + 0.3 * (long / 18.0).min(1.0), Target::Arms), (0.5 * (1.0 - long / 6.0).max(0.0) + 0.1 - 0.6 * fear, Target::Command), ((planes / 150.0).min(1.0) * (1.0 - long / 5.0).max(0.1), Target::Airfields),
                (if free { -1.0 } else { 0.9 * hawk - 0.45 + 0.5 * losing }, Target::Cities),
            ];
            m.sort_by(|a, z| z.0.total_cmp(&a.0).then(a.1.cmp(&z.1)));
            w.warfare.campaigns.retain(|q| !(q.war == i as u32 && q.by == me && !m[..2].iter().any(|z| z.1 == q.target)));
            let tame = 1.0 - 0.6 * fear;
            for (k, (_, t)) in m.into_iter().take(2).enumerate() {
                let effort = [0.6, 0.35][k] * tame;
                if let Some(q) = w.warfare.campaigns.iter_mut().find(|q| q.war == i as u32 && q.by == me && q.target == t) { q.effort = effort; q.since = today; continue; }
                start(w, i, me, foe, t, None, effort, false, x.cause);
            }
        }
    }
}
#[allow(clippy::too_many_arguments)]
pub fn start(w: &mut World, war: usize, by: CountryId, foe: CountryId, target: Target, firm: Option<FirmId>, effort: f64, manual: bool, cause: CauseId) -> u32 {
    let id = w.warfare.id();
    let since = w.date;
    w.warfare.campaigns.push(Campaign { id, war: war as u32, by, foe, target, firm, effort, manual, since, cause, ..Default::default() });
    w.emit(Event::new("military.campaign", 44.0).country(by).country(foe).cause(cause).args(args! {"by" => cref(by), "foe" => cref(foe), "target" => format!("#target.{}", target.id())}));
    id
}

pub fn month(w: &mut World, b: &Book) {
    staff(w, b);
    let ids: Vec<u32> = w.warfare.campaigns.iter().map(|c| c.id).collect();
    let plan: Vec<(u32, Volley)> = ids.iter().map(|id| {
        let c = w.warfare.campaigns.iter().find(|c| c.id == *id).cloned().unwrap_or_default();
        let sum: f64 = w.warfare.campaigns.iter().filter(|q| q.by == c.by).map(|q| q.effort).sum::<f64>().max(1.0);
        (*id, volley(w, b, c.war as usize, c.by, c.foe, c.effort / sum))
    }).collect();
    for (id, v) in plan { raid(w, b, id, &v); }
    repair(w, b.kit.mend);
}

fn raid(w: &mut World, b: &Book, id: u32, v: &Volley) {
    let Some(c) = w.warfare.campaigns.iter().find(|c| c.id == id).cloned() else { return };
    let h = defend(w, b, c.foe, v);
    for i in 0..3 { air::use_up(w.country_mut(c.by), Store::ALL[i], v.shots[i]); }
    air::use_up(w.country_mut(c.by), Store::Guided, v.planes * 5.0);
    air::use_up(w.country_mut(c.foe), Store::Interceptors, h.used);
    let x = share(w.country(c.foe), c.target, h.load);
    let def = &b.kit.targets[c.target.i()];
    let side = side_of(&w.wars[c.war as usize], c.by).unwrap_or(0);
    let kit = &b.kit;
    let mut firms: BTreeMap<FirmId, f64> = BTreeMap::new();
    match c.target {
        Target::Energy => { firms = wreck(w, c.foe, |p| kit.power.contains(&p.industry), def.wreck * x); roads(w, c.foe, &[Mode::Power], 0.6 * x); }
        Target::Fuel => { firms = wreck(w, c.foe, |p| kit.fuel.contains(&p.industry), def.wreck * x); roads(w, c.foe, &[Mode::PipelineOil, Mode::PipelineGas], 0.4 * x); w.country_mut(c.foe).forces.fuel *= 1.0 - 0.5 * x; }
        Target::Transport => roads(w, c.foe, &[Mode::Rail, Mode::Road, Mode::Sea], 0.6 * x),
        Target::Arms => { firms = wreck(w, c.foe, |p| kit.arms.contains(&p.industry), def.wreck * x); let f = &mut w.country_mut(c.foe).forces; f.ruin = 1.0 - (1.0 - f.ruin) * (1.0 - 0.8 * x); }
        Target::Firms => {
            let picked: Vec<FirmId> = match c.firm { Some(f) => vec![f], None => { let mut v: Vec<(f64, FirmId)> = w.country(c.foe).firms.iter().filter(|f| !f.bankrupt).map(|f| (f.revenue_y, f.id)).collect(); v.sort_by(|a, z| z.0.total_cmp(&a.0).then(a.1.cmp(&z.1))); v.into_iter().take(6).map(|q| q.1).collect() } };
            let force = (x * if picked.len() == 1 { 4.0 } else { 1.8 }).min(0.7);
            firms = wreck(w, c.foe, |p| p.owner.is_some_and(|o| picked.contains(&o)), force);
        }
        Target::Command => { let f = &mut w.country_mut(c.foe).forces; for u in &mut f.units { u.org = (u.org * (1.0 - 0.45 * x)).max(0.05); } for q in &mut f.wings { q.ready *= 1.0 - 0.3 * x; } for q in &mut f.fleets { q.ready *= 1.0 - 0.3 * x; } }
        Target::Airfields => { let mut worth = 0.0; let co = w.country_mut(c.foe); for q in &mut co.forces.wings { let lost = q.planes * 0.3 * x; q.planes -= lost; q.lost += lost; q.ready *= 1.0 - 0.6 * x; worth += lost * kit.roles[q.craft.i()].price; } dent(b, co, worth); }
        Target::Cities => {}
    }
    for (f, hit) in &firms { w.impact(EntityRef::Firm(*f), -(hit * 1.5).min(0.9), 0.0, c.cause); }
    let safe = 1.0 - 0.7 * w.country(c.foe).forces.shelter;
    let toll = h.load * def.civil * 1.6 * safe;
    let mut spots: Vec<(f64, RegionId)> = w.country(c.foe).regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| (r.pop.total(), r.id)).collect();
    spots.sort_by(|a, z| z.0.total_cmp(&a.0).then(a.1.cmp(&z.1)));
    spots.truncate(if c.target == Target::Cities { 3 } else { 6 });
    let sum: f64 = spots.iter().map(|q| q.0).sum::<f64>().max(1e-9);
    let mut dead = 0.0;
    for (n, r) in &spots { let lost = kill(w, *r, toll * n / sum); w.warfare.spill(*r, 0.0, lost); dead += lost; let q = w.region_mut(*r); q.damage = (q.damage + x * if c.target == Target::Cities { 0.5 } else { 0.06 } * (1.0 - q.damage)).min(0.95); }
    w.wars[c.war as usize].civilian += dead;
    w.wars[c.war as usize].exhaustion[1 - side] = (w.wars[c.war as usize].exhaustion[1 - side] + wear::struck(&b.home.wear, c.target, x)).min(1.0);
    for u in &mut w.country_mut(c.foe).forces.units { u.morale = (u.morale - x * if matches!(c.target, Target::Energy | Target::Cities | Target::Command) { 0.06 } else { 0.03 }).max(0.05); }
    if x > 0.01 && matches!(c.target, Target::Energy | Target::Cities | Target::Fuel) { for g in 0..10 { w.impact(EntityRef::Group(c.foe, g), -(x * 0.8).min(0.5), 0.0, c.cause); } }
    if let Some(q) = w.warfare.campaigns.iter_mut().find(|q| q.id == id) { q.fired += h.fired; q.stopped += h.stopped; q.planes += v.planes; q.load = h.load; q.damage = x; q.total = 1.0 - (1.0 - q.total) * (1.0 - x); q.civilian += dead; }
    w.country_mut(c.foe).forces.sky = if h.fired > 1.0 { h.stopped / h.fired } else { 0.0 };
    outrage(w, &c, def.odium, x, dead, spots.first().map(|q| q.1));
}
fn outrage(w: &mut World, c: &Campaign, odium: f64, x: f64, dead: f64, at: Option<RegionId>) {
    let cities = c.target == Target::Cities;
    let lawful = if !cities && w.orgs.mandated(c.foe, "force", w.date).is_some() { 0.4 } else { 1.0 };
    let price = lawful * odium * (0.25 + 1.4 * (dead / 300.0).min(2.5)) * (x * 40.0).min(1.0);
    if price > 0.05 {
        for k in w.country_ids().collect::<Vec<_>>() {
            if k == c.by || k == c.foe { continue; }
            let free = w.country(k).politics.regime.democratic();
            w.diplomacy.add_score(k, c.by, -price * if free { 1.0 } else { 0.35 } * if w.diplomacy.score(k, c.by) > 50.0 { 0.5 } else { 1.0 });
        }
        if cities && w.country(c.by).politics.regime.democratic() { for g in 0..10 { w.impact(EntityRef::Group(c.by, g), -0.12, 0.0, c.cause); } }
    }
    let seen = w.events.iter().rev().take_while(|e| w.date.months_since(e.date) < 3).any(|e| (e.key == "military.city_strike" || e.key == "military.strike") && e.countries.first() == Some(&c.by) && e.countries.get(1) == Some(&c.foe));
    let round = |x: f64| (x / 10.0).round() * 10.0;
    if cities && dead > 20.0 && !seen {
        let mut e = Event::new("military.city_strike", 68.0).country(c.by).country(c.foe).cause(c.cause).args(args! {"by" => cref(c.by), "foe" => cref(c.foe), "dead" => round(dead)});
        if let Some(r) = at { e = e.region(r); }
        w.emit(e);
    } else if x > 0.05 && !seen {
        w.emit(Event::new("military.strike", 46.0 + 40.0 * x.min(0.5)).country(c.by).country(c.foe).cause(c.cause).args(args! {"by" => cref(c.by), "foe" => cref(c.foe), "target" => format!("#target.{}", c.target.id()), "damage" => (x * 100.0).round(), "dead" => round(dead)}));
    }
}

fn calm(r: &Region) -> f64 { (1.0 - r.damage).clamp(0.2, 1.0) }
pub fn scars(w: &mut World, b: &Book, war: usize, hits: &[Vec<f64>; 2]) {
    let fire = w.fire(|s| s.war as usize == war);
    let part = b.kit.targets[Target::Energy.i()].wreck;
    let foes = [members(&w.wars[war], 0)[0], members(&w.wars[war], 1)[0]];
    for (foe, list) in foes.into_iter().zip(hits).filter(|q| q.1.iter().any(|x| *x > 0.0)) {
        let c = w.country(foe);
        let owed: Vec<Option<f64>> = c.regions.iter().map(|r| r.occupied_by.is_none().then(|| {
            let back = b.kit.mend * calm(r);
            let (up, down) = list.iter().fold((1.0, 0.0), |(up, down), x| { let lost = down + up * part * x; (up * (1.0 - part * x) + lost * back, lost * (1.0 - back)) });
            down / up
        })).collect();
        let list: Vec<Wreck> = c.econ.plants.iter().filter(|p| b.kit.power.contains(&p.industry) && p.capacity > 0.0).filter_map(|p| Some(Wreck { region: c.regions.get(p.region as usize)?.id, industry: p.industry, firm: p.owner, lost: p.capacity * owed[p.region as usize]? })).collect();
        w.warfare.wrecks.extend(list);
    }
    let taken = |v: u16| v < w.network.regions && w.region(RegionId(v)).occupied_by.is_some();
    let struck = |v: u16, m: usize| if v < w.network.regions { foes.iter().zip(hits).find(|q| *q.0 == w.region_loc[v as usize].0).map_or(0.0, |q| q.1[m]) } else { 0.0 };
    let months = hits[0].len();
    let hit: Vec<Vec<f64>> = w.network.edges.iter().map(|e| if e.mode != Mode::Power || taken(e.a) || taken(e.b) { vec![0.0; months] } else { (0..months).map(|m| 0.6 * struck(e.a, m).max(struck(e.b, m))).collect() }).collect();
    let n = w.network.regions;
    for i in 0..w.network.edges.len() {
        let time = ni_economy::lanes::repair(w, i as u32).0;
        let e = &mut w.network.edges[i];
        let hit = &hit[i];
        let inland = e.a < n && e.b < n;
        if hit.iter().all(|x| *x <= 0.0) && !(inland && fire.part(e) > 0.0) { continue; }
        for hit in hit {
            let left = (e.damage - fire.broken(e)).max(0.0);
            e.damage -= ni_economy::lanes::mended(time, left, left);
            if inland { front::shell(&fire, e); }
            e.damage += hit * (1.0 - e.damage);
        }
    }
}

fn repair(w: &mut World, mend: f64) {
    let mut left = vec![];
    let mut bill: BTreeMap<CountryId, f64> = BTreeMap::new();
    for mut q in std::mem::take(&mut w.warfare.wrecks) {
        let (c, i) = w.region_loc[q.region.i()];
        let co = &mut w.countries[c.i()];
        let calm = calm(&co.regions[i as usize]);
        let Some(p) = co.econ.plants.iter_mut().find(|p| p.region == i && p.industry == q.industry && p.owner == q.firm) else { continue };
        let back = q.lost * mend * calm;
        *bill.entry(c).or_default() += back / (p.capacity + q.lost).max(1e-9);
        p.capacity += back;
        q.lost -= back;
        if q.lost > 0.01 * p.capacity { left.push(q); }
    }
    w.warfare.wrecks = left;
    for (c, x) in bill { let sum = (x * 2e-5).min(0.0008) * w.country(c).econ.m.gdp; spend(w.country_mut(c), sum); }
}

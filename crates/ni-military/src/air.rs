use crate::{arsenal::*, book::*, front};
use ni_core::prelude::*;
use std::collections::BTreeMap;

pub const POD: f64 = 45.0;

pub fn hosts(w: &World, c: CountryId, war: Option<usize>) -> Vec<CountryId> {
    w.country_ids().filter(|x| *x == c || [TreatyKind::BasingRights, TreatyKind::Alliance].into_iter().any(|k| w.diplomacy.treaty(c, *x, k)) || war.is_some_and(|i| { let q = &w.wars[i]; side_of(q, c).is_some() && side_of(q, c) == side_of(q, *x) })).collect()
}
pub fn fields(w: &World, c: CountryId, war: Option<usize>) -> Vec<RegionId> {
    hosts(w, c, war).into_iter().flat_map(|x| w.country(x).regions.iter().map(|r| r.id).collect::<Vec<_>>()).filter(|r| { let h = holder(w, *r); h == c || war.is_some_and(|i| side_of(&w.wars[i], h).is_some() && side_of(&w.wars[i], h) == side_of(&w.wars[i], c)) || war.is_none_or(|i| side_of(&w.wars[i], h).is_none()) && w.region(*r).occupied_by.is_none() }).collect()
}
pub fn focus(w: &World, war: usize, side: usize) -> (f64, f64) {
    let v: Vec<RegionId> = w.warfare.sectors.iter().filter(|s| s.war == war as u32).map(|s| s.ends[1 - side]).collect();
    let (us, foe) = (members(&w.wars[war], side)[0], members(&w.wars[war], 1 - side)[0]);
    if v.is_empty() {
        let c = w.region(w.country(us).capital);
        let r = w.country(foe).regions.iter().min_by(|p, q| km((p.lat, p.lon), (c.lat, c.lon)).total_cmp(&km((q.lat, q.lon), (c.lat, c.lon))).then(p.id.cmp(&q.id)));
        return r.map_or((0.0, 0.0), |r| (r.lat, r.lon));
    }
    let n = v.len() as f64;
    let first = w.region(v[0]).lon;
    v.iter().map(|r| w.region(*r)).fold((0.0, 0.0), |a, r| (a.0 + r.lat / n, a.1 + (first + (r.lon - first + 540.0).rem_euclid(360.0) - 180.0) / n))
}
fn main_war(w: &World, c: CountryId) -> Option<usize> { fights(w, c).max_by_key(|(i, x)| (members(x, side_of(x, c).unwrap_or(0))[0] == c, w.warfare.sectors.iter().filter(|s| s.war == *i as u32).count(), std::cmp::Reverse(*i))).map(|x| x.0) }

pub fn stretch(w: &World, b: &Book, c: &Country, x: &Wing, to: (f64, f64)) -> f64 {
    let r = w.region(x.base);
    let tank = c.forces.wings.iter().filter(|q| q.craft == Craft::Tanker).map(|q| q.planes * q.ready).sum::<f64>();
    let far = km((r.lat, r.lon), to);
    let reach = b.kit.roles[x.craft.i()].range * (1.0 + 0.9 * tank / (tank + 60.0)) + 250.0;
    let land = (1.3 - far / reach).clamp(0.0, 1.0);
    let decks: f64 = if matches!(x.craft, Craft::Fighter | Craft::Strike | Craft::Helicopter) { c.forces.fleets.iter().filter(|f| f.sea.is_some()).map(|f| f.ships[0] * f.ready).sum::<f64>() * POD } else { 0.0 };
    let all: f64 = c.forces.wings.iter().filter(|q| matches!(q.craft, Craft::Fighter | Craft::Strike | Craft::Helicopter)).map(|q| q.planes).sum::<f64>().max(1.0);
    land.max((decks / all).min(0.8))
}

pub fn station(w: &mut World, b: &Book) {
    let ids: Vec<CountryId> = w.country_ids().filter(|c| w.country(*c).forces.armed).collect();
    let threat: Vec<f64> = w.slots().map(|c| fights(w, c).flat_map(|(_, x)| members(x, 1 - side_of(x, c).unwrap_or(0)).iter()).map(|f| sam(w.country(*f))).sum()).collect();
    for c in ids {
        let war = main_war(w, c);
        let home: Vec<RegionId> = w.country(c).regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.id).collect();
        let Some(i) = war else {
            let cap = home.first().copied().unwrap_or(w.country(c).capital);
            let ok: std::collections::BTreeSet<RegionId> = home.iter().copied().collect();
            let f = &mut w.country_mut(c).forces;
            for x in &mut f.wings { x.war = None; if !x.manual { x.task = Sortie::Rest; } if !ok.contains(&x.base) && !x.manual { x.base = cap; } }
            continue;
        };
        let side = side_of(&w.wars[i], c).unwrap_or(0);
        let aim = focus(w, i, side);
        let mut v: Vec<(f64, RegionId)> = fields(w, c, war).into_iter().map(|r| { let q = w.region(r); (km((q.lat, q.lon), aim) + if q.occupied_by.is_some() { 400.0 } else { 0.0 } + 300.0 * q.damage, r) }).collect();
        v.sort_by(|a, z| a.0.total_cmp(&z.0).then(a.1.cmp(&z.1)));
        let land = w.warfare.sectors.iter().any(|s| s.war == i as u32);
        let lead = members(&w.wars[i], side)[0] == c;
        let staff = !w.country(c).forces.staff_off;
        let raids = w.warfare.campaigns.iter().any(|x| x.by == c && x.war == i as u32);
        let guard = threat[c.i()];
        let closed = police(w, c);
        let valid: std::collections::BTreeSet<RegionId> = v.iter().map(|x| x.1).collect();
        let f = &mut w.country_mut(c).forces;
        let mut seen = [0usize; 8];
        for x in &mut f.wings {
            let k = x.craft.i();
            seen[k] += 1;
            x.war = Some(i as u32);
            let keep = x.manual && valid.contains(&x.base);
            if !v.is_empty() && !keep {
                let spare = (seen[k] - 1) % v.len().min(4);
                let deep = matches!(x.craft, Craft::Bomber | Craft::Transport | Craft::Scout | Craft::Tanker);
                let near = b.kit.roles[k].range * 0.35;
                x.base = if deep { v.iter().find(|p| p.0 > near).or(v.last()).map(|p| p.1).unwrap_or(x.base) } else { v[spare].1 };
            }
            if x.manual || !staff { continue; }
            if closed > 0.3 && !matches!(x.craft, Craft::Transport | Craft::Tanker) { x.task = Sortie::Rest; continue; }
            x.task = match x.craft {
                Craft::Fighter => Sortie::Cover,
                Craft::Strike => match seen[k] % 4 { 1 | 3 if land => Sortie::Support, 2 if guard > 25.0 => Sortie::Suppress, 0 if raids => Sortie::Strategic, _ if raids && !land => Sortie::Strategic, _ => Sortie::Interdict },
                Craft::Bomber => if raids { Sortie::Strategic } else { Sortie::Interdict },
                Craft::Transport => Sortie::Lift, Craft::Scout => Sortie::Recon, Craft::Tanker => Sortie::Lift,
                Craft::Drone => if seen[k] % 2 == 0 { Sortie::Recon } else { Sortie::Support },
                Craft::Helicopter => Sortie::Support,
            };
            if !lead && x.craft == Craft::Bomber { x.task = Sortie::Rest; }
        }
    }
}

pub struct Theatre { pub force: [[f64; 9]; 2], pub count: [[f64; 9]; 2], pub sam: [f64; 2], pub calm: [f64; 2] }
pub fn theatre(w: &World, b: &Book, war: usize) -> Theatre {
    let x = &w.wars[war];
    let mut t = Theatre { force: [[0.0; 9]; 2], count: [[0.0; 9]; 2], sam: [0.0; 2], calm: [0.0; 2] };
    for s in 0..2 {
        let to = focus(w, war, s);
        for c in members(x, s) {
            let co = w.country(*c);
            let near = if *c == members(x, s)[0] { 1.0 } else { 0.35 * crate::staff::commit(w, x, s, *c, &w.warfare.sectors.iter().filter(|q| q.war == war as u32).map(|q| q.ends[s]).collect::<Vec<_>>()) };
            t.sam[s] += sam(co) * near;
            let grounded = 1.0 - 0.7 * police(w, *c);
            for q in co.forces.wings.iter().filter(|q| q.war == Some(war as u32) && q.task != Sortie::Rest) {
                let r = &b.kit.roles[q.craft.i()];
                let n = q.planes * q.ready * grounded * stretch(w, b, co, q, to) * if *c == members(x, s)[0] { 1.0 } else { 0.5 };
                let k = craft(co, q);
                let i = q.task.i();
                t.count[s][i] += n;
                t.force[s][i] += n * k * match q.task { Sortie::Cover => r.air, Sortie::Recon | Sortie::Lift => 1.0, _ => r.ground };
                if q.task != Sortie::Cover { t.force[s][Sortie::Cover.i()] += 0.2 * n * k * r.air; }
            }
        }
    }
    for s in 0..2 { let k = t.force[s][Sortie::Suppress.i()]; t.calm[s] = (k / (k + 0.7 * t.sam[1 - s] + 1.0)).min(0.75); }
    t
}

pub fn sky(mine: f64, theirs: f64, guns: f64) -> f64 { let p = |x: f64| x.max(0.0).powf(1.35); if mine <= 0.0 { 0.0 } else { p(mine) / (p(mine) + p(theirs) + p(1.6 * guns) + 0.5) } }

pub fn police(w: &World, c: CountryId) -> f64 {
    let Some(m) = w.orgs.mandated(c, "no_fly", w.date) else { return 0.0 };
    let own: f64 = w.country(c).forces.wings.iter().filter(|q| matches!(q.craft, Craft::Fighter | Craft::Strike)).map(|q| q.planes * age(q.year)).sum::<f64>() + sam(w.country(c));
    let guard: f64 = m.backers.iter().filter(|k| **k != c && apart_from(w, **k, c)).map(|k| { let x = w.country(*k); x.military.projection * x.forces.wings.iter().filter(|q| matches!(q.craft, Craft::Fighter | Craft::Strike)).map(|q| q.planes * q.ready * age(q.year)).sum::<f64>() * 0.2 }).sum();
    guard / (guard + own + 10.0)
}
fn apart_from(w: &World, k: CountryId, c: CountryId) -> bool { !fights(w, c).any(|(_, x)| side_of(x, k).is_some() && side_of(x, k) == side_of(x, c)) }
pub fn defy(w: &mut World, b: &Book) {
    for c in w.country_ids().collect::<Vec<_>>() {
        let Some(m) = w.orgs.mandated(c, "no_fly", w.date).cloned() else { continue };
        let guard = police(w, c);
        let f = &mut w.country_mut(c).forces;
        let up: f64 = f.wings.iter().filter(|q| !matches!(q.task, Sortie::Rest | Sortie::Lift)).map(|q| q.planes * q.ready).sum();
        if up < 5.0 { continue; }
        let mut worth = 0.0;
        let mut fallen = 0.0;
        for q in f.wings.iter_mut().filter(|q| !matches!(q.task, Sortie::Rest | Sortie::Lift)) { let n = q.planes * q.ready * 0.12 * guard; q.planes -= n; q.lost += n; fallen += n; worth += n * b.kit.roles[q.craft.i()].price; }
        dent(b, w.country_mut(c), worth);
        for k in w.country_ids().collect::<Vec<_>>() { if k != c { w.diplomacy.add_score(k, c, -1.5); } }
        if fallen >= 1.0 { w.emit(Event::new("military.no_fly", 48.0).country(c).cause(m.cause).args(args! {"country" => cref(c), "n" => fallen.round()})); }
    }
}
pub fn fly(w: &mut World, b: &Book, war: usize, dry: bool) {
    let t = theatre(w, b, war);
    let guns = [0, 1].map(|s| t.sam[s] * (1.0 - t.calm[1 - s]));
    let cover = [0, 1].map(|s| t.force[s][Sortie::Cover.i()]);
    let ids: Vec<usize> = (0..w.warfare.sectors.len()).filter(|i| w.warfare.sectors[*i].war == war as u32).collect();
    let need: Vec<f64> = ids.iter().map(|i| { let s = &w.warfare.sectors[*i]; s.km.sqrt() * (1.0 + if s.battle.is_some() { 1.2 } else { 0.0 } + if s.posture.contains(&Posture::Attack) { 0.8 } else { 0.0 }) }).collect();
    let sum: f64 = need.iter().sum::<f64>().max(1e-9);
    let mut local = vec![[0.0f64; 2]; ids.len()];
    let at: BTreeMap<u32, usize> = ids.iter().enumerate().map(|(k, i)| (w.warfare.sectors[*i].id, k)).collect();
    for s in 0..2 { for c in members(&w.wars[war], s) { let co = w.country(*c); for u in &co.forces.units { if let Some(k) = u.sector.and_then(|q| at.get(&q)) { local[*k][s] += u.gear[4] * age(u.year[4]) * u.org; } } } }
    for (k, i) in ids.iter().enumerate() {
        let part = need[k] / sum;
        let mut now = [0.0; 2];
        let mut air = [0.0; 2];
        let mut eyes = [0.0; 2];
        for s in 0..2 {
            let g = (0.75 * local[k][1 - s] + 0.25 * guns[1 - s] * part) * (1.0 - t.calm[s]);
            now[s] = sky(cover[s] * part, cover[1 - s] * part, g);
            let load = t.force[s][Sortie::Support.i()] * part * (0.2 + 0.8 * now[s]);
            air[s] = now[s].powf(0.6) * load / (load + 0.18 * w.warfare.sectors[*i].km + 2.0);
            let see = t.force[s][Sortie::Recon.i()];
            eyes[s] = see / (see + 15.0) * (0.35 + 0.65 * now[s]);
        }
        let q = &mut w.warfare.sectors[*i];
        for s in 0..2 { q.sky[s] += (now[s] - q.sky[s]) * 0.6; q.air[s] += (air[s] - q.air[s]) * 0.6; q.eyes[s] = eyes[s]; }
    }
    if dry { return; }
    interdict(w, b, war, &t, &guns);
    toll(w, b, war, &t, &guns);
}

fn interdict(w: &mut World, b: &Book, war: usize, t: &Theatre, guns: &[f64; 2]) {
    let n = w.network.regions;
    for s in 0..2 {
        let force = t.force[s][Sortie::Interdict.i()];
        if force < 1.0 { continue; }
        let free = sky(t.force[s][1], t.force[1 - s][1], guns[1 - s]);
        let rear: Vec<u16> = { let mut v: Vec<u16> = w.warfare.sectors.iter().filter(|q| q.war == war as u32).map(|q| q.ends[1 - s].0).collect(); v.sort(); v.dedup(); v };
        if rear.is_empty() { continue; }
        let smart: f64 = members(&w.wars[war], s).iter().map(|c| w.country(*c).forces.stores[Store::Guided.i()]).sum::<f64>();
        let bombs = force * 10.0;
        let precise = 0.4 + 0.6 * (smart / bombs.max(1.0)).min(1.0);
        let hit = (force * (0.15 + 0.85 * free) * precise / (force * 0.5 + 28.0 * rear.len() as f64)).min(1.0) * 0.16;
        for c in members(&w.wars[war], s).clone() { use_up(w.country_mut(c), Store::Guided, bombs * 0.5); }
        for e in &mut w.network.edges { if matches!(e.mode, Mode::Rail | Mode::Road) && e.a < n && e.b < n && (rear.contains(&e.a) || rear.contains(&e.b)) { e.damage = (e.damage + hit * (1.0 - e.damage)).min(0.85); } }
        let through = bombs * (0.15 + 0.85 * free) * b.field.harm.bomb / rear.len() as f64;
        for r in rear { front::bomb(w, &b.field.harm, war, RegionId(r), through); }
    }
}
pub fn use_up(c: &mut Country, k: Store, n: f64) -> f64 { let i = k.i(); let q = n.clamp(0.0, c.forces.stores[i]); c.forces.stores[i] -= q; c.forces.used[i] += q; q }

fn toll(w: &mut World, b: &Book, war: usize, t: &Theatre, guns: &[f64; 2]) {
    let x = w.wars[war].clone();
    for s in 0..2 {
        let to = focus(w, war, s);
        let busy: f64 = t.count[s].iter().sum::<f64>().max(1.0);
        let foe_air = t.force[1 - s][1] / (t.force[1 - s][1] + t.force[s][1] + 1.0);
        let foe_guns = guns[1 - s] / (guns[1 - s] + 0.9 * busy + 5.0);
        let mut fallen = [0.0f64; 2];
        for c in members(&x, s).clone() {
            let far: Vec<f64> = { let co = w.country(c); co.forces.wings.iter().map(|q| if q.war == Some(war as u32) { stretch(w, b, co, q, to) } else { 0.0 }).collect() };
            let c = w.country_mut(c);
            let mut worth = 0.0;
            for (q, far) in c.forces.wings.iter_mut().zip(far) {
                if q.task == Sortie::Rest || far <= 0.0 { continue; }
                let r = &b.kit.roles[q.craft.i()];
                let (up, down) = match q.task { Sortie::Cover => (1.0, 0.25), Sortie::Support => (0.8, 1.0), Sortie::Suppress => (0.8, 1.5), Sortie::Interdict | Sortie::Strategic => (0.9, 0.9), Sortie::Recon => (0.5, 0.5), Sortie::Naval => (0.6, 0.3), _ => (0.2, 0.05) };
                let shy = 1.0 - 0.6 * (0.5 * foe_air + 0.5 * foe_guns);
                let rate = (r.risk * shy * far * q.ready * (0.034 * foe_air * up + 0.085 * foe_guns * down) / age(q.year).clamp(0.5, 1.8)).min(0.35);
                let lost = q.planes * rate;
                q.planes -= lost;
                q.lost += lost;
                if q.craft != Craft::Drone { q.pilots -= 0.35 * rate * q.pilots; }
                worth += lost * r.price;
                fallen[usize::from(q.craft == Craft::Drone)] += lost;
            }
            use_up(c, Store::Interceptors, t.count[1 - s].iter().sum::<f64>() * 0.03 * (sam(c) / (sam(c) + 60.0)));
            dent(b, c, worth);
        }
        if fallen[0] >= 12.0 {
            let (me, foe) = (members(&x, s)[0], members(&x, 1 - s)[0]);
            w.emit(Event::new("military.air_losses", 34.0 + (fallen[0]).sqrt()).country(me).country(foe).cause(x.cause).args(args! {"country" => cref(me), "foe" => cref(foe), "n" => fallen[0].round()}));
        }
    }
}

use crate::{air, arsenal::*, book::*, front, staff};
use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct Coasts { pub touch: Vec<(u32, RegionId, u16)>, pub links: Vec<(u32, u16, u16)> }
pub fn coasts(w: &World) -> Coasts {
    let n = w.network.regions;
    let mut c = Coasts { touch: vec![], links: vec![] };
    for (i, e) in w.network.edges.iter().enumerate().filter(|(_, e)| e.mode == Mode::Sea) {
        match (e.a >= n, e.b >= n) { (true, true) => c.links.push((i as u32, e.a, e.b)), (false, true) => c.touch.push((i as u32, RegionId(e.a), e.b)), (true, false) => c.touch.push((i as u32, RegionId(e.b), e.a)), _ => {} }
    }
    c
}

pub fn barred(w: &World, c: CountryId, g: &Gate) -> bool { g.by != c && match g.mode { Passage::Open => false, Passage::Closed => !ally(w, g.by, c), Passage::Warships => fights(w, c).next().is_some() } }
fn ally(w: &World, a: CountryId, c: CountryId) -> bool { w.diplomacy.treaty(a, c, TreatyKind::Alliance) || fights(w, a).any(|(_, x)| side_of(x, a) == side_of(x, c)) }

fn sail(w: &World, b: &Book, g: &Coasts, c: CountryId, from: RegionId) -> BTreeMap<u16, u32> {
    let foes: BTreeSet<CountryId> = fights(w, c).flat_map(|(_, x)| members(x, 1 - side_of(x, c).unwrap_or(0)).iter().copied()).collect();
    let shores = |s: &crate::kit::Strait| !s.keys.is_empty() && s.keys.iter().all(|k| foes.contains(k));
    let shut: BTreeSet<[u16; 2]> = b.kit.straits.iter().filter(|s| shores(s)).map(|s| s.seas).chain(w.warfare.gates.iter().filter(|q| barred(w, c, q)).filter_map(|q| b.kit.straits.iter().find(|s| s.id == q.id)).map(|s| s.seas)).collect();
    let mut seen: BTreeMap<u16, u32> = g.touch.iter().filter(|t| t.1 == from).map(|t| (t.2, 0)).collect();
    let mut line: VecDeque<u16> = seen.keys().copied().collect();
    while let Some(x) = line.pop_front() {
        let d = seen[&x];
        for (_, p, q) in &g.links {
            let y = if *p == x { *q } else if *q == x { *p } else { continue };
            if seen.contains_key(&y) || shut.contains(&[*p, *q]) || shut.contains(&[*q, *p]) { continue; }
            seen.insert(y, d + 1);
            line.push_back(y);
        }
    }
    seen
}
pub fn ways(w: &World, b: &Book, c: CountryId, f: &Fleet) -> Vec<u16> { let deep = blue(f); sail(w, b, &coasts(w), c, f.port).into_iter().filter(|x| deep || x.1 <= 1).map(|x| x.0).collect() }
fn blue(f: &Fleet) -> bool { f.ships[0] + f.ships[1] + f.ships[2] + f.ships[3] + f.ships[4] > 0.4 }

fn within(w: &World, b: &Book, g: &Coasts, war: usize) -> BTreeMap<u16, [f64; 2]> {
    let mut out: BTreeMap<u16, [f64; 2]> = BTreeMap::new();
    for s in 0..2 { for c in members(&w.wars[war], s) { let co = w.country(*c); for f in &co.forces.fleets {
        let (deep, power) = (blue(f), hulls(b, co, f, false) + 0.5 * hulls(b, co, f, true));
        for (z, d) in sail(w, b, g, *c, f.port) { if deep || d <= 1 { out.entry(z).or_default()[s] += power / (1.0 + d as f64); } }
    } } }
    out
}
pub fn deploy(w: &mut World, b: &Book, g: &Coasts) {
    let fighting: Vec<CountryId> = w.country_ids().filter(|c| fights(w, *c).next().is_some()).collect();
    for c in w.country_ids().collect::<Vec<_>>() { if !fighting.contains(&c) { let f = &mut w.country_mut(c).forces; for x in &mut f.fleets { x.war = None; if !x.manual { x.sea = None; x.mission = SeaTask::Port; } } } }
    let near: BTreeMap<usize, BTreeMap<u16, [f64; 2]>> = (0..w.wars.len()).filter(|i| w.wars[*i].until.is_none()).map(|i| (i, within(w, b, g, i))).collect();
    for c in fighting {
        if w.country(c).forces.fleets.is_empty() { continue; }
        let mut spots: Vec<(usize, u16, f64, bool)> = vec![];
        for (i, x) in fights(w, c) {
            let s = side_of(x, c).unwrap_or(0);
            let lead = if members(x, s)[0] == c { 1.0 } else { 0.4 };
            let mut m: BTreeMap<u16, (f64, bool)> = BTreeMap::new();
            for (_, r, z) in &g.touch {
                let h = holder(w, *r);
                if h == c { m.entry(*z).or_default().0 = m.get(z).map_or(0.0, |v| v.0).max(0.45); }
                else if side_of(x, h) == Some(1 - s) { let e = m.entry(*z).or_default(); e.1 = true; e.0 += if e.0 < 0.9 { 0.9 } else { 0.05 }; }
            }
            for q in w.warfare.sectors.iter().filter(|q| q.war == i as u32 && q.sea) { for (_, r, z) in &g.touch { if q.ends.contains(r) { m.entry(*z).or_default().0 += 0.1; } } }
            for (z, (v, foe)) in m {
                let known = w.warfare.waters.iter().find(|q| q.war == i as u32 && q.sea == z);
                let able = near[&i].get(&z).map_or(0.0, |p| { let k = p.map(|x| x.powf(1.4)); k[s] / (k[0] + k[1] + 1.5) });
                let grip = known.map_or(able, |q| q.control[s].min(able.max(0.35)));
                let risk = if grip < 0.35 && v >= 0.8 { 0.35 } else { 0.0 };
                let (danger, spare) = (known.map_or(0.0, |q| q.control[1 - s]), known.map_or(0.0, |q| ((q.control[s] - 0.75) / 0.25).clamp(0.0, 1.0)));
                let need = if foe { -0.3 * spare } else { 0.5 * danger };
                spots.push((i, z, (v - risk + need) * lead, foe));
            }
        }
        let staff = !w.country(c).forces.staff_off;
        let ways: Vec<BTreeMap<u16, u32>> = w.country(c).forces.fleets.iter().map(|f| sail(w, b, g, c, f.port)).collect();
        let grip: BTreeMap<(usize, u16), f64> = w.warfare.waters.iter().filter_map(|q| side_of(&w.wars[q.war as usize], c).map(|s| ((q.war as usize, q.sea), q.control[s]))).collect();
        let shore: BTreeSet<u16> = w.warfare.sectors.iter().filter(|q| q.sea).flat_map(|q| g.touch.iter().filter(move |t| q.ends.contains(&t.1)).map(|t| t.2)).collect();
        let mut load: BTreeMap<u16, f64> = BTreeMap::new();
        for (f, way) in w.country_mut(c).forces.fleets.iter_mut().zip(ways) {
            if f.manual { if f.sea.is_some_and(|z| way.contains_key(&z)) { f.war = spots.iter().find(|p| Some(p.1) == f.sea).map(|p| p.0 as u32); continue; } if f.sea.is_none() { continue; } f.manual = false; }
            if !staff { continue; }
            let deep = blue(f);
            let best = spots.iter().filter_map(|p| { let d = *way.get(&p.1)?; (deep || d <= 1).then(|| (p.2 - 0.07 * d as f64 - 0.12 * load.get(&p.1).copied().unwrap_or(0.0), p)) }).max_by(|a, z| a.0.total_cmp(&z.0).then(z.1.1.cmp(&a.1.1)));
            let Some((v, p)) = best.filter(|q| q.0 > 0.05) else { f.sea = None; f.mission = SeaTask::Port; f.war = None; continue };
            let _ = v;
            *load.entry(p.1).or_default() += 1.0;
            f.sea = Some(p.1);
            f.war = Some(p.0 as u32);
            let hold = grip.get(&(p.0, p.1)).copied().unwrap_or(0.0);
            let subs = f.ships[1] * 3.0 + f.ships[2] > f.ships[0] * 6.0 + f.ships[3] * 1.5;
            f.mission = if shore.contains(&p.1) { SeaTask::Assault } else if p.3 && hold > 0.55 { SeaTask::Blockade } else if subs { SeaTask::Hunt } else if p.3 { SeaTask::Patrol } else { SeaTask::Convoy };
        }
    }
}

pub fn fight(w: &mut World, b: &Book, g: &Coasts, dry: bool) {
    let live: Vec<usize> = (0..w.wars.len()).filter(|i| w.wars[*i].until.is_none()).collect();
    let mut waters = vec![];
    for i in &live {
        let x = &w.wars[*i];
        let mut set: BTreeSet<u16> = BTreeSet::new();
        for s in 0..2 { for c in members(x, s) { for f in &w.country(*c).forces.fleets { if f.war == Some(*i as u32) { set.extend(f.sea); } } } }
        let leads = [x.attackers[0], x.defenders[0]];
        for (_, r, z) in &g.touch { if leads.contains(&w.region_loc[r.i()].0) { set.insert(*z); } }
        let t = air::theatre(w, b, *i);
        for z in set {
            let mut q = Water { war: *i as u32, sea: z, ..Default::default() };
            let near: Vec<RegionId> = g.touch.iter().filter(|p| p.2 == z).map(|p| p.1).collect();
            for s in 0..2 {
                for c in members(x, s) {
                    let co = w.country(*c);
                    for f in co.forces.fleets.iter().filter(|f| f.sea == Some(z)) { q.power[s] += hulls(b, co, f, false); q.under[s] += hulls(b, co, f, true); }
                    let mine = near.iter().filter(|r| holder(w, **r) == *c).count() as f64;
                    if mine > 0.0 { q.power[s] += 0.25 * (sam(co) / 60.0).sqrt() + 0.4 * (co.forces.stores[0] / 100.0).sqrt() * age(co.tech.year("missiles")); }
                }
                let reach = near.iter().map(|r| { let p = w.region(*r); let f = air::focus(w, *i, s); km((p.lat, p.lon), f) }).fold(f64::MAX, f64::min);
                let part = (1.2 - reach / 2500.0).clamp(0.0, 1.0);
                q.air[s] = part * (0.05 * t.force[s][Sortie::Cover.i()] + 0.12 * t.force[s][Sortie::Naval.i()] + 0.02 * (t.force[s][Sortie::Interdict.i()] + t.force[s][Sortie::Strategic.i()]));
            }
            let all = [0, 1].map(|s| (q.power[s] + 0.5 * q.under[s] + q.air[s]).powf(1.4));
            for s in 0..2 { q.control[s] = all[s] / (all[0] + all[1] + 1.5); }
            waters.push(q);
        }
    }
    for q in waters.iter().filter(|_| !dry) {
        let x = w.wars[q.war as usize].clone();
        let sum = [0, 1].map(|s| q.power[s] + 0.5 * q.under[s] + q.air[s]);
        for s in 0..2 {
            let threat = sum[1 - s] / (sum[0] + sum[1] + 6.0);
            if threat <= 0.02 { continue; }
            let mut sunk = [0.0; 6];
            for c in members(&x, s).clone() {
                let c = w.country_mut(c);
                let mut worth = 0.0;
                for f in c.forces.fleets.iter_mut().filter(|f| f.sea == Some(q.sea) && f.war == Some(q.war)) {
                    let bold = match f.mission { SeaTask::Assault => 1.4, SeaTask::Blockade | SeaTask::Hunt => 1.0, SeaTask::Patrol => 0.9, _ => 0.6 };
                    for i in 0..6 {
                        let hide = [0.45, 0.35, 0.5, 1.0, 1.1, 1.3][i];
                        let lost = f.ships[i] * (0.055 * threat.powf(1.5) * bold * hide / age(f.year).clamp(0.6, 1.6)).min(0.3);
                        f.ships[i] -= lost;
                        f.lost[i] += lost;
                        sunk[i] += lost;
                        worth += lost * b.kit.ships[i].price * 0.5;
                    }
                }
                dent(b, c, worth);
            }
            let big = sunk[0] * 4.0 + sunk[1] + sunk[2] + sunk[3] + 0.5 * sunk[4];
            if big >= 1.5 { let (me, foe) = (members(&x, s)[0], members(&x, 1 - s)[0]); w.emit(Event::new("military.naval_losses", 38.0 + big.min(20.0)).country(me).country(foe).cause(x.cause).args(args! {"country" => cref(me), "foe" => cref(foe), "n" => sunk.iter().sum::<f64>().round().max(1.0), "sea" => format!("#sea.{}", b.kit.seas.get((q.sea - w.network.regions) as usize).map_or("unknown", |s| s))})); }
        }
    }
    w.warfare.waters = waters;
}

fn lift_cuts(w: &mut World) {
    for (e, k) in std::mem::take(&mut w.warfare.cuts) { if let Some(x) = w.network.edges.get_mut(e as usize).filter(|x| x.mode == Mode::Sea) { x.damage = (x.damage - k).max(0.0); } }
}
fn cut(w: &mut World, e: u32, level: f64) {
    let Some(x) = w.network.edges.get_mut(e as usize) else { return };
    let add = (1.0 - x.damage) * level.clamp(0.0, 0.97);
    if add < 0.01 { return; }
    x.damage += add;
    *w.warfare.cuts.entry(e).or_default() += add;
}

pub fn blockade(w: &mut World, b: &Book, g: &Coasts, dry: bool) {
    let old = std::mem::take(&mut w.warfare.sieges);
    let mut edges: BTreeMap<u32, f64> = BTreeMap::new();
    let mut sieges: Vec<Siege> = vec![];
    for i in 0..w.wars.len() {
        if w.wars[i].until.is_some() { continue; }
        let x = &w.wars[i];
        for s in 0..2 {
            let by = members(x, s)[0];
            for c in members(x, 1 - s) {
                let (mut shut, mut all) = (0.0, 0.0);
                let elsewhere = members(x, s).iter().flat_map(|m| w.country(*m).forces.fleets.iter()).any(|f| f.war == Some(i as u32) && matches!(f.mission, SeaTask::Blockade | SeaTask::Assault) && g.touch.iter().any(|t| Some(t.2) == f.sea && w.region_loc[t.1.i()].0 == *c));
                for (e, r, z) in g.touch.iter().filter(|t| w.region_loc[t.1.i()].0 == *c && side_of(x, holder(w, t.1)) != Some(s)) {
                    let cap = w.network.edges[*e as usize].capacity.max(1.0);
                    all += cap;
                    let Some(q) = w.warfare.waters.iter().find(|q| q.war == i as u32 && q.sea == *z) else { continue };
                    let fleets = || members(x, s).iter().flat_map(|m| w.country(*m).forces.fleets.iter()).filter(|f| f.sea == Some(*z) && f.war == Some(i as u32));
                    let will = if fleets().any(|f| f.mission == SeaTask::Blockade) { 1.0 } else if fleets().any(|f| f.mission == SeaTask::Assault) { 0.7 } else if q.control[s] > 0.8 && elsewhere { 0.6 } else { 0.0 };
                    let guard: f64 = members(x, 1 - s).iter().map(|m| { let co = w.country(*m); co.forces.fleets.iter().filter(|f| f.sea == Some(*z)).map(|f| f.ready * f.ships.iter().zip(&b.kit.ships).map(|(n, k)| n * k.guard).sum::<f64>() * if f.mission == SeaTask::Convoy { 1.4 } else { 1.0 }).sum::<f64>() }).sum();
                    let surface: f64 = q.power[s].max(0.1);
                    let shore: f64 = members(x, 1 - s).iter().map(|m| { let co = w.country(*m); if w.region_loc[r.i()].0 != *m { 0.0 } else { 1.2 * (co.forces.stores[0] / 10.0).sqrt() + 1.2 * (co.forces.stores[2] / 100.0).sqrt() } }).fold(0.0, f64::max);
                    let deny = shore.powi(2) / (shore.powi(2) + (0.3 * surface).powi(2));
                    let raid = if fleets().any(|f| matches!(f.mission, SeaTask::Hunt | SeaTask::Blockade)) { 0.4 * q.under[s] / (q.under[s] + 0.8 * guard + 0.5 * q.under[1 - s] + q.air[1 - s] + 6.0) * (1.0 - 0.6 * deny) } else { 0.0 };
                    let level = (will * ((q.control[s] - 0.45) / 0.4).clamp(0.0, 1.0) * 0.9 * (1.0 - deny)).max(raid);
                    if level < 0.03 { continue; }
                    shut += cap * level;
                    let k = edges.entry(*e).or_default();
                    *k = 1.0 - (1.0 - *k) * (1.0 - level);
                }
                let level = shut / f64::max(all, 1e-9);
                if level > 0.03 { let since = old.iter().find(|o| o.war == i as u32 && o.country == *c && o.level > 0.03).map_or(w.date, |o| o.since); sieges.push(Siege { war: i as u32, country: *c, by, level, since }); }
            }
        }
    }
    for q in &sieges {
        let was = old.iter().find(|o| o.war == q.war && o.country == q.country).map_or(0.0, |o| o.level);
        let cause = w.wars[q.war as usize].cause;
        if q.level > 0.5 && was <= 0.5 && !dry { w.emit(Event::new("military.blockade", 66.0).country(q.by).country(q.country).cause(cause).args(args! {"by" => cref(q.by), "country" => cref(q.country), "level" => (q.level * 100.0).round()})); w.impact(cref(q.country), -0.25, 0.0, cause); }
    }
    for o in &old { if o.level > 0.5 && !sieges.iter().any(|q| q.country == o.country && q.level > 0.35) { let cause = w.wars[o.war as usize].cause; w.emit(Event::new("military.blockade_broken", 50.0).country(o.country).country(o.by).cause(cause).args(args! {"by" => cref(o.by), "country" => cref(o.country)})); } }
    for q in b.kit.straits.iter() {
        let Some(m) = w.warfare.gates.iter().find(|x| x.id == q.id) else { continue };
        let level = match m.mode { Passage::Closed => 0.96, _ => 0.0 };
        for (e, p, z) in &g.links { if q.seas == [*p, *z] || q.seas == [*z, *p] { edges.insert(*e, level); } }
    }
    for (e, k) in edges { cut(w, e, k); }
    for i in 0..w.warfare.sectors.len() {
        let q = w.warfare.sectors[i].clone();
        let x = &w.wars[q.war as usize];
        let level = [0, 1].map(|s| if q.sea { 1.0 - control(w, g, q.war as usize, s, q.ends) } else { let lead = members(x, s)[0]; sieges.iter().filter(|k| k.war == q.war && k.country == lead).map(|k| k.level).fold(0.0, f64::max) });
        let sea = q.sea;
        w.warfare.sectors[i].blockade = if sea { let far = |s: usize| w.region_loc[q.ends[s].i()].0 == holder(w, q.ends[s]) && !w.warfare.gains.contains_key(&q.ends[s]); [0, 1].map(|s| if far(s) && far(1 - s) { level[s] } else if far(s) { 0.0 } else { level[s] }) } else { level };
    }
    if !dry { for q in &sieges { let f = &mut w.country_mut(q.country).forces; f.fuel *= 1.0 - 0.09 * q.level; f.ammo = (f.ammo - 0.45 * q.level * f.ammo_made).max(0.0); } }
    w.warfare.sieges = sieges;
}
pub fn control(w: &World, g: &Coasts, war: usize, side: usize, ends: [RegionId; 2]) -> f64 {
    let v: Vec<&Water> = w.warfare.waters.iter().filter(|q| q.war == war as u32 && g.touch.iter().any(|t| t.2 == q.sea && t.1 == ends[1 - side])).collect();
    if v.is_empty() { return 0.0; }
    let sum = [0, 1].map(|s| (v.iter().map(|q| q.power[s] + 0.5 * q.under[s]).sum::<f64>() + v.iter().map(|q| q.air[s]).fold(0.0, f64::max)).powf(1.4));
    sum[side] / (sum[0] + sum[1] + 1.5)
}

pub fn gates(w: &mut World, b: &Book, g: &Coasts) {
    for q in w.warfare.gates.clone() {
        let Some(s) = b.kit.straits.iter().find(|s| s.id == q.id) else { continue };
        let broken = fights(w, q.by).any(|(i, x)| { let k = side_of(x, q.by).unwrap_or(0); w.warfare.waters.iter().any(|z| z.war == i as u32 && s.seas.contains(&z.sea) && z.control[1 - k] > 0.72) });
        let bored = if q.mode == Passage::Warships { !w.wars.iter().any(|x| x.until.is_none()) } else { fights(w, q.by).next().is_none() && w.date.months_since(q.since) >= 12 };
        if broken || bored {
            w.warfare.gates.retain(|x| x.id != q.id);
            if q.mode == Passage::Closed { w.emit(Event::new("military.strait_open", 58.0).country(q.by).cause(q.cause).args(args! {"country" => cref(q.by), "strait" => format!("#strait.{}", q.id), "how" => if broken { "#strait.forced" } else { "#strait.lifted" }})); }
        }
    }
    let _ = g;
}

pub fn month(w: &mut World, b: &Book, dry: bool) {
    lift_cuts(w);
    let live = w.wars.iter().any(|x| x.until.is_none());
    if !live && w.warfare.gates.is_empty() {
        w.warfare.waters.clear();
        w.warfare.sieges.clear();
        for c in &mut w.countries { for f in &mut c.forces.fleets { f.war = None; if !f.manual { f.sea = None; f.mission = SeaTask::Port; } } }
        return;
    }
    let g = coasts(w);
    gates(w, b, &g);
    deploy(w, b, &g);
    fight(w, b, &g, dry);
    blockade(w, b, &g, dry);
    if !dry { widen(w); }
}
fn widen(w: &mut World) {
    let list: Vec<(RegionId, usize, f64)> = w.warfare.sectors.iter().filter(|q| q.sea).filter_map(|q| {
        let s = (0..2).find(|s| w.warfare.gains.get(&q.ends[1 - s]).is_some_and(|h| h.side as usize == *s))?;
        let hold = (q.power[s] / q.power[1 - s].max(0.1)).min(1.2);
        Some((q.ends[1 - s], s, 0.02 * ((0.4 - q.blockade[s]) / 0.4).clamp(0.0, 1.0) * ((q.sky[s] - 0.4) / 0.6).clamp(0.0, 1.0) * ((hold - 0.4) / 0.6).clamp(0.0, 1.0)))
    }).collect();
    for (r, s, x) in list { if let Some(h) = w.warfare.gains.get_mut(&r) { if h.side as usize == s && h.share < 0.3 { h.share += x; } } }
}

pub struct Crossing { pub control: f64, pub sky: f64, pub wave: f64, pub guard: f64, pub odds: f64 }
pub fn crossing(w: &World, b: &Book, war: usize, side: usize, r: RegionId) -> Crossing {
    let g = coasts(w);
    let x = &w.wars[war];
    let me = members(x, side)[0];
    let ends = if side == 0 { [RegionId(0), r] } else { [r, RegionId(0)] };
    let control = control(w, &g, war, side, ends);
    let t = air::theatre(w, b, war);
    let sky = air::sky(t.force[side][1], t.force[1 - side][1], t.sam[1 - side] * (1.0 - t.calm[side]));
    let wave: f64 = members(x, side).iter().map(|c| lift(b, w.country(*c)) * if *c == me { 1.0 } else { 0.3 }).sum();
    let guard: f64 = members(x, 1 - side).iter().flat_map(|c| w.country(*c).forces.units.iter()).map(|u| if u.region == r { u.men * 0.3 } else { u.men * 0.03 }).sum::<f64>().max(1500.0);
    let v = 3.5 * (control - 0.6) + 2.0 * (sky - 0.5) + 0.7 * (wave / (0.55 * guard)).max(0.02).ln().clamp(-3.0, 1.6) - 0.3;
    Crossing { control, sky, wave, guard, odds: 1.0 / (1.0 + (-1.6 * v).exp()) }
}
fn ashore(w: &mut World, war: usize, side: usize, r: RegionId, wave: f64) {
    let Some(id) = w.warfare.sectors.last().map(|s| s.id) else { return };
    let me = members(&w.wars[war], side)[0];
    let today = w.date;
    let Some(base) = w.warfare.sectors.last().map(|s| s.ends[side]) else { return };
    let here: Vec<f64> = w.country(me).forces.units.iter().map(|u| apart(w, u.region, r)).collect();
    let f = &mut w.country_mut(me).forces;
    let rank = |a: Arm| match a { Arm::Marine => 0, Arm::Airborne => 1, Arm::Mechanized => 2, Arm::Infantry => 3, _ => 4 };
    let mut v: Vec<usize> = (0..f.units.len()).filter(|i| { let u = &f.units[*i]; u.battle.is_none() && matches!(u.duty, Duty::Reserve | Duty::Moving) && !u.manual && u.org > 0.4 && rank(u.arm) < 4 }).collect();
    v.sort_by(|a, z| rank(f.units[*a].arm).cmp(&rank(f.units[*z].arm)).then(here[*a].total_cmp(&here[*z])).then(a.cmp(z)));
    let mut sum = 0.0;
    for i in v {
        if sum > 0.0 && sum + 0.5 * f.units[i].men > wave { break; }
        sum += f.units[i].men;
        staff::send(&mut f.units[i], id, base, 0.0);
    }
    if let Some(s) = w.warfare.sectors.last_mut() { s.landed = Some(today); }
    let hold = w.warfare.gains.entry(r).or_insert(Hold { war: war as u32, side: side as u8, share: 0.0 });
    if hold.side as usize == side { hold.share = hold.share.max(0.04); }
}
pub fn assault(w: &mut World, ctx: &Ctx, b: &Book, war: usize, side: usize, r: RegionId, cause: CauseId) -> bool {
    let c = crossing(w, b, war, side, r);
    let me = members(&w.wars[war], side)[0];
    let foe = holder(w, r);
    let ok = ctx.rng("military.landing", (me.0 as u64) << 16 | r.0 as u64).chance(c.odds);
    let part = ((1.0 - c.control) * if ok { 0.3 } else { 0.55 } + if ok { 0.02 } else { 0.15 }).min(0.7);
    let lost = c.wave * part;
    let men: f64 = w.country(me).forces.units.iter().filter(|u| u.battle.is_none() && matches!(u.arm, Arm::Marine | Arm::Airborne | Arm::Mechanized | Arm::Infantry)).map(|u| u.men).sum::<f64>().max(1.0);
    let k = (lost / men).min(0.6);
    for u in w.country_mut(me).forces.units.iter_mut().filter(|u| u.battle.is_none() && matches!(u.arm, Arm::Marine | Arm::Airborne | Arm::Mechanized | Arm::Infantry)) { u.men *= 1.0 - k; }
    for f in w.country_mut(me).forces.fleets.iter_mut() { let q = f.ships[4] * part * 0.5; f.ships[4] -= q; f.lost[4] += q; }
    front::casualties(w, b.home, war, side, me, r, k * men);
    let today = w.date;
    w.warfare.tries.retain(|t| today.months_since(t.2) < 24);
    if ok && staff::land(w, war, side, r) {
        ashore(w, war, side, r, c.wave - lost);
        if let Some(s) = w.warfare.sectors.last_mut() { s.posture[side] = Posture::Attack; s.landed = Some(today); s.air = [0.0; 2]; s.sky[side] = c.sky; }
        return true;
    }
    w.warfare.tries.push((war as u32, side as u8, today));
    w.emit(Event::new("military.landing_failed", 70.0).country(me).country(foe).region(r).cause(cause).args(args! {"country" => cref(me), "region" => EntityRef::Region(r), "losses" => lost.round()}));
    false
}

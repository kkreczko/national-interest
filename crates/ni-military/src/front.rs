use crate::{book::*, supply, wear};
use ni_core::prelude::*;
use std::collections::BTreeSet;

pub const BIG: f64 = 45_000.0;

pub fn rebuild(w: &mut World, b: &Book) {
    lines(w, b);
    let live: Vec<usize> = (0..w.wars.len()).filter(|i| w.wars[*i].until.is_none()).collect();
    let mut keep = vec![];
    for i in &live {
        let x = &w.wars[*i];
        let mut pairs: Vec<([RegionId; 2], f64, f64, f64, bool)> = vec![];
        for m in x.attackers.iter().chain(&x.defenders) {
            for r in &w.country(*m).regions {
                if side_of(x, holder(w, r.id)) != Some(0) { continue; }
                for y in &b.borders[r.id.i()] { if side_of(x, holder(w, y.to)) == Some(1) { pairs.push(([r.id, y.to], y.km, y.river, y.climb, false)); } }
            }
        }
        for s in w.warfare.sectors.iter().filter(|s| s.war == *i as u32 && s.sea && s.ends.iter().any(|r| w.warfare.gains.get(r).is_some_and(|h| h.war == s.war))) {
            if side_of(x, holder(w, s.ends[0])) == Some(0) && side_of(x, holder(w, s.ends[1])) == Some(1) { pairs.push((s.ends, 45.0, 0.0, s.hills, true)); }
        }
        pairs.sort_by_key(|p| p.0);
        pairs.dedup_by_key(|p| p.0);
        for (ends, km, river, hills, sea) in pairs {
            let old = w.warfare.sectors.iter().find(|s| s.war == *i as u32 && s.ends == ends).cloned();
            let wide = if sea { ends.iter().filter_map(|r| w.warfare.gains.get(r).map(|g| (g.share * size(w, *r)).sqrt() * 1.8)).fold(45.0, f64::max).min(600.0) } else { km };
            let old = old.map(|s| Sector { km: wide, ..s });
            keep.push(old.unwrap_or_else(|| Sector { id: 0, war: *i as u32, ends, km, river, hills, sea, ..Default::default() }));
        }
    }
    for s in &mut keep { if s.id == 0 { s.id = w.warfare.id(); } }
    let ids: BTreeSet<u32> = keep.iter().map(|s| s.id).collect();
    w.warfare.sectors = keep;
    for c in &mut w.countries { for u in &mut c.forces.units { if u.sector.is_some_and(|s| !ids.contains(&s)) { u.sector = None; if u.duty == Duty::Front { u.duty = Duty::Reserve; } } } }
    let dead: BTreeSet<u32> = w.warfare.battles.iter().filter(|x| x.active() && !ids.contains(&x.sector)).map(|x| x.id).collect();
    for x in &mut w.warfare.battles { if dead.contains(&x.id) { let date = w.date; x.verdict = Some(Verdict { winner: 1 - x.attacker, reason: "called_off".into(), km: 0.0, date, factors: vec![] }); x.pieces.clear(); } }
    for c in &mut w.countries { for u in &mut c.forces.units { if u.battle.is_some_and(|k| dead.contains(&k)) { u.battle = None; } } }
    let gains: Vec<RegionId> = w.warfare.gains.iter().filter(|(r, h)| { let x = &w.wars[h.war as usize]; x.until.is_some() || side_of(x, holder(w, **r)) != Some(1 - h.side as usize) }).map(|x| *x.0).collect();
    for r in gains { w.warfare.gains.remove(&r); }
}

fn lead(w: &World, war: usize, r: RegionId, side: usize) -> CountryId {
    let x = &w.wars[war];
    w.warfare.sectors.iter().filter(|s| s.war == war as u32 && s.ends[1 - side] == r).map(|s| holder(w, s.ends[side])).next().filter(|c| side_of(x, *c) == Some(side)).unwrap_or(members(x, side)[0])
}
pub fn freeze(w: &mut World, war: usize) {
    let since = w.date;
    let held: Vec<(RegionId, Frozen)> = w.warfare.gains.iter().filter(|(_, h)| h.war == war as u32 && h.share > 0.0).map(|(r, h)| {
        let (side, owner) = (h.side as usize, w.region_loc[r.i()].0);
        (*r, Frozen { by: if side_of(&w.wars[war], owner) == Some(side) { owner } else { lead(w, war, *r, side) }, share: h.share.min(1.0), since })
    }).collect();
    w.warfare.lines.extend(held);
}
pub fn lines(w: &mut World, b: &Book) {
    if w.warfare.lines.is_empty() { return; }
    let (mut lines, mut gains) = (std::mem::take(&mut w.warfare.lines), std::mem::take(&mut w.warfare.gains));
    lines.retain(|r, l| w.country(l.by).alive() && holder(w, *r) != l.by);
    let mut shores = vec![];
    for (i, x) in w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()) {
        lines.retain(|r, l| {
            let Some(side) = side_of(x, l.by).filter(|s| side_of(x, holder(w, *r)) == Some(1 - s)) else { return true };
            gains.entry(*r).or_insert(Hold { war: i as u32, side: side as u8, share: l.share });
            if !b.borders[r.i()].iter().any(|y| side_of(x, holder(w, y.to)) == Some(side)) { shores.push((i, side, *r)); }
            false
        });
    }
    (w.warfare.lines, w.warfare.gains) = (lines, gains);
    for (i, side, r) in shores { landing(w, i, side, r); }
}

pub fn landing(w: &mut World, war: usize, side: usize, target: RegionId) -> Option<u32> {
    let x = &w.wars[war];
    if side_of(x, holder(w, target)) != Some(1 - side) || !w.region(target).coastal { return None; }
    let base = members(x, side).iter().flat_map(|c| w.country(*c).regions.iter()).filter(|r| r.coastal && side_of(x, holder(w, r.id)) == Some(side)).min_by(|p, q| apart(w, p.id, target).total_cmp(&apart(w, q.id, target)).then(p.id.cmp(&q.id)))?.id;
    let ends = if side == 0 { [base, target] } else { [target, base] };
    if w.warfare.sectors.iter().any(|s| s.war == war as u32 && s.ends == ends) { return None; }
    let id = w.warfare.id();
    w.warfare.sectors.push(Sector { id, war: war as u32, ends, km: 45.0, river: 0.0, hills: 0.2, sea: true, ..Default::default() });
    Some(id)
}

pub fn size(w: &World, r: RegionId) -> f64 {
    let area = w.region(r).area;
    if w.country(w.owner(r)).regions.len() == 1 { area.clamp(600.0, BIG.max(0.5 * area)) } else { area.clamp(600.0, BIG) }
}

pub fn field(w: &World, s: &Sector, side: usize) -> RegionId {
    let home = s.ends[side];
    if w.warfare.gains.get(&home).is_some_and(|h| h.side as usize == 1 - side && h.war == s.war && h.share > 0.02) { home } else { s.ends[1 - side] }
}

pub fn advance(w: &mut World, sector: u32, side: usize, area: f64, cause: CauseId) {
    let Some(s) = w.warfare.sector(sector).cloned() else { return };
    let r = field(w, &s, side);
    let share = area / size(w, r);
    if r == s.ends[side] {
        if let Some(h) = w.warfare.gains.get_mut(&r) { h.share -= share; if h.share <= 0.01 { w.warfare.gains.remove(&r); } }
    } else {
        let h = w.warfare.gains.entry(r).or_insert(Hold { war: s.war, side: side as u8, share: 0.0 });
        if h.war == s.war { h.share += share; }
        let full = h.share >= 1.0;
        if full { flip(w, s.war as usize, r, side, cause); }
    }
    if let Some(x) = w.warfare.sectors.iter_mut().find(|x| x.id == sector) { x.moved += if side == 0 { share } else { -share }; }
}

pub fn flip(w: &mut World, war: usize, r: RegionId, side: usize, cause: CauseId) {
    let x = &w.wars[war];
    let owner = w.region_loc[r.i()].0;
    let from = holder(w, r);
    let winner = if side_of(x, owner) == Some(side) { owner } else { lead(w, war, r, side) };
    let (a, d) = (w.wars[war].attackers[0], w.wars[war].defenders[0]);
    w.warfare.gains.remove(&r);
    w.warfare.lines.remove(&r);
    w.region_mut(r).occupied_by = (winner != owner).then_some(winner);
    let exits: Vec<RegionId> = w.country(from).regions.iter().map(|x| x.id).filter(|q| *q != r && side_of(&w.wars[war], holder(w, *q)) == Some(1 - side)).collect();
    let (mut caught, date) = (0.0, w.date);
    let ids: Vec<CountryId> = members(&w.wars[war], 1 - side).clone();
    for c in ids {
        let spots: Vec<(f64, RegionId)> = { let mut v: Vec<(f64, RegionId)> = w.country(c).regions.iter().filter(|q| q.id != r && side_of(&w.wars[war], holder(w, q.id)) == Some(1 - side)).map(|q| (apart(w, r, q.id), q.id)).chain(exits.iter().map(|q| (apart(w, r, *q) + 40.0, *q))).collect(); v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))); v };
        let units = &mut w.country_mut(c).forces.units;
        let mut lost = 0.0;
        for u in units.iter_mut().filter(|u| u.region == r) {
            let trapped = u.cut > 0 || spots.is_empty();
            let k = if trapped { 0.88 } else { 0.06 };
            lost += u.men * k;
            u.men *= 1.0 - k;
            for g in &mut u.gear { *g *= 1.0 - if trapped { 0.95 } else { 0.15 }; }
            u.org *= if trapped { 0.2 } else { 0.7 };
            u.dug = 0.0;
            u.cut = 0;
            u.sector = None;
            u.duty = Duty::Reserve;
            if let Some(s) = spots.first() { u.region = s.1; }
        }
        caught += lost;
        w.wars[war].losses[1 - side] += lost;
    }
    if winner == owner { w.warfare.occupations.retain(|o| o.region != r); }
    else if let Some(o) = w.warfare.occupations.iter_mut().find(|o| o.region == r) { o.by = winner; o.since = date; o.annexed = None; }
    if w.warfare.occupations.iter().any(|o| o.region == r && o.by == owner) { w.warfare.occupations.retain(|o| o.region != r); }
    let key = if winner == owner { "region_freed" } else { "region_taken" };
    let weight = if w.country(owner).capital == r { 84.0 } else { 70.0 };
    w.emit(Event::new(key, weight).country(a).country(d).country(winner).region(r).entity(EntityRef::Region(r)).cause(cause).args(args! {"region" => EntityRef::Region(r), "winner" => cref(winner), "loser" => cref(from), "prisoners" => (caught / 100.0).round() * 100.0}));
    if caught > 2500.0 { w.emit(Event::new("military.captured", 58.0).country(winner).country(from).region(r).cause(cause).args(args! {"region" => EntityRef::Region(r), "winner" => cref(winner), "loser" => cref(from), "n" => (caught / 100.0).round() * 100.0})); }
}

pub fn measure(w: &mut World, b: &Book) {
    let n = w.warfare.sectors.len();
    let mut power = vec![[0.0f64; 2]; n];
    let mut men = vec![[0.0f64; 2]; n];
    let at: std::collections::BTreeMap<u32, usize> = w.warfare.sectors.iter().enumerate().map(|(i, s)| (s.id, i)).collect();
    for c in &w.countries {
        let edge = edge(c);
        for u in &c.forces.units {
            let Some(i) = u.sector.and_then(|s| at.get(&s)).filter(|_| u.duty == Duty::Front) else { continue };
            let Some(s) = side_of(&w.wars[w.warfare.sectors[*i].war as usize], c.id) else { continue };
            power[*i][s] += edge * crate::book::power(b, u);
            men[*i][s] += u.men;
        }
    }
    for (i, s) in w.warfare.sectors.iter_mut().enumerate() { s.power = power[i]; s.men = men[i]; }
}

pub fn feed(w: &mut World, b: &Book) {
    let wars: Vec<usize> = (0..w.wars.len()).filter(|i| w.wars[*i].until.is_none()).collect();
    w.warfare.links.clear();
    for x in &mut w.warfare.sectors { x.fired = [0.0; 2]; }
    for i in wars {
        for s in 0..2 {
            let block = { let v: Vec<f64> = w.warfare.sectors.iter().filter(|x| x.war == i as u32).map(|x| x.blockade[s]).collect(); v.iter().copied().fold(0.0, f64::max) };
            let lines = supply::trace(w, b, &w.wars[i], s, block);
            let mut load = std::collections::BTreeMap::<RegionId, f64>::new();
            for m in members(&w.wars[i], s) { for u in &w.country(*m).forces.units { if u.duty == Duty::Front { *load.entry(u.region).or_default() += u.men; } } }
            let mut level: std::collections::BTreeMap<RegionId, f64> = load.iter().map(|(r, n)| (*r, supply::level(&lines, w, *r, *n, w.region(*r).occupied_by.is_none()))).collect();
            for x in w.warfare.sectors.iter().filter(|x| x.war == i as u32) { let r = x.ends[s]; level.entry(r).or_insert_with(|| supply::level(&lines, w, r, 5000.0, w.region(r).occupied_by.is_none())); }
            let lift: f64 = members(&w.wars[i], s).iter().map(|c| w.country(*c).forces.lift.max(0.0)).sum();
            let across: std::collections::BTreeMap<u32, f64> = w.warfare.sectors.iter().filter(|x| x.war == i as u32 && x.sea && field(w, x, s) != x.ends[s]).map(|x| {
                let men: f64 = members(&w.wars[i], s).iter().flat_map(|c| w.country(*c).forces.units.iter()).filter(|u| u.sector == Some(x.id) && u.duty == Duty::Front).map(|u| u.men).sum();
                (x.id, (0.3 + 0.7 * (1.0 - x.blockade[s])) * (3.0 * lift / men.max(1.0)).min(1.0))
            }).collect();
            for m in members(&w.wars[i], s).clone() {
                let c = w.country_mut(m);
                let size = c.forces.units.iter().map(|u| u.full).sum::<f64>() / 4000.0;
                let shells = (c.forces.ammo / (0.6 * size).max(0.1)).clamp(0.0, 1.0);
                let plenty = (c.forces.ammo / (2.0 * size).max(0.1)).min(1.2);
                let mut used = 0.0;
                let mut spent = std::collections::BTreeMap::<u32, f64>::new();
                for u in c.forces.units.iter_mut().filter(|u| u.duty == Duty::Front) {
                    let Some(l) = level.get(&u.region).map(|l| l * u.sector.and_then(|k| across.get(&k)).copied().unwrap_or(1.0)) else { continue };
                    let cut = l <= 0.01;
                    let goal = if cut { 0.0 } else { l * (0.55 + 0.45 * shells) };
                    u.supply += (goal - u.supply) * if cut { 0.45 } else { 0.55 };
                    if cut { u.cut = u.cut.saturating_add(1); u.ammo = (u.ammo - 0.35).max(0.0); u.org = (u.org - 0.1 - 0.05 * u.cut as f64).max(0.05); u.morale = (u.morale - 0.05).max(0.05); }
                    else { u.cut = 0; let ask = (goal.max(0.1) - u.ammo).max(0.0); u.ammo += ask * 0.7; let n = (0.25 + 0.3 * plenty + ask) * u.men / 4000.0; used += n; if let Some(k) = u.sector { *spent.entry(k).or_default() += n; } }
                }
                c.forces.ammo_used += used;
                for x in &mut w.warfare.sectors { if let Some(n) = spent.get(&x.id) { x.fired[s] += n * b.rates.rounds.month; } }
            }
            for x in w.warfare.sectors.iter_mut().filter(|x| x.war == i as u32) { x.supply[s] = level.get(&x.ends[s]).copied().unwrap_or(0.0) * across.get(&x.id).copied().unwrap_or(1.0); }
            for (r, l) in level { let e = w.warfare.links.entry(r).or_insert(l); *e = e.max(l); }
        }
    }
}

pub fn stand(w: &World, s: &Sector, side: usize) -> RegionId {
    let there = s.ends[1 - side];
    if w.warfare.gains.get(&there).is_some_and(|h| h.side as usize == side && h.war == s.war && h.share > 0.02) { there } else { s.ends[side] }
}
pub fn kill(w: &mut World, r: RegionId, n: f64) -> f64 {
    let x = w.region_mut(r);
    let k = (n / 1000.0 / x.pop.total().max(1e-9)).min(0.6);
    let dead = x.pop.cull(0..x.pop.ages.len(), k) * 1000.0;
    w.warfare.spill(r, 0.0, dead);
    dead
}
pub fn bomb(w: &mut World, h: &crate::field::Harm, war: usize, r: RegionId, rounds: f64) -> f64 {
    let x = w.region_mut(r);
    let fall = rounds / 1e6 / x.area.max(1.0);
    x.damage += (1.0 - x.damage) * (1.0 - (-h.ruin * fall).exp());
    let n = x.pop.total() * 1000.0 * h.kill * fall;
    let dead = kill(w, r, n);
    w.region_mut(r).ward.admit(0, dead);
    w.wars[war].civilian += dead;
    dead
}
pub fn casualties(w: &mut World, h: &HomeRules, war: usize, side: usize, c: CountryId, r: RegionId, n: f64) {
    if n <= 0.0 { return; }
    w.warfare.spill(r, KILLED * n, 0.0);
    let co = w.country_mut(c);
    co.forces.wounded += crate::upkeep::HURT * n;
    co.forces.lost += n;
    co.mourn(h, KILLED * n);
    match co.forces.toll.iter_mut().find(|x| x.0 == war as u32) { Some(x) => x.1 += n, None => co.forces.toll.push((war as u32, n)) }
    w.wars[war].losses[side] += n;
}

pub fn ashore(w: &World, s: &Sector) -> bool { s.ends.iter().any(|r| w.region(*r).occupied_by.is_some() || w.warfare.gains.get(r).is_some_and(|g| g.war == s.war && g.share > 0.02)) }
pub fn beach(w: &World, s: &Sector) -> bool { s.sea && !ashore(w, s) }
pub fn shell(f: &Fire, e: &mut Edge) {
    let most = f.broken(e);
    if e.damage < most { e.damage = (e.damage + 0.05 * f.part(e)).min(most); }
}
pub fn grind(w: &mut World, b: &Book) {
    let h = b.home;
    let list = w.warfare.sectors.clone();
    for s in &list {
        let heat = if s.power[0] > 0.0 && s.power[1] > 0.0 { 1.0 } else { 0.0 };
        if heat == 0.0 { continue; }
        let fort = s.ends.map(|r| w.warfare.works.get(&r).copied().unwrap_or(0.0));
        let calm = if beach(w, s) { 0.12 } else { 1.0 };
        for side in 0..2 {
            let edge = (s.power[1 - side] / s.power[side].max(1e-6)).powf(0.45).clamp(0.35, 2.4);
            let attack = if matches!(s.posture[side], Posture::Attack | Posture::Limited) { 2.1 } else { 1.0 };
            let k = 0.036 * calm * edge * attack * (1.0 - 0.35 * fort[side]);
            let ids = members(&w.wars[s.war as usize], side).clone();
            for c in ids {
                let mut lost = 0.0;
                let co = w.country_mut(c);
                for u in co.forces.units.iter_mut().filter(|u| u.sector == Some(s.id) && u.duty == Duty::Front && u.battle.is_none()) {
                    let q = u.men * k * (1.15 - 0.5 * u.dug);
                    u.men -= q;
                    lost += q;
                    for (i, g) in u.gear.iter_mut().enumerate() { *g *= 1.0 - k * [0.7, 0.8, 0.6, 0.4, 0.4, 6.0, 1.0, 0.8][i]; }
                    u.experience = (u.experience + 0.006 * (1.0 - u.experience)).min(1.0);
                }
                casualties(w, h, s.war as usize, side, c, field(w, s, 0), lost);
            }
        }
        for side in 0..2 { bomb(w, &b.field.harm, s.war as usize, stand(w, s, 1 - side), s.fired[side] * calm); }
    }
    let fire = w.fire(|_| true);
    let n = w.network.regions;
    for e in w.network.edges.iter_mut().filter(|e| e.a < n && e.b < n) { shell(&fire, e); }
}

pub fn mend(w: &mut World, b: &Book, infra: usize) {
    let hot: BTreeSet<RegionId> = w.warfare.sectors.iter().filter(|s| s.power[0] > 0.0 && s.power[1] > 0.0).flat_map(|s| s.ends).collect();
    let fire = w.fire(|_| true);
    for c in &mut w.countries {
        let calm = |r: &Region| if r.occupied_by.is_some() { 0.0 } else { 1.0 - fire.near(r.id.0) };
        let open: f64 = c.regions.iter().map(|r| r.damage * r.pop.total() * calm(r)).sum();
        if open <= 0.0 { continue; }
        let part = (b.field.harm.mend * c.policies[infra] * c.population() / open).min(1.0);
        for r in &mut c.regions { let k = part * calm(r); r.damage *= 1.0 - k; }
    }
    let peace: Vec<RegionId> = w.warfare.works.keys().copied().filter(|r| !hot.contains(r)).collect();
    for r in peace { if let Some(x) = w.warfare.works.get_mut(&r) { *x -= 0.002; if *x < 0.01 { w.warfare.works.remove(&r); } } }
}

pub fn bill(c: &Country, spend: usize) -> f64 { c.policies[spend] * c.econ.m.gdp / 12.0 + c.forces.extra_cost }
pub fn relief(c: &Country, spend: usize, most: f64) -> [f64; 2] {
    let (f, need) = (&c.forces, bill(c, spend));
    [if f.lost > 0.0 { (f.joined / f.lost).min(most) } else { 1.0 }, if need > 0.0 { (f.aided / need).min(most) } else { 0.0 }]
}
pub fn settle(w: &mut World, spend: usize, most: f64) {
    for c in &mut w.countries {
        c.forces.aided = (c.forces.aided - most * bill(c, spend)).max(0.0);
        c.forces.lost = 0.0;
    }
}

pub struct Scale { pub total: [f64; 2], pub contact: bool, pub edge: f64, pub heat: f64 }
pub fn scale(w: &World, b: &Book, war: usize) -> Scale {
    let x = &w.wars[war];
    let mut total = [0.0f64; 2];
    let ids: BTreeSet<u32> = w.warfare.sectors.iter().filter(|s| s.war == war as u32).map(|s| s.id).collect();
    for s in 0..2 { for c in members(x, s) { for u in &w.country(*c).forces.units { if u.sector.is_some_and(|k| ids.contains(&k)) || *c == members(x, s)[0] { total[s] += if u.sector.is_some() { 1.0 } else { 0.5 } * power(b, u); } } } }
    let hot = w.warfare.sectors.iter().any(|s| s.war == war as u32 && s.power[0] > 0.0 && s.power[1] > 0.0);
    let edge = (total[0] / (total[1] * 1.45).max(1e-6)).max(1e-3).ln().clamp(-1.6, 1.6);
    Scale { total, contact: !ids.is_empty(), edge, heat: if hot { (1.0 - 0.3 * edge.abs()).clamp(0.4, 1.0) } else { 0.25 } }
}
pub fn score(w: &mut World, b: &Book, war: usize, spend: usize) {
    let Scale { total, contact, edge, heat } = scale(w, b, war);
    let x = w.wars[war].clone();
    let (a, d) = (x.attackers[0], x.defenders[0]);
    let grip = if w.warfare.sectors.iter().any(|s| s.war == war as u32 && !beach(w, s)) { 30.0 } else { 10.0 };
    let part = |c: CountryId, foe: usize| {
        let co = w.country(c);
        let all = co.population().max(1e-9);
        co.regions.iter().map(|r| r.pop.total() / all * if r.occupied_by.is_some_and(|o| side_of(&x, o) == Some(foe)) { 1.0 } else { w.warfare.gains.get(&r.id).filter(|h| h.side as usize == foe).map_or(0.0, |h| h.share) }).sum::<f64>()
    };
    let (lost_d, lost_a) = (part(d, 0), part(a, 1));
    let recent = |s: usize| w.warfare.battles.iter().filter(|q| q.war == war as u32 && q.verdict.as_ref().is_some_and(|v| w.date.months_since(v.date) < 6 && v.winner as usize == s && v.reason != "called_off")).count() as f64;
    let tired = |c: CountryId, s: usize| {
        let co = w.country(c);
        let [men, aid] = relief(co, spend, b.home.rest);
        wear::month(&b.home.wear, &wear::Month { heat, aid, men, hurt: x.losses[s] / 1000.0 / co.population().max(1.0), approval: co.politics.approval, home: s == 1 })
    };
    let (ta, td) = (tired(a, 0), tired(d, 1));
    let goal = (edge * grip + 160.0 * lost_d - 160.0 * lost_a + 1.5 * (recent(0) - recent(1)) + 25.0 * (x.exhaustion[1] - x.exhaustion[0])).clamp(-100.0, 100.0);
    let mut front: Vec<(RegionId, f64)> = w.warfare.gains.iter().filter(|(_, h)| h.war == war as u32).map(|(r, h)| (*r, h.share.clamp(0.0, 1.0))).collect();
    for q in w.warfare.battles.iter().filter(|q| q.war == war as u32 && q.active()) { if !front.iter().any(|f| f.0 == q.region) { front.push((q.region, 0.02)); } }
    front.sort_by(|p, q| q.1.total_cmp(&p.1).then(p.0.cmp(&q.0)));
    let z = &mut w.wars[war];
    z.front = front;
    z.exhaustion[0] = (z.exhaustion[0] + ta).clamp(0.0, 1.0);
    z.exhaustion[1] = (z.exhaustion[1] + td).clamp(0.0, 1.0);
    z.score += (goal - z.score) * 0.15;
    let taken = |c: CountryId| w.region(w.country(c).capital).occupied_by.is_some();
    let ratio = total[0] / total[1].max(1e-6);
    let loser = if taken(d) && ratio > 2.2 || contact && ratio > 12.0 && lost_d > 0.3 { Some(d) } else if taken(a) && ratio < 0.45 || contact && ratio < 0.06 && lost_a > 0.05 { Some(a) } else { None };
    if let Some(c) = loser { if !w.warfare.fallen.iter().any(|f| f.0 == war as u32) { w.warfare.fallen.push((war as u32, c)); } }
}

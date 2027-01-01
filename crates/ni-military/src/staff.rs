use crate::{battle, book::*, front, nuclear, sea};
use ni_core::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

pub fn officers(w: &World) -> BTreeMap<CountryId, Vec<(f64, PersonId)>> {
    let mut m: BTreeMap<CountryId, Vec<(f64, PersonId)>> = BTreeMap::new();
    for p in w.people.iter().filter(|p| p.active() && p.roles.contains(&Role::Officer) && p.office != Some(Office::ArmyChief)) {
        let t = &p.traits;
        let k = 0.5 * p.ability(Office::ArmyChief) + 0.25 * p.influence + 0.15 * t.loyalty + 0.15 * p.opinion_of(cref(p.country));
        m.entry(p.country).or_default().push((k, p.id));
    }
    for v in m.values_mut() { v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1))); }
    m
}
pub fn appoint(w: &mut World) {
    let all = officers(w);
    let date = w.date;
    for c in &mut w.countries {
        let id = c.id;
        let empty = vec![];
        let list = all.get(&id).unwrap_or(&empty);
        let able: BTreeSet<PersonId> = list.iter().map(|x| x.1).collect();
        for q in &mut c.forces.corps { if q.commander.is_some_and(|p| !able.contains(&p)) { q.commander = None; } }
        let mut used: BTreeSet<PersonId> = c.forces.corps.iter().filter_map(|q| q.commander).collect();
        let mut free = list.iter().map(|x| x.1).filter(|p| !used.contains(p)).collect::<Vec<_>>().into_iter();
        for q in &mut c.forces.corps {
            if q.commander.is_none() { let Some(p) = free.next() else { break }; used.insert(p); q.commander = Some(p); q.since = Some(date); }
        }
    }
}

fn reach(w: &World, c: CountryId, at: &[RegionId]) -> f64 {
    let co = w.country(c);
    let near = at.iter().flat_map(|r| co.regions.iter().map(|q| if q.id == *r { 0.0 } else { apart(w, q.id, *r) })).fold(f64::MAX, f64::min);
    if near < 700.0 { return 1.0; }
    let far = at.iter().map(|r| apart(w, co.capital, *r)).fold(f64::MAX, f64::min);
    let coast = if at.iter().any(|r| w.region(*r).coastal) { 1.0 } else { 0.6 };
    (co.military.projection * coast * (-far / 9000.0).exp()).clamp(0.01, 0.9)
}
const WAR: f64 = 0.86;
fn lent(w: &World, c: CountryId, lead: CountryId) -> f64 { (0.15 + 0.35 * (w.diplomacy.score(c, lead) / 100.0).max(0.0)) * 0.8 }
fn home(w: &World, s: usize, c: CountryId, r: RegionId) -> bool { w.region_loc[r.i()].0 == c && (s == 1 || w.warfare.gains.get(&r).is_some_and(|h| h.side == 1)) }
pub fn commit(w: &World, x: &War, s: usize, c: CountryId, at: &[RegionId]) -> f64 {
    if at.is_empty() { return 0.0; }
    let lead = members(x, s)[0];
    let will = if c == lead || at.iter().any(|r| home(w, s, c, *r)) { WAR } else { lent(w, c, lead) };
    let many = fights(w, c).count().max(1) as f64;
    will * reach(w, c, at) / many.sqrt()
}

pub const DENSE: f64 = 950.0;
struct Post { id: u32, war: usize, side: usize, own: RegionId, weight: f64, goal: f64, have: f64, sea: bool }

pub fn assign(w: &mut World, instant: bool) {
    let busy: Vec<CountryId> = w.country_ids().filter(|c| w.country(*c).forces.ready && fights(w, *c).next().is_some()).collect();
    for c in busy {
        let mut posts = vec![];
        for (i, x) in fights(w, c) {
            let s = side_of(x, c).unwrap_or(0);
            let lead = members(x, s)[0];
            let guarded = w.warfare.sectors.iter().any(|q| q.war == i as u32 && home(w, s, c, q.ends[s]));
            for q in w.warfare.sectors.iter().filter(|q| q.war == i as u32) {
                let foe = q.ends[1 - s];
                let abroad = c != w.region_loc[q.ends[s].i()].0 && c != holder(w, q.ends[s]);
                let help = if !abroad || c == lead && !guarded { 1.0 } else { (0.1 + q.power[1 - s]) / (0.2 + q.power[0] + q.power[1]) * if guarded { lent(w, c, lead) / WAR } else { 1.0 } };
                let aim = if s == 0 && (x.targets.contains(&foe) || x.goal != "regions" && w.country(x.defenders[0]).capital == foe) { 0.5 } else { 0.0 };
                let drive = match q.posture[s] { Posture::Attack => 1.5, Posture::Limited => 1.15, Posture::Withdraw => 0.2, Posture::Hold => 1.0 };
                let threat = if w.country(w.region_loc[q.ends[s].i()].0).capital == q.ends[s] { 0.8 } else { 0.0 };
                let weight = (0.35 + q.km.min(400.0) / 260.0 + 0.8 * q.power[1 - s].sqrt() / 3.0 + aim + threat + (w.region(q.ends[s]).pop.total() / 4000.0).min(0.6)) * drive * if q.sea { 0.7 } else { 1.0 } * help;
                let sea = q.sea && front::field(w, q, s) != q.ends[s];
                posts.push(Post { id: q.id, war: i, side: s, own: q.ends[s], weight, goal: 0.0, have: 0.0, sea });
            }
        }
        let co = w.country(c);
        let total: f64 = co.forces.units.iter().filter(|u| u.duty != Duty::Forming).map(|u| u.men).sum();
        let wars: BTreeSet<usize> = posts.iter().map(|p| p.war).collect();
        for i in wars {
            let at: Vec<RegionId> = posts.iter().filter(|p| p.war == i).map(|p| p.own).collect();
            let side = posts.iter().find(|p| p.war == i).map_or(0, |p| p.side);
            let men = total * commit(w, &w.wars[i], side, c, &at);
            let men = men * (1.0 - 0.55 * nuclear::limited(w, &w.wars[i]));
            let men = men.min(nuclear::share(w, &w.wars[i]));
            let unit = total / co.forces.units.iter().filter(|u| u.duty != Duty::Forming).count().max(1) as f64;
            let mut order: Vec<usize> = (0..posts.len()).filter(|k| posts[*k].war == i).collect();
            order.sort_by(|a, z| posts[*z].weight.total_cmp(&posts[*a].weight).then(a.cmp(z)));
            for k in order.into_iter().skip(((men / (0.8 * unit).max(1.0)).round() as usize).max(1)) { posts[k].weight = 0.0; }
            let sum: f64 = posts.iter().filter(|p| p.war == i).map(|p| p.weight).sum::<f64>().max(1e-9);
            let lift = w.country(c).forces.lift.max(0.0);
            for p in posts.iter_mut().filter(|p| p.war == i) {
                let q = w.warfare.sector(p.id);
                let room = q.map_or(f64::MAX, |q| q.km.max(20.0) * DENSE * (0.45 + 0.55 * q.supply[side].max(0.4)));
                let ship = q.filter(|q| q.sea && front::field(w, q, side) != q.ends[side] && w.region_loc[q.ends[side].i()].0 == c).map_or(f64::MAX, |q| lift * (0.9 + 0.7 * q.landed.map_or(0, |d| w.date.months_since(d)).min(8) as f64) * (1.0 - q.blockade[side]).max(0.1));
                p.goal = (men * p.weight / sum).min(room).min(ship);
            }
        }
        let ix: BTreeMap<u32, usize> = posts.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        for u in &co.forces.units { if let Some(i) = u.sector.and_then(|k| ix.get(&k)) { posts[*i].have += u.men; } }
        garrisons(w, c);
        let spots: Vec<(f64, f64)> = posts.iter().map(|p| { let r = w.region(p.own); (r.lat, r.lon) }).collect();
        let home: Vec<(f64, f64)> = w.country(c).forces.units.iter().map(|u| { let r = w.region(u.region); (r.lat, r.lon) }).collect();
        let f = &mut w.country_mut(c).forces;
        if f.staff_off { continue; }
        let fresh = f.units.iter().filter(|u| u.duty == Duty::Reserve && !u.manual && u.org > 0.6).count();
        let mut turn = fresh;
        for u in f.units.iter_mut().filter(|u| u.duty == Duty::Front && !u.manual && u.battle.is_none()) {
            let Some(i) = u.sector.and_then(|k| ix.get(&k)).copied() else { continue };
            let p = &mut posts[i];
            let tired = (u.org < 0.33 || u.men < 0.45 * u.full) && turn > 0 && u.cut == 0;
            if tired || p.have - u.men > p.goal * 1.2 { p.have -= u.men; u.sector = None; u.duty = Duty::Reserve; if tired { turn -= 1; } }
        }
        let mut free: Vec<usize> = (0..f.units.len()).filter(|i| { let u = &f.units[*i]; u.duty == Duty::Reserve && !u.manual && u.battle.is_none() && (instant || able(u)) }).collect();
        while !free.is_empty() {
            let Some(k) = (0..posts.len()).filter(|k| posts[*k].goal > 0.0 && posts[*k].goal - posts[*k].have > 0.45 * f.units[free[0]].men).max_by(|a, z| { let r = |k: &usize| (posts[*k].goal - posts[*k].have) / posts[*k].goal; r(a).total_cmp(&r(z)).then(z.cmp(a)) }) else { break };
            let j = (0..free.len()).min_by(|a, z| km(home[free[*a]], spots[k]).total_cmp(&km(home[free[*z]], spots[k])).then(a.cmp(z))).unwrap_or(0);
            let n = free.remove(j);
            let far = km(home[n], spots[k]);
            let u = &mut f.units[n];
            posts[k].have += u.men;
            send(u, posts[k].id, posts[k].own, if instant { 0.0 } else { travel(far, posts[k].sea) });
        }
    }
}
pub fn able(u: &Unit) -> bool { u.org > 0.42 && u.men > 0.4 * u.full }
pub fn travel(far: f64, sea: bool) -> f64 { far / 1400.0 + if sea { 1.0 } else { 0.0 } + if far > 4000.0 { 1.0 } else { 0.0 } }
pub fn send(u: &mut Unit, sector: u32, to: RegionId, months: f64) {
    u.sector = Some(sector);
    u.dug = 0.0;
    if months < 0.6 { u.region = to; u.duty = Duty::Front; u.goal = None; u.travel = 0.0; } else { u.duty = Duty::Moving; u.goal = Some(to); u.travel = months; }
}

fn garrisons(w: &mut World, c: CountryId) {
    let need: Vec<(RegionId, f64, f64)> = w.warfare.occupations.iter().filter(|o| o.by == c).map(|o| (o.region, o.wanted, w.country(c).forces.units.iter().filter(|u| u.duty == Duty::Garrison && u.region == o.region).map(|u| u.men).sum())).collect();
    let at: Vec<(f64, f64)> = w.country(c).forces.units.iter().map(|u| { let r = w.region(u.region); (r.lat, r.lon) }).collect();
    let spots: Vec<(f64, f64)> = need.iter().map(|n| { let r = w.region(n.0); (r.lat, r.lon) }).collect();
    let f = &mut w.country_mut(c).forces;
    let most = f.units.len() / 6;
    let mut count = f.units.iter().filter(|u| u.duty == Duty::Garrison).count();
    for u in f.units.iter_mut().filter(|u| u.duty == Duty::Garrison && !u.manual) { if !need.iter().any(|n| n.0 == u.region) { u.duty = Duty::Reserve; count -= 1; } }
    if f.staff_off { return; }
    for (k, (r, want, have)) in need.iter().enumerate() {
        if let Some(u) = f.units.iter_mut().filter(|u| u.duty == Duty::Garrison && !u.manual && u.region == *r).last() { if have - u.men > want * 1.1 { u.duty = Duty::Reserve; count -= 1; continue; } }
        if *have >= want * 0.7 || count >= most.max(1) { continue; }
        let pick = (0..f.units.len()).filter(|i| { let u = &f.units[*i]; u.duty == Duty::Reserve && !u.manual && u.battle.is_none() && !matches!(u.arm, Arm::Armored | Arm::Artillery | Arm::AirDefense) }).min_by(|a, z| km(at[*a], spots[k]).total_cmp(&km(at[*z], spots[k])).then(a.cmp(z)));
        if let Some(i) = pick { let u = &mut f.units[i]; u.duty = Duty::Garrison; u.region = *r; u.sector = None; count += 1; }
    }
}

pub fn march(w: &mut World) {
    let fighting: BTreeSet<CountryId> = w.country_ids().filter(|c| fights(w, *c).next().is_some()).collect();
    let live: BTreeMap<u32, [RegionId; 2]> = w.warfare.sectors.iter().map(|s| (s.id, s.ends)).collect();
    let occupied: BTreeSet<(RegionId, CountryId)> = w.warfare.occupations.iter().map(|o| (o.region, o.by)).collect();
    for i in 0..w.countries.len() {
        let c = CountryId(i as u16);
        let home: Vec<RegionId> = w.countries[i].regions.iter().filter(|r| r.occupied_by.is_none()).map(|r| r.id).collect();
        let away: Vec<(usize, Option<RegionId>)> = w.countries[i].forces.units.iter().enumerate().filter(|(_, u)| u.duty == Duty::Reserve && holder(w, u.region) != c && !(fighting.contains(&c) && side_ok(w, c, u.region))).map(|(k, u)| (k, home.iter().copied().min_by(|a, b| apart(w, u.region, *a).total_cmp(&apart(w, u.region, *b)).then(a.cmp(b))))).collect();
        let f = &mut w.countries[i].forces;
        for (k, r) in away { if let Some(r) = r { f.units[k].region = r; } }
        for u in &mut f.units {
            if u.duty == Duty::Garrison && !occupied.contains(&(u.region, c)) { u.duty = Duty::Reserve; }
            if u.duty != Duty::Moving { continue; }
            u.travel -= 1.0;
            if u.travel > 0.0 { continue; }
            if let Some(g) = u.goal.take() { u.region = g; }
            u.duty = if u.sector.is_some_and(|s| live.contains_key(&s)) { Duty::Front } else { u.sector = None; Duty::Reserve };
        }
    }
}
fn side_ok(w: &World, c: CountryId, r: RegionId) -> bool { let h = holder(w, r); fights(w, c).any(|(_, x)| side_of(x, h).is_some() && side_of(x, h) == side_of(x, c)) }

pub fn scout(w: &mut World, b: &Book) {
    let seen: Vec<[f64; 2]> = w.warfare.sectors.iter().map(|s| [battle::recon(w, b, s, 0), battle::recon(w, b, s, 1)]).collect();
    for (s, r) in w.warfare.sectors.iter_mut().zip(seen) { s.recon = r; }
}
fn shells(w: &World, c: CountryId) -> f64 { let f = &w.country(c).forces; f.ammo / (f.units.iter().map(|u| u.full).sum::<f64>() / 4000.0).max(0.1) }

pub struct Line { pub sector: u32, pub odds: f64, pub posture: Posture }

pub fn propose(w: &World, b: &Book, i: usize, s: usize) -> Vec<Line> {
    let x = &w.wars[i];
    let lead = members(x, s)[0];
    let ammo = shells(w, lead);
    let tired = x.exhaustion[s];
    let mut v: Vec<(f64, f64, &Sector)> = w.warfare.sectors.iter().filter(|q| q.war == i as u32 && !q.manual[s]).map(|q| {
        let o = battle::odds(&battle::forecast(w, b, q, s));
        let foe = front::field(w, q, s);
        let owned = side_of(x, w.region_loc[foe.i()].0) == Some(s);
        let worth = 1.0 + if x.targets.contains(&foe) { 0.35 } else { 0.0 } + if owned { 0.3 } else { 0.0 } + if w.country(members(x, 1 - s)[0]).capital == foe { 0.25 } else { 0.0 } + if q.posture[s] == Posture::Attack { 0.15 } else { 0.0 };
        (o * worth, o, q)
    }).collect();
    v.sort_by(|a, z| z.0.total_cmp(&a.0).then(a.2.id.cmp(&z.2.id)));
    let push = v.iter().filter(|q| q.2.men[s] > 0.0).count();
    let (mut full, mut small) = (1 + push / 8, 1 + push / 4);
    if tame(w, x) { full = 0; small = usize::from(w.date.months_since(x.since) < 3 && s == 0); }
    let stern = if s == 0 { 0.0 } else { 0.08 } + 0.12 * tired;
    v.into_iter().map(|(_, o, q)| {
        let fed = q.supply[s] > 0.3 && ammo > 0.2;
        let empty = q.men[1 - s] < 1.0;
        let p = if front::beach(w, q) && !empty {
            if q.battle.is_some() { q.posture[s] } else if q.men[s] > 0.0 && fed && ammo > 0.6 && o > 0.55 && q.rest == 0 && full > 0 && q.blockade[s] < 0.5 { full -= 1; Posture::Attack } else { Posture::Hold }
        } else if q.men[s] < 1.0 || over(w, q, s) { Posture::Hold }
            else if empty { Posture::Attack }
            else if q.supply[s] < 0.03 && o < 0.4 { Posture::Withdraw }
            else if fed && ammo > 0.35 && o > 0.6 + stern && full > 0 && q.rest == 0 && q.battle.is_none() { full -= 1; Posture::Attack }
            else if fed && o > 0.13 + 1.5 * stern && small > 0 && q.battle.is_none() { small -= 1; Posture::Limited }
            else if q.battle.is_some() { q.posture[s] }
            else { Posture::Hold };
        Line { sector: q.id, odds: o, posture: p }
    }).collect()
}
fn tame(w: &World, x: &War) -> bool { nuclear::limited(w, x).max(nuclear::aims(w, x)) > 0.3 }
fn over(w: &World, q: &Sector, s: usize) -> bool { q.sea && front::field(w, q, s) != q.ends[s] && !w.warfare.gains.get(&q.ends[1 - s]).is_some_and(|h| h.side as usize == s) }

pub fn allowed(w: &World, q: &Sector, s: usize) -> Vec<Posture> {
    let x = &w.wars[q.war as usize];
    if q.manual[s] || q.battle.is_some() || q.men[s] < 1.0 || over(w, q, s) || q.men[1 - s] < 1.0 { return vec![]; }
    let fed = q.supply[s] > 0.3 && shells(w, members(x, s)[0]) > 0.2 && q.rest == 0;
    let coast = front::beach(w, q);
    Posture::ALL.into_iter().filter(|p| match p { Posture::Hold => true, Posture::Attack => fed && !tame(w, x), Posture::Limited => fed && !coast, Posture::Withdraw => !coast }).collect()
}

pub struct Station { pub sector: u32, pub ours: RegionId, pub theirs: RegionId, pub sea: bool, pub odds: f64, pub reasons: Vec<(&'static str, f64)>, pub men: f64, pub supply: f64, pub recon: f64, pub now: Posture, pub usual: Posture, pub allowed: Vec<Posture> }
pub struct Theatre { pub war: usize, pub side: usize, pub chief: PersonId, pub ammo: f64, pub tame: bool, pub posts: Vec<Station> }

pub fn commanded(w: &World, c: CountryId) -> Vec<u32> { if chief(w, c).is_none() { return vec![]; } fights(w, c).filter(|(i, x)| side_of(x, c).is_some_and(|s| members(x, s)[0] == c && w.warfare.sectors.iter().any(|q| q.war == *i as u32 && allowed(w, q, s).len() > 1))).map(|x| x.0 as u32).collect() }
fn chief(w: &World, c: CountryId) -> Option<PersonId> { w.country(c).politics.holder(Office::ArmyChief).filter(|h| w.person(*h).active()) }
pub fn theatre(w: &World, data: &GameData, c: CountryId, war: u32) -> Option<Theatre> {
    let b = book(data);
    let x = w.wars.get(war as usize).filter(|x| x.until.is_none())?;
    let s = side_of(x, c).filter(|s| members(x, *s)[0] == c)?;
    let posts: Vec<Station> = propose(w, &b, war as usize, s).into_iter().filter_map(|l| {
        let q = w.warfare.sector(l.sector)?;
        let allowed = allowed(w, q, s);
        let mut reasons = battle::forecast(w, &b, q, s);
        reasons.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        (allowed.len() > 1).then(|| Station { sector: l.sector, ours: q.ends[s], theirs: front::field(w, q, s), sea: q.sea, odds: l.odds, reasons, men: q.men[s], supply: q.supply[s], recon: q.recon[s], now: q.posture[s], usual: l.posture, allowed })
    }).collect();
    Some(Theatre { war: war as usize, side: s, chief: chief(w, c)?, ammo: shells(w, c), tame: tame(w, x), posts })
}

pub fn plan(w: &mut World, b: &Book) {
    let mut set: Vec<(u32, usize, Posture)> = vec![];
    for (i, _) in w.wars.iter().enumerate().filter(|(_, x)| x.until.is_none()) { for s in 0..2 { set.extend(propose(w, b, i, s).into_iter().map(|l| (l.sector, s, l.posture))); } }
    for (id, s, p) in set { if let Some(q) = w.warfare.sectors.iter_mut().find(|q| q.id == id) { q.posture[s] = p; } }
    if !w.minds.orders.is_empty() { command(w); }
}
fn command(w: &mut World) {
    let all = std::mem::take(&mut w.minds.orders);
    let (good, lost): (Vec<Directive>, Vec<Directive>) = all.into_iter().partition(|o| w.warfare.sector(o.sector).is_some_and(|q| w.wars[q.war as usize].until.is_none() && allowed(w, q, o.side as usize).contains(&o.posture)));
    for o in &good { if let Some(q) = w.warfare.sectors.iter_mut().find(|q| q.id == o.sector) { q.posture[o.side as usize] = o.posture; } }
    for o in lost { w.minds.refuse_where(o.decision, FOUGHT, |c| c.params["sector"].as_u64() == Some(u64::from(o.sector))); }
    w.minds.orders = good;
}

pub fn plead(w: &mut World, b: &Book) {
    let now = w.date;
    let mut list: Vec<(f64, CountryId, Petition)> = vec![];
    for q in w.warfare.sectors.iter().filter(|q| q.battle.is_none() && q.rest == 0) {
        let x = &w.wars[q.war as usize];
        if x.until.is_some() { continue; }
        for s in 0..2 {
            let c = members(x, s)[0];
            let p = &w.country(c).politics;
            if !q.manual[s] || !matches!(q.posture[s], Posture::Hold | Posture::Withdraw) || q.men[s] < 1.0 || q.supply[s] < 0.3 { continue; }
            let Some(chief) = p.holder(Office::ArmyChief).filter(|h| w.person(*h).active()) else { continue };
            let t = &w.person(chief).traits;
            let odds = battle::odds(&battle::forecast(w, b, q, s));
            if odds + 0.2 * (t.aggression + t.courage - 1.0) < 0.62 || p.audience.waits("front", None) || p.audience.list.iter().any(|y| y.kind == "front" && y.number == q.id && y.closed.is_some_and(|d| now.months_since(d) < 4)) { continue; }
            let to = EntityRef::Region(front::field(w, q, s));
            let mut y = Petition::new("front", EntityRef::Person(chief), Some(chief), args! {"who" => EntityRef::Person(chief), "region" => to}).because("call.why.odds", args! {"n" => (100.0 * odds).round()});
            (y.number, y.about) = (q.id, Some(to));
            list.push((odds, c, y));
        }
    }
    list.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.2.number.cmp(&b.2.number)));
    for (_, c, y) in list {
        let p = &mut w.country_mut(c).politics;
        let wait = p.cabinet.pace.clamp(1, 12) + 1;
        if !p.audience.waits("front", None) { p.audience.raise(now, wait, y); }
    }
}
pub fn act(w: &mut World, ctx: &Ctx, b: &Book) {
    let list: Vec<(u32, [Posture; 2], bool, u8)> = w.warfare.sectors.iter().map(|s| (s.id, s.posture, s.battle.is_some(), s.rest)).collect();
    for (id, p, busy, rest) in list {
        if rest > 0 { if let Some(s) = w.warfare.sectors.iter_mut().find(|s| s.id == id) { s.rest -= 1; } }
        if busy { continue; }
        let hit = |s: usize| matches!(p[s], Posture::Attack | Posture::Limited);
        let side = match (hit(0), hit(1)) { (true, true) => usize::from(p[0] == Posture::Limited && p[1] == Posture::Attack), (true, _) => 0, (_, true) => 1, _ => {
            for s in 0..2 { if p[s] == Posture::Withdraw { let from = w.told(); withdraw(w, b, id, s); credit(w, id, s, from); } }
            continue;
        } };
        let from = w.told();
        battle::open(w, ctx, b, id, side, p[side] == Posture::Limited);
        credit(w, id, side, from);
    }
    w.minds.orders.clear();
}
fn credit(w: &mut World, id: u32, s: usize, from: (u32, u32)) { if let Some(by) = w.minds.orders.iter().find(|o| (o.sector, o.side as usize) == (id, s)).map(|o| o.decision) { w.mark(by, from); } }
pub fn withdraw(w: &mut World, b: &Book, id: u32, s: usize) {
    let Some(q) = w.warfare.sector(id).cloned() else { return };
    let cause = w.wars[q.war as usize].cause;
    let area = front::size(w, q.ends[s]).min(front::BIG) * b.field.through.leave;
    for c in members(&w.wars[q.war as usize], s).clone() { for u in w.country_mut(c).forces.units.iter_mut().filter(|u| u.sector == Some(id) && u.battle.is_none()) { u.dug = 0.0; u.org = (u.org + 0.08).min(1.0); } }
    front::advance(w, id, 1 - s, area, cause);
}

pub fn dig(w: &mut World) {
    let mut add: BTreeMap<RegionId, f64> = BTreeMap::new();
    for s in &w.warfare.sectors {
        for k in 0..2 {
            if s.men[k] < 1.0 || !matches!(s.posture[k], Posture::Hold) { continue; }
            let sappers = w.countries.iter().flat_map(|c| &c.forces.units).filter(|u| u.sector == Some(s.id) && u.arm == Arm::Engineer).count() as f64;
            let r = s.ends[k];
            let e = add.entry(r).or_default();
            *e = e.max(0.012 + 0.012 * sappers.min(3.0));
        }
    }
    for (r, x) in add { let v = w.warfare.works.entry(r).or_insert(0.0); if *v < 0.7 { *v = (*v + x).min(0.7); } }
}

pub fn landings(w: &mut World, ctx: &Ctx, b: &Book) {
    for i in 0..w.wars.len() {
        let x = w.wars[i].clone();
        if x.until.is_some() || w.warfare.sectors.iter().any(|s| s.war == i as u32) { continue; }
        for s in 0..2 {
            let (me, foe) = (members(&x, s)[0], members(&x, 1 - s)[0]);
            if w.country(me).forces.staff_off || w.date.months_since(x.since) < 2 || nuclear::limited(w, &x).max(nuclear::aims(w, &x)) > 0.4 { continue; }
            if w.warfare.tries.iter().any(|t| t.0 == i as u32 && t.1 == s as u8 && w.date.months_since(t.2) < 8) { continue; }
            if w.country(me).military.strength() < 0.5 * w.country(foe).military.strength() || w.country(me).forces.lift < 1500.0 { continue; }
            let mut v: Vec<RegionId> = w.country(foe).regions.iter().filter(|r| r.coastal && r.occupied_by.is_none()).map(|r| r.id).collect();
            v.sort_by(|p, q| (!x.targets.contains(p)).cmp(&!x.targets.contains(q)).then(apart(w, w.country(me).capital, *p).total_cmp(&apart(w, w.country(me).capital, *q))).then(p.cmp(q)));
            let best = v.into_iter().take(6).map(|r| (sea::crossing(w, b, i, s, r), r)).filter(|c| c.0.odds > 0.5 && c.0.control > 0.5).max_by(|a, z| a.0.odds.total_cmp(&z.0.odds).then(z.1.cmp(&a.1)));
            let Some((_, r)) = best else { continue };
            sea::assault(w, ctx, b, i, s, r, x.cause);
            break;
        }
    }
}
pub fn land(w: &mut World, war: usize, side: usize, r: RegionId) -> bool {
    if front::landing(w, war, side, r).is_none() { return false; }
    let x = w.wars[war].clone();
    let (me, foe) = (members(&x, side)[0], w.region_loc[r.i()].0);
    w.emit(Event::new("military.landing", 74.0).country(me).country(foe).region(r).cause(x.cause).args(args! {"from" => cref(me), "to" => cref(foe), "region" => EntityRef::Region(r)}));
    true
}

use crate::{book::*, facts::*, onset};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub const OPENED: f64 = 25.0;
pub const WAR: f64 = 1000.0;
const RATIO: f64 = 10.0;
const DEADLY: f64 = 0.55;
pub const TEMPO: f64 = 1.1;
const KEEP: f64 = 0.92;

pub fn cruelty(b: Band) -> f64 { match b { Band::Jihadist => 0.4, Band::Cartel => 0.45, Band::Militia => 0.4, Band::Mercenary => 0.35, Band::Insurgency => 0.18, Band::Separatist => 0.1 } }
pub fn edge(m: &Movement) -> f64 { (0.4 + 0.6 * m.arms) * (0.7 + 0.3 * m.unity) }
fn harsh(s: &Counter, f: &Facts) -> f64 { (match s.approach { Strategy::Contain => 0.12, Strategy::Hearts => 0.05, Strategy::Force => 0.38 } + 0.35 * s.militias) * (0.5 + f.weak) }

#[derive(Clone, Copy, Debug, Default)]
pub struct Against { pub men: f64, pub power: f64, pub guests: f64 }

pub fn deployed(w: &World, facts: &[Facts]) -> BTreeMap<u32, Against> {
    let mut out = BTreeMap::new();
    let c = &w.conflict;
    let mut load: BTreeMap<CountryId, f64> = BTreeMap::new();
    let weight = |m: &Movement| m.fighters * (1.0 + 2.0 * m.held) * if m.phase == Course::Frozen { 0.25 } else { 1.0 };
    let fights = |m: &&Movement| m.alive() && m.phase != Course::State && !matches!(m.band, Band::Militia | Band::Mercenary) || m.alive() && m.band == Band::Militia && m.foe.is_some();
    for m in c.movements.iter().filter(fights) { *load.entry(m.against()).or_default() += weight(m); }
    for m in c.movements.iter().filter(fights) {
        let foe = m.against();
        let f = &facts[foe.i()];
        let share = weight(m) / load[&foe].max(1.0);
        let small = (m.fighters * 60.0 / (f.men + f.police).max(1.0)).min(1.0);
        let part = share * small.max(1e-4).powf(0.7);
        let (army, police) = (f.men * f.effort * part, 0.3 * f.police * part);
        let helpers: f64 = c.movements.iter().filter(|x| x.alive() && x.id != m.id && x.home == foe && x.foe.is_none() && matches!(x.band, Band::Militia | Band::Mercenary)).map(|x| x.fighters * edge(x)).sum::<f64>() * share;
        let guests: f64 = m.backing.iter().filter(|b| b.state).map(|b| b.troops * facts[b.country.i()].quality.clamp(0.4, 1.6) * 1.8).sum::<f64>() + w.orgs.missions.iter().filter(|x| x.host == foe && x.ended.is_none()).map(|x| x.strength() * 0.7).sum::<f64>() * share;
        out.insert(m.id, Against { men: army + police, power: (army * f.quality + 0.5 * police) * f.will + helpers + guests, guests });
    }
    out
}

fn terrain(w: &World, d: &GameData, m: &Movement) -> (f64, f64) {
    let b = book(d);
    let (mut rough, mut faith, mut n) = (0.0, 0.0, 0.0);
    for x in &m.bases {
        let r = w.region(x.region);
        let k = r.pop.total();
        n += k;
        rough += b.rough(d, x.region) * k;
        faith += backing(r, &x.support) * k;
    }
    (rough / n.max(1e-9), faith / n.max(1e-9))
}
const HAVEN: f64 = 0.35;
fn men_needed(rough: f64, faith: f64) -> f64 { 0.55 + 0.5 * rough + 0.8 * faith }
pub fn standing(w: &World, d: &GameData, m: &Movement, a: &Against) -> (f64, f64) {
    let (rough, faith) = terrain(w, d, m);
    let haven = m.backing.iter().any(|x| !x.state && x.haven);
    let need = m.fighters * edge(m) * RATIO * (men_needed(rough, faith) + if haven { HAVEN } else { 0.0 });
    (a.power / need.max(1.0) * m.tilt, faith)
}
pub fn backing(r: &Region, s: &[f64; 10]) -> f64 { let n: f64 = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9); r.groups.iter().zip(s).map(|(g, x)| g.size * x).sum::<f64>() / n }

pub fn ground(x: f64, faith: f64, b: Band) -> f64 { 1.0 / (1.0 + 3.0 * x.powf(1.5)) * (0.4 + 0.6 * (faith * 2.5).min(1.0)) * if b == Band::Cartel { 0.6 } else { 1.0 } }
fn implied(h: f64, faith: f64, b: Band) -> f64 { ((ground(0.0, faith, b) / h.max(0.004) - 1.0).max(0.0) / 3.0).powf(2.0 / 3.0).clamp(0.12, 12.0) }
fn most(b: Band) -> f64 { match b { Band::Cartel => 0.0012, Band::Jihadist => 0.0025, _ => 0.006 } }
fn swell(faith: f64) -> f64 { 0.05 + 0.12 * faith }
fn crowd(w: &World, m: &Movement, f: &Facts) -> f64 { m.bases.iter().map(|b| w.region(b.region).pop.total() * 1000.0 * 0.0055 * backing(w.region(b.region), &b.support).powf(1.5) * (0.6 + 0.8 * f.poor)).sum::<f64>() }
pub fn losses(m: &Movement, x: f64, s: &Counter, f: &Facts) -> [f64; 3] {
    if m.phase == Course::Frozen { let k = 0.0002 * m.fighters.min(20_000.0); return [k * 0.4, k * 0.4, k * 0.2]; }
    let bold = 1.0 + 1.2 * m.held;
    let force = match s.approach { Strategy::Force => 1.35, Strategy::Contain => 0.85, Strategy::Hearts => 0.9 };
    let crowd = (20_000.0 / m.fighters.max(1.0)).min(1.0).powf(0.35);
    [0.0075 * m.fighters * x.clamp(0.1, 4.0).sqrt() * force * bold * crowd, 0.0055 * m.fighters * edge(m) * bold * crowd * (0.6 + 0.4 * x.min(1.0)), 0.0065 * m.fighters * (0.4 + 2.0 * cruelty(m.band) + 1.5 * harsh(s, f)) * crowd].map(|v| v * DEADLY)
}

pub fn anchor(w: &mut World, ctx: &Ctx, facts: &[Facts], i: usize, a: &Against) {
    let m = w.conflict.movements[i].clone();
    let foe = m.against();
    let (f, home) = (&facts[foe.i()], &facts[m.home.i()]);
    let s = w.conflict.stances.get(&foe).copied().unwrap_or_default();
    let (raw, faith) = standing(w, ctx.data, &m, a);
    let hold = m.bases.iter().map(|b| b.hold).sum::<f64>() / m.bases.len() as f64;
    let want = implied(hold, faith, m.band);
    let tilt = if hold < 0.01 && raw > want { 1.0 } else { (want / raw.max(1e-6)).clamp(0.02, 50.0) };
    let x = raw * tilt;
    let n = losses(&m, x, &s, f).map(|v| v * 12.0);
    let part = 1.0 - (0.006 + 1.35 * n[0] / 12.0 / m.fighters.max(1.0)) / swell(faith);
    let room = (m.fighters / part.clamp(0.25, 1.0) / (crowd(w, &m, home) * if m.band == Band::Separatist && w.country(m.home).regions.len() == 1 { 0.35 } else { 1.0 }).max(1.0)).clamp(0.005, 200.0);
    let people: Vec<f64> = m.bases.iter().map(|b| w.region(b.region).pop.total()).collect();
    let sum = people.iter().sum::<f64>().max(1e-9);
    let mut probe = Movement { recent: n, ..m.clone() };
    let drives: Vec<f64> = m.bases.iter().map(|b| if m.band == Band::Separatist { onset::drive(w, ctx.data, b.region) } else { 0.0 }).collect();
    let (mut low, mut high) = (-2.0, 2.0);
    for _ in 0..22 {
        probe.lean = 0.5 * (low + high);
        let v = m.bases.iter().zip(&people).zip(&drives).map(|((b, k), d)| backing(w.region(b.region), &mood(w, &probe, b, &s, f, *d)) * k).sum::<f64>() / sum;
        if v < faith { low = probe.lean; } else { high = probe.lean; }
    }
    let lean = probe.lean;
    let grip = m.bases.iter().zip(&people).map(|(b, k)| 1.15 * b.hold * k / (m.fighters * k / sum).max(1.0)).fold(0.35, f64::max);
    let nation = w.country(m.home).population().max(1e-9);
    let year = w.date.year();
    let m = &mut w.conflict.movements[i];
    m.recent = n;
    m.held = m.bases.iter().zip(&people).map(|(b, k)| b.hold * k).sum::<f64>() / nation;
    let long = f64::from(year - m.founded.year()).min(15.0) * 0.6;
    m.dead = n.map(|v| v * long);
    (m.odds, m.tilt, m.room, m.lean, m.grip) = (x, tilt, room, lean, grip);
    m.toll0 = n.iter().sum();
    if m.phase == Course::Insurgency && m.toll0 >= WAR { m.phase = Course::War; }
    if m.phase == Course::Insurgency && m.toll0 < OPENED * 0.6 { m.phase = Course::Cells; }
}
pub fn warm(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let force = deployed(w, facts);
    let mut seen: [Vec<f64>; 4] = Default::default();
    for i in 0..w.conflict.movements.len() {
        let Some(a) = force.get(&w.conflict.movements[i].id) else { continue };
        let frozen = w.conflict.movements[i].phase == Course::Frozen;
        anchor(w, ctx, facts, i, a);
        let m = &w.conflict.movements[i];
        if m.band == Band::Cartel { seen[3].push(m.room.ln()); } else if !frozen { for (l, v) in seen.iter_mut().zip([m.tilt.ln(), m.room.ln(), m.lean]) { l.push(v); } }
    }
    w.conflict.spread = seen.map(|v| { let n = v.len().max(1) as f64; let a = v.iter().sum::<f64>() / n; [a, (v.iter().map(|x| (x - a) * (x - a)).sum::<f64>() / n).sqrt()] });
    let grudge: Vec<f64> = w.conflict.movements.iter().map(|m| if m.phase.armed() { let best = crate::ends::TERMS.iter().filter(|t| **t != "independence").map(|t| crate::ends::willing(w, m, t)).fold(f64::MIN, f64::max); (best.max(0.0) + 0.05 + 0.35 * Rng::derive(w.seed, 0, "conflict.grudge", m.id as u64).f()).min(1.5) } else { 0.0 }).collect();
    for (m, v) in w.conflict.movements.iter_mut().zip(grudge) { m.grudge = v; }
    let regions: Vec<RegionId> = w.conflict.movements.iter().flat_map(|m| m.bases.iter().map(|b| b.region)).collect();
    for r in regions { let v = harm(w, r); w.conflict.harm0.insert(r, v); }
}

pub fn harm(w: &World, r: RegionId) -> f64 {
    let (mut dead, mut held) = (0.0, 0.0);
    for m in w.conflict.movements.iter().filter(|m| m.alive()) {
        let Some(b) = m.base(r) else { continue };
        let all: f64 = m.bases.iter().map(|x| w.region(x.region).pop.total()).sum::<f64>().max(1e-9);
        dead += m.toll() * w.region(r).pop.total() / all;
        if m.phase != Course::Frozen { held += b.hold; }
    }
    let rate = dead / (w.region(r).pop.total() / 100.0).max(1.0);
    if rate <= 0.05 { return 0.0; }
    (0.05 * rate.powf(0.4) + 0.1 * held.min(1.0)).min(0.75)
}

fn kill(c: &mut Country, r: RegionId, dead: f64) {
    let Some(r) = c.regions.iter_mut().find(|x| x.id == r) else { return };
    let base = r.pop.aged(15, 60).max(1e-9);
    let k = (dead / 1000.0 / base).min(0.05);
    for b in &mut r.pop.ages[3..12] { for e in b { *e *= 1.0 - k; } }
}
fn fallen(c: &mut Country, h: &HomeRules, dead: f64) {
    c.mourn(h, dead);
    let men: f64 = c.forces.units.iter().filter(|u| matches!(u.duty, Duty::Reserve | Duty::Garrison)).map(|u| u.men).sum();
    if men > 0.0 { let k = (1.6 * dead / men).min(0.2); for u in c.forces.units.iter_mut().filter(|u| matches!(u.duty, Duty::Reserve | Duty::Garrison)) { u.men *= 1.0 - k; } }
}

fn take(c: &mut Country, r: RegionId, acc: Acc, sum: f64) -> f64 {
    let Some(r) = c.regions.iter().find(|x| x.id == r) else { return 0.0 };
    let n: f64 = r.groups.iter().map(|g| g.size * g.income.max(1e-9)).sum::<f64>().max(1e-12);
    let list: Vec<(Acc, f64)> = r.groups.iter().map(|g| (g.acc, g.size * g.income.max(1e-9) / n)).collect();
    list.into_iter().map(|(a, k)| { let v = (sum * k).min(0.25 * c.econ.ledger.balance(a).max(0.0)); c.econ.ledger.pay(a, acc, v, Flow::Crime) }).sum()
}
fn spread(c: &mut Country, r: RegionId, from: Acc, sum: f64, who: &[GroupKind], flow: Flow) -> f64 {
    let Some(r) = c.regions.iter().find(|x| x.id == r) else { return 0.0 };
    let n: f64 = who.iter().map(|k| r.groups[k.i()].size).sum::<f64>().max(1e-9);
    let list: Vec<(Acc, f64)> = who.iter().map(|k| (r.groups[k.i()].acc, r.groups[k.i()].size / n)).collect();
    list.into_iter().map(|(a, k)| c.econ.ledger.pay(from, a, sum * k, flow)).sum()
}
pub fn send(w: &mut World, from: CountryId, home: CountryId, acc: Acc, musd: f64) -> f64 {
    let a = w.country_mut(from);
    let (gov, fx, rate) = (a.econ.gov, a.econ.fx_dealer, a.econ.m.fx.max(1e-9));
    let sent = a.econ.ledger.pay(gov, fx, musd * rate, Flow::ForeignAid);
    a.econ.x.enter("conflict", -sent, Flow::ForeignAid);
    let b = w.country_mut(home);
    let (fx, back) = (b.econ.fx_dealer, b.econ.m.fx);
    b.econ.ledger.pay(fx, acc, sent / rate * back, Flow::ForeignAid)
}

fn purse(w: &mut World, i: usize, facts: &[Facts]) {
    let m = w.conflict.movements[i].clone();
    let f = &facts[m.home.i()];
    let mut income: Vec<(String, f64)> = vec![];
    let need = m.fighters * match m.band { Band::Mercenary => 6.0 * f.income, Band::Militia => 0.85 * f.income, _ => 0.85 * f.income + 0.0012 * f.fx } / 12.0;
    let mut add = |k: &str, v: f64| if v > 0.0 { income.push((format!("conflict.money.{k}"), v)); };
    let co = w.country_mut(m.home);
    let output: f64 = co.regions.iter().map(|r| r.econ.gdp_y).sum::<f64>().max(1e-12);
    if !matches!(m.band, Band::Mercenary) {
        let (mut tax, mut loot) = (0.0, 0.0);
        for b in &m.bases {
            let Some(r) = co.regions.iter().find(|r| r.id == b.region) else { continue };
            let gdp = co.econ.m.gdp * r.econ.gdp_y / output;
            tax += take(co, b.region, m.acc, gdp * 0.02 * b.hold.powf(1.3) / 12.0);
            loot += take(co, b.region, m.acc, (m.fighters / m.bases.len() as f64 * f.income * 0.35 * (0.4 + f.weak) * (0.6 + 1.2 * cruelty(m.band)) / 12.0).min(0.004 * gdp / 12.0));
        }
        add("tax", tax);
        add("loot", loot);
        let def = m.home;
        let mines = { let v: f64 = co.econ.x.mining.max(0.0); v.min(0.3 * co.econ.m.gdp) };
        if mines > 0.0 && m.held > 0.02 { let v = take(co, m.bases[0].region, m.acc, mines * 0.12 * m.held / 12.0); add("mines", v); }
        let gangs: Vec<(Acc, f64, f64)> = w.gangs.iter().filter(|g| g.home == def).map(|g| (g.acc, g.revenue, g.presence.iter().find(|p| p.0 == def).map_or(0.0, |p| p.1))).collect();
        let co = w.country_mut(m.home);
        let share = match m.band { Band::Cartel => 0.3, Band::Militia => 0.05, _ => 0.05 + 0.25 * m.held };
        let drugs: f64 = gangs.into_iter().map(|(a, rev, here)| { let v = (rev.max(0.0) * here * share).min(0.5 * co.econ.ledger.balance(a).max(0.0)).min(need * 0.5); co.econ.ledger.pay(a, m.acc, v, Flow::Crime) }).sum();
        add("drugs", drugs);
    }
    if m.band == Band::Separatist && m.fighters > 200.0 {
        let hosts: Vec<CountryId> = w.country_ids().filter(|c| *c != m.home && w.country(*c).full() && usd(w.country(*c), w.country(*c).econ.m.gdp) > 1e6).collect();
        if let Some(h) = hosts.get(m.id as usize % hosts.len().max(1)).copied() {
            let give = (need / f.fx * 0.25).min(8.0);
            let a = w.country_mut(h);
            let (fx, rate) = (a.econ.fx_dealer, a.econ.m.fx.max(1e-9));
            let acc = a.regions[0].groups[GroupKind::Professionals.i()].acc;
            let sent = a.econ.ledger.pay(acc, fx, give * rate, Flow::Remittance) / rate;
            let b = w.country_mut(m.home);
            let (fx, back) = (b.econ.fx_dealer, b.econ.m.fx);
            let v = b.econ.ledger.pay(fx, m.acc, sent * back, Flow::Remittance);
            add("diaspora", v);
        }
    }
    let mut foreign = 0.0;
    for b in m.backing.iter().filter(|b| !b.state && b.money > 0.0) { foreign += send(w, b.country, m.home, m.acc, b.money / 12.0); }
    for b in m.backing.iter().filter(|b| b.arms > 0.0) { let c = w.country_mut(b.country); let (gov, a, rate) = (c.econ.gov, c.regions[0].groups[GroupKind::Workers.i()].acc, c.econ.m.fx); let v = c.econ.ledger.pay(gov, a, b.arms / 12.0 * rate, Flow::MilitarySpend); c.econ.x.enter("conflict", -v, Flow::MilitarySpend); }
    add("patron", foreign);
    let place = m.bases[0].region;
    let co = w.country_mut(m.home);
    let have = co.econ.ledger.balance(m.acc);
    let funded = (have / need.max(1e-12)).min(1.0);
    spread(co, place, m.acc, need, &[GroupKind::Jobless, GroupKind::Farmers, GroupKind::Workers, GroupKind::Students], Flow::Crime);
    let rest = co.econ.ledger.balance(m.acc) - need * 6.0;
    let mut bought = 0.0;
    if rest > 0.0 { let fx = co.econ.fx_dealer; bought = co.econ.ledger.pay(m.acc, fx, rest * 0.25, Flow::Import); }
    let arms: f64 = m.backing.iter().filter(|b| !b.state).map(|b| b.arms + if b.training { m.fighters * 0.0002 } else { 0.0 }).sum::<f64>() + bought * 12.0 / f.fx;
    let level = (0.2 + 0.3 * m.held.sqrt() + 0.4 * (arms / (m.fighters * 0.005).max(0.01)).min(1.5) + if matches!(m.band, Band::Mercenary) { 0.4 } else { 0.0 } + 0.1 * (1.0 - f.will).max(0.0)).min(0.95);
    let m = &mut w.conflict.movements[i];
    m.income = income;
    m.need = need;
    let (gifts, full, quota) = (m.backing.iter().filter(|b| !b.state).map(|b| b.money).sum::<f64>().max(1e-9), have / need.max(1e-12), (m.fighters * 0.005).max(0.01));
    let (edge, fighters) = (0.4 + 0.6 * level, m.fighters);
    for b in m.backing.iter_mut().filter(|b| !b.state) {
        let kept = (full - foreign * b.money / gifts / need.max(1e-12)).clamp(0.0, 1.0) / funded.max(1e-9);
        let own = arms - b.arms - if b.training { fighters * 0.0002 } else { 0.0 };
        let lost = 0.4 * ((arms / quota).min(1.5) - (own / quota).clamp(0.0, 1.5));
        b.part = 1.0 - kept.min(1.0) * (1.0 - 0.6 * lost / edge).clamp(0.0, 1.0);
    }
    m.funded += (funded - m.funded) * 0.35;
    m.arms += (level - m.arms) * 0.06;
}

fn mood(w: &World, m: &Movement, b: &Base, s: &Counter, f: &Facts, drive: f64) -> [f64; 10] {
    let r = w.region(b.region);
    let appeal = onset::appeal(m.band);
    let hot = (m.toll() / 1000.0).min(1.0);
    let sin = harsh(s, f) * (0.3 + hot);
    let own = cruelty(m.band) * (0.35 + 0.65 * hot) * (1.3 - 0.6 * m.unity);
    let calm = (0.3 * s.hearts * (1.0 - 0.6 * f.weak) + if s.approach == Strategy::Hearts { 0.05 } else { 0.0 }) * match m.band { Band::Cartel => 0.35, Band::Jihadist => 0.5, _ => 1.0 };
    std::array::from_fn(|i| {
        let g = &r.groups[i];
        let base = match m.band { Band::Separatist => 1.1 * drive.max(0.6 * f.excluded) + 0.25 * f.excluded, Band::Jihadist => 0.35 * f.excluded + 0.35 * r.pop.faith.tension + 0.25 * f.sunni, Band::Cartel => 0.1 + 0.4 * f.weak * f.weak, _ => 0.95 * f.excluded + 0.12 };
        let want = m.lean + base + 0.25 * f.poor * f.weak + 0.5 * g.radicalism + 0.5 * (0.45 - g.approval).max(0.0) + 0.35 * r.unrest + sin + 0.3 * b.hold - own - calm - 0.35 * g.fear.min(0.5);
        (appeal[i] * want).clamp(0.003, 0.92)
    })
}

pub fn month(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let force = deployed(w, facts);
    let mut spent: BTreeMap<CountryId, f64> = BTreeMap::new();
    let today = w.date;
    for i in 0..w.conflict.movements.len() {
        if !w.conflict.movements[i].alive() || w.conflict.movements[i].phase == Course::State { continue; }
        purse(w, i, facts);
        let (rough, faith) = terrain(w, ctx.data, &w.conflict.movements[i]);
        let open = w.conflict.movements[i].backing.iter().filter(|b| !b.state && b.haven).count().max(1) as f64;
        for b in w.conflict.movements[i].backing.iter_mut().filter(|b| !b.state && b.haven) { b.part = 1.0 - (1.0 - b.part) * (1.0 - HAVEN / open / (men_needed(rough, faith) + HAVEN)); }
        let m = w.conflict.movements[i].clone();
        let foe = m.against();
        let f = &facts[foe.i()];
        let s = w.conflict.stances.get(&foe).copied().unwrap_or_default();
        let mut rng = ctx.rng("conflict.month", m.id as u64);
        let Some(a) = force.get(&m.id).copied() else { service(w, i, facts); continue };
        *spent.entry(foe).or_default() += a.men;
        let (x, faith) = standing(w, ctx.data, &m, &a);
        let tempo = m.tempo * KEEP + (1.0 - KEEP * KEEP).sqrt() * TEMPO * rng.normal();
        let pace = (tempo - 0.5 * TEMPO * TEMPO).exp();
        let n = losses(&m, x, &s, f).map(|v| v * pace * (0.45 * rng.normal()).exp() / 1.1);
        let frozen = m.phase == Course::Frozen;
        let people: Vec<f64> = m.bases.iter().map(|b| w.region(b.region).pop.total()).collect();
        let crowd = people.iter().sum::<f64>().max(1e-9);
        let mut bases = m.bases.clone();
        let (mut held, mut pool) = (0.0, 0.0);
        let nation = w.country(m.home).population().max(1e-9);
        let alone = m.band == Band::Separatist && w.country(m.home).regions.len() == 1;
        for (k, b) in bases.iter_mut().enumerate() {
            let share = people[k] / crowd;
            let drive = if m.band == Band::Separatist { onset::drive(w, ctx.data, b.region) } else { 0.0 };
            let want = mood(w, &m, b, &s, f, drive);
            for j in 0..10 { b.support[j] += (want[j] - b.support[j]) * 0.035; }
            let faith = backing(w.region(b.region), &b.support);
            b.cap = (m.fighters * share * m.grip / people[k].max(1.0)).min(if alone { 0.35 } else { 0.95 });
            if !frozen {
                let goal = ground(x, faith, m.band).min(b.cap);
                let step = if goal > b.hold { 0.07 } else { 0.11 };
                b.hold = (b.hold + (goal - b.hold) * step).clamp(0.0, 1.0);
            }
            held += b.hold * people[k] / nation;
            pool += people[k] * 1000.0 * 0.0055 * faith.powf(1.5) * (0.6 + 0.8 * f.poor);
        }
        let own = m.fighters.max(1.0);
        pool *= m.room * if alone { 0.35 } else { 1.0 };
        let most = crowd * 1000.0 * most(m.band) * if alone { 0.35 } else { 1.0 };
        pool /= (1.0 + (pool / most).powi(2)).sqrt();
        let (grow, leave) = if frozen { (0.0, 0.001) } else { (swell(faith) * (1.0 - own / pool.max(20.0)).clamp(-0.6, 1.0) * if own < pool { m.funded.max(0.15) } else { 1.0 }, 0.006 + 0.07 * (1.0 - m.funded) * f64::from(own > 300.0) + if s.amnesty.is_some_and(|d| d > today) && m.band != Band::Jihadist { 0.03 * (1.2 - faith) } else { 0.0 }) };
        let men = (own * (1.0 + grow - leave) - n[0] * 1.35).max(0.0);
        let (shot, gone) = (n[0] * 1.35, own * (leave - grow.min(0.0)));
        let beaten = m.beaten + (shot / (shot + gone).max(1e-9) - m.beaten) / 18.0;
        let odds = m.odds + (x - m.odds) * 0.3;
        let recent: [f64; 3] = std::array::from_fn(|k| m.recent[k] * 11.0 / 12.0 + n[k]);
        {
            let m = &mut w.conflict.movements[i];
            m.bases = bases;
            m.fighters = men;
            (m.tempo, m.beaten) = (tempo, beaten);
            m.peak = m.peak.max(men);
            m.held = held;
            m.odds = odds;
            m.recent = recent;
            m.room *= (0.06 * rng.normal() - 0.002).exp();
            m.grudge *= 0.997;
            for k in 0..3 { m.dead[k] += n[k]; m.year[k] += n[k]; }
            m.unity = (m.unity + 0.004 - 0.012 * (1.0 - m.funded) - 0.004 * f64::from(men > 20_000.0)).clamp(0.2, 1.0);
            m.balance = [("why.conflict.men", (own * edge(&m.clone())).ln()), ("why.conflict.support", faith), ("why.conflict.army", -(a.power.max(1.0)).ln()), ("why.conflict.guests", -(a.guests.max(1.0)).ln())].iter().map(|(k, v)| (k.to_string(), *v)).collect();
        }
        let place = m.bases[rng.weighted(&people).unwrap_or(0)].region;
        for (b, k) in m.bases.iter().zip(&people) { w.warfare.spill(b.region, n.iter().sum::<f64>() * k / crowd); }
        fallen(w.country_mut(foe), home_rules(ctx.data), n[1]);
        kill(w.country_mut(m.home), place, n[0] + n[2]);
        for b in m.backing.iter().filter(|b| b.state && b.troops > 0.0) { let k = n[1] * 0.12 * (b.troops / (b.troops + a.men).max(1.0)); fallen(w.country_mut(b.country), home_rules(ctx.data), k); if let Some(x) = w.conflict.movements[i].backing.iter_mut().find(|x| x.country == b.country) { x.dead += k; } }
        strike(w, i, &n, place, f, &s, &mut rng);
        if men > 0.0 { spreading(w, ctx, i); }
        course(w, i, today);
    }
    bills(w, facts, &spent);
    ruin(w);
    if today.month() == 12 { let y = today.year(); for m in w.conflict.movements.iter_mut().filter(|m| m.alive()) { let v = std::mem::take(&mut m.year); m.years.push((y, v.map(|x| x as f32))); if m.years.len() > 40 { m.years.remove(0); } } }
}

fn service(w: &mut World, i: usize, facts: &[Facts]) {
    let m = &mut w.conflict.movements[i];
    let f = &facts[m.home.i()];
    let s = w.conflict.stances.get(&m.home).copied().unwrap_or_default();
    if m.band == Band::Militia {
        let goal = s.militias * 0.35 * f.men;
        m.fighters += (goal - m.fighters) * if goal > m.fighters { 0.12 } else { 0.05 };
        m.peak = m.peak.max(m.fighters);
        m.unity = (m.unity + 0.01 * (m.funded - 0.7)).clamp(0.2, 1.0);
    } else { m.fighters *= 1.0 - 0.15 * (1.0 - m.funded); }
}

fn strike(w: &mut World, i: usize, n: &[f64; 3], place: RegionId, f: &Facts, s: &Counter, rng: &mut Rng) {
    let m = w.conflict.movements[i].clone();
    let home = m.home;
    let sin = harsh(s, f);
    let big = 14.0 + 0.035 * m.toll();
    if n[2] > big && w.date.months_since(w.conflict.movements[i].since) >= 0 {
        let theirs = cruelty(m.band) / (cruelty(m.band) + sin).max(1e-9);
        let blame = rng.f() < theirs;
        w.conflict.movements[i].atrocities += 1.0;
        let key = if !blame { "conflict.massacre_state" } else if rng.f() < 0.6 { "conflict.bombing" } else { "conflict.massacre" };
        let dead = (n[2] * rng.range(0.35, 0.7)).round();
        let cause = w.cause(None, "cause.conflict.atrocity", args! {"name" => m.name.clone(), "region" => E::Region(place)}, false);
        w.emit(Event::new(key, (38.0 + 9.0 * (dead / 20.0).max(1.0).ln()).min(74.0)).country(if blame { home } else { m.against() }).entity(E::Region(place)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(m.against()), "region" => E::Region(place), "dead" => dead}));
        w.impact(cref(home), -0.05, 0.0, cause);
        if !blame { let c = &mut w.country_mut(m.against()).politics; c.legitimacy = (c.legitimacy - 0.006).max(0.05); }
    }
    if m.phase != Course::Frozen && m.fighters > 60.0 {
        let hunt = 0.02 * m.odds.min(2.0) * f.quality.min(1.5);
        if rng.chance(hunt.min(0.05)) && let Some(p) = m.leader.filter(|p| w.person(*p).active()) {
            let cause = w.cause(Some(m.against()), "cause.conflict.hunt", args! {"name" => m.name.clone(), "country" => cref(m.against())}, false);
            w.person_mut(p).status = LifeStatus::Dead;
            w.conflict.movements[i].unity *= 0.8;
            w.conflict.movements[i].leader = None;
            w.emit(Event::new("conflict.leader_killed", 50.0).country(m.against()).entity(E::Person(p)).entity(E::Region(place)).cause(cause).args(args! {"name" => m.name.clone(), "leader" => E::Person(p), "country" => cref(m.against()), "region" => E::Region(place)}));
        }
    }
}
pub fn heirs(w: &mut World, ctx: &Ctx) {
    for i in 0..w.conflict.movements.len() {
        let m = &w.conflict.movements[i];
        if !m.alive() || m.leader.is_some_and(|p| w.person(p).active()) { continue; }
        let (band, home, r, id) = (m.band, m.home, m.bases[0].region, m.id);
        let p = onset::head(w, ctx, band, home, r, &mut ctx.rng("conflict.heir", id as u64));
        w.conflict.movements[i].leader = Some(p);
    }
}

fn spreading(w: &mut World, ctx: &Ctx, i: usize) {
    let m = &w.conflict.movements[i];
    let co = w.country(m.home);
    if co.regions.len() == m.bases.len() || co.regions.len() < 2 || m.bases.len() > 9 { return; }
    let strong = m.bases.iter().map(|b| b.hold).sum::<f64>() / m.bases.len() as f64;
    if strong < 0.4 { return; }
    let whole = if m.band == Band::Separatist { ni_nations::territory::poll::whole(w, ctx.data, m.bases[0].region) } else { vec![] };
    let n = w.network.regions;
    let near = w.network.edges.iter().filter(|e| e.a < n && e.b < n).filter_map(|e| { let (a, b) = (RegionId(e.a as u16), RegionId(e.b as u16)); if m.base(a).is_some() && m.base(b).is_none() { Some(b) } else if m.base(b).is_some() && m.base(a).is_none() { Some(a) } else { None } })
        .filter(|r| w.owner(*r) == m.home && w.region(*r).occupied_by.is_none() && (m.band != Band::Separatist || whole.contains(r) && *r != co.capital)).min();
    if let Some(r) = near { let support = m.bases[0].support.map(|x| 0.35 * x); w.conflict.movements[i].bases.push(Base { region: r, support, hold: 0.0, cap: 0.0 }); }
}

fn course(w: &mut World, i: usize, today: Date) {
    let m = w.conflict.movements[i].clone();
    let toll = m.toll();
    let age = if m.seeded { 240 } else { today.months_since(m.opened.unwrap_or(m.founded)).max(6) };
    let pace = toll / (1.0 - (11.0f64 / 12.0).powi(age));
    let home = m.home;
    let place = m.bases[0].region;
    let tell = |key: &str, big: f64, m: &Movement| Event::new(key, big).country(home).entity(E::Region(place)).cause(m.cause).args(args! {"name" => m.name.clone(), "country" => cref(home), "region" => E::Region(place), "dead" => m.toll().round(), "share" => (m.held * 100.0).round(), "men" => (m.fighters / 100.0).round() * 100.0});
    if m.phase == Course::Frozen { return; }
    let mut next = m.phase;
    if m.year.iter().sum::<f64>() >= OPENED && m.phase == Course::Cells { next = Course::Insurgency; }
    if m.phase == Course::Insurgency && pace >= WAR * 1.1 { next = Course::War; }
    if m.phase == Course::War && pace < WAR * 0.6 { next = Course::Insurgency; }
    if m.phase == Course::Insurgency && toll < OPENED * 0.5 { next = Course::Cells; }
    if next != m.phase {
        w.conflict.movements[i].phase = next;
        w.conflict.movements[i].since = today;
        if next == Course::Insurgency && m.phase == Course::Cells {
            let again = m.opened.is_some();
            w.conflict.movements[i].opened = m.opened.or(Some(today));
            w.emit(tell(if again { "conflict.resumed" } else { "conflict.began" }, if again { 48.0 } else { 62.0 }, &m));
        }
        if next == Course::War { w.emit(tell("conflict.war", 78.0, &m)); }
    }
    let gate = if m.held > 0.5 { 3 } else if m.held > 0.25 { 2 } else if m.held > 0.08 { 1 } else { 0 };
    if gate > m.warned { w.conflict.movements[i].warned = gate; if !m.seeded || gate > 1 { w.emit(tell("conflict.ground", 52.0 + 8.0 * f64::from(gate), &m)); } }
    let quiet = toll < OPENED;
    let q = &mut w.conflict.movements[i].quiet;
    *q = if quiet { *q + 1 } else { 0 };
}

fn bills(w: &mut World, facts: &[Facts], men: &BTreeMap<CountryId, f64>) {
    let list: Vec<CountryId> = w.conflict.stances.keys().copied().chain(men.keys().copied()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|c| w.country(*c).alive()).collect();
    for c in list {
        let on = men.get(&c).copied().unwrap_or(0.0);
        let s = w.conflict.stances.entry(c).or_default();
        s.men = on;
        let s = *s;
        let f = &facts[c.i()];
        let places: Vec<RegionId> = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c).flat_map(|m| m.bases.iter().map(|b| b.region)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let hired: Vec<(Acc, f64)> = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c && matches!(m.band, Band::Militia | Band::Mercenary) && m.foe.is_none()).map(|m| (m.acc, m.need * if m.band == Band::Militia { 0.7 } else { 1.05 })).collect();
        let co = w.country_mut(c);
        let gov = co.econ.gov;
        let mut sum = 0.0;
        if let (true, Some(r)) = (s.approach != Strategy::Contain, places.first()) { sum += spread(co, *r, gov, (f.effort - 0.15).max(0.0) * on * f.income * 1.2 / 12.0, &[GroupKind::PublicServants], Flow::MilitarySpend); }
        if s.hearts > 0.0 { for r in &places { sum += spread(co, *r, gov, s.hearts * 0.006 * co.econ.m.gdp / 12.0 / places.len() as f64, &[GroupKind::Farmers, GroupKind::Workers, GroupKind::Jobless, GroupKind::Students], Flow::MilitarySpend); } }
        for (a, v) in hired { sum += co.econ.ledger.pay(gov, a, v, Flow::MilitarySpend); }
        if sum > 0.0 { co.econ.x.enter("conflict", -sum, Flow::MilitarySpend); }
        w.conflict.stances.get_mut(&c).unwrap().spent = sum;
    }
}

fn ruin(w: &mut World) {
    let places: Vec<RegionId> = w.conflict.movements.iter().filter(|m| m.alive()).flat_map(|m| m.bases.iter().map(|b| b.region)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for r in places {
        let now = harm(w, r);
        let was = w.conflict.harm0.get(&r).copied().unwrap_or(0.0);
        if let Some(x) = w.conflict.harm0.get_mut(&r) { *x += ((now.min(*x)) - *x) / 60.0; }
        let more = (now - was).max(0.0);
        if more > 0.03 { let n = w.network.regions; for e in w.network.edges.iter_mut().filter(|e| (e.a == r.0 || e.b == r.0) && e.a < n && e.b < n && !matches!(e.mode, Mode::Sea)) { let gap = 0.7 * more - e.damage; if gap > 0.0 { e.damage += 0.03 + 0.15 * gap; } } }
        let x = w.region_mut(r);
        if more > x.damage { x.damage += (more - x.damage) * 0.08 + 0.006; }
        if more > 0.0 { x.unrest = (x.unrest + 0.05 * more).min(1.0); }
        let s = w.conflict.scars.entry(r).or_default();
        *s = s.max((now * 2.0).min(1.0));
    }
    for s in w.conflict.scars.values_mut() { *s *= 1.0 - 1.0 / 144.0; }
    let hurt: Vec<(CountryId, f64, CauseId)> = w.conflict.movements.iter().filter(|m| m.alive() && m.phase.armed()).map(|m| (m.against(), ((m.toll() - m.toll0).max(0.0) / (w.country(m.against()).population() * 1000.0) * 4000.0 + 0.3 * m.held).min(0.5), m.cause)).collect();
    for (c, v, cause) in hurt {
        if v < 0.01 { continue; }
        w.impact(cref(c), -0.12 * v, 0.0, cause);
        let p = &mut w.country_mut(c).politics;
        p.legitimacy = (p.legitimacy - 0.004 * v).max(0.05);
        p.stability = (p.stability - 0.01 * v).max(0.03);
    }
}

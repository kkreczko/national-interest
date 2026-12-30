use crate::{rules::{Rules, rules}, book::*, facts::*, onset};
use ni_core::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

pub fn edge(rule: &Rules, m: &Movement) -> f64 { (rule.fight.edge_arms[0] + rule.fight.edge_arms[1] * m.arms) * (rule.fight.edge_unity[0] + rule.fight.edge_unity[1] * m.unity) }
fn harsh(rule: &Rules, s: &Counter, f: &Facts) -> f64 { (rule.fight.harsh.of(s.approach) + rule.fight.harsh_militias * s.militias) * (rule.fight.harsh_weak + f.weak) }

#[derive(Clone, Copy, Debug, Default)]
pub struct Against { pub men: f64, pub power: f64, pub guests: f64 }

fn under(w: &World, m: &Movement) -> f64 { (m.bases.iter().map(|b| b.hold * w.region(b.region).pop.total()).sum::<f64>() / w.country(m.home).population().max(1e-9)).min(1.0) }

pub fn deployed(rule: &Rules, w: &World, facts: &[Facts]) -> BTreeMap<u32, Against> {
    let mut out = BTreeMap::new();
    let c = &w.conflict;
    let mut load: BTreeMap<CountryId, f64> = BTreeMap::new();
    let weight = |m: &Movement| m.fighters * (1.0 + rule.fight.weight_held * m.held) * if m.phase == Course::Frozen { rule.fight.weight_frozen } else { 1.0 };
    let fights = |m: &&Movement| m.alive() && m.phase != Course::State && !matches!(m.band, Band::Militia | Band::Mercenary) || m.alive() && m.band == Band::Militia && m.foe.is_some();
    for m in c.movements.iter().filter(fights) { *load.entry(m.against()).or_default() += weight(m); }
    for m in c.movements.iter().filter(fights) {
        let foe = m.against();
        let f = &facts[foe.i()];
        let share = weight(m) / load[&foe].max(1.0);
        let small = (m.fighters * rule.fight.load_ratio / (f.men + f.police).max(1.0)).min(1.0);
        let part = share * small.max(1e-4).powf(rule.fight.load_power);
        let sent = f.effort * part;
        let (army, police) = (f.men * (sent + (1.0 - sent).max(0.0) * under(w, m)), rule.fight.police_sent * f.police * part);
        let helpers: f64 = c.movements.iter().filter(|x| x.alive() && x.id != m.id && x.home == foe && x.foe.is_none() && matches!(x.band, Band::Militia | Band::Mercenary)).map(|x| x.fighters * edge(rule, x)).sum::<f64>() * share;
        let guests: f64 = m.backing.iter().filter(|b| b.state).map(|b| b.troops * facts[b.country.i()].quality.clamp(rule.fight.guest_quality[0], rule.fight.guest_quality[1]) * rule.fight.guest_worth).sum::<f64>() + w.orgs.missions.iter().filter(|x| x.host == foe && x.ended.is_none()).map(|x| x.strength() * rule.fight.mission_worth).sum::<f64>() * share;
        out.insert(m.id, Against { men: army + police, power: (army * f.quality + rule.fight.police_worth * police) * f.will + helpers + guests, guests });
    }
    out
}

pub fn worth(rule: &Rules, m: &Movement) -> f64 {
    let gear = (m.arms * rule.fight.arms_full * 1000.0 / rule.facts.gear).clamp(rule.facts.gear_range[0], rule.facts.gear_range[1]).powf(rule.facts.gear_power);
    let taught = f64::from(m.backing.iter().any(|b| !b.state && b.training));
    gear * (rule.facts.trained[0] + rule.facts.trained[1] * taught) * (rule.facts.supplied[0] + rule.facts.supplied[1] * m.funded) * (rule.fight.edge_unity[0] + rule.fight.edge_unity[1] * m.unity)
}
pub fn whole(rule: &Rules, w: &World, facts: &[Facts], m: &Movement) -> f64 {
    let foe = m.against();
    let f = &facts[foe.i()];
    let hired: f64 = w.conflict.movements.iter().filter(|x| x.alive() && x.home == foe && x.foe.is_none() && matches!(x.band, Band::Militia | Band::Mercenary)).map(|x| x.fighters * worth(rule, x)).sum();
    let guests: f64 = m.backing.iter().filter(|b| b.state).map(|b| b.troops * facts[b.country.i()].quality).sum();
    let peace: f64 = w.orgs.missions.iter().filter(|x| x.host == foe && x.ended.is_none()).map(|x| x.strength()).sum();
    f.army() + rule.fight.police_worth * f.police * f.will + hired + guests + peace
}

pub fn standing(w: &World, d: &GameData, m: &Movement, a: &Against) -> (f64, f64) {
    let rule = rules(d);
    let b = book(d);
    let (mut rough, mut faith, mut n) = (0.0, 0.0, 0.0);
    for x in &m.bases {
        let r = w.region(x.region);
        let k = r.pop.total();
        n += k;
        rough += b.rough(d, x.region) * k;
        faith += backing(r, &x.support) * k;
    }
    let (rough, faith) = (rough / n.max(1e-9), faith / n.max(1e-9));
    let haven = m.backing.iter().any(|x| !x.state && x.haven);
    let need = m.fighters * edge(rule, m) * rule.fight.ratio * (rule.fight.need[0] + rule.fight.need[1] * rough + rule.fight.need[2] * faith + if haven { rule.fight.need[3] } else { 0.0 });
    (a.power / need.max(1.0) * m.tilt, faith)
}
pub fn backing(r: &Region, s: &[f64; 10]) -> f64 { let n: f64 = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9); r.groups.iter().zip(s).map(|(g, x)| g.size * x).sum::<f64>() / n }

pub fn ground(rule: &Rules, x: f64, faith: f64, b: Band) -> f64 { 1.0 / (1.0 + rule.fight.ground * x.powf(rule.fight.ground_power)) * (rule.fight.ground_faith[0] + rule.fight.ground_faith[1] * (faith * rule.fight.ground_full).min(1.0)) * if b == Band::Cartel { rule.fight.ground_cartel } else { 1.0 } }
fn implied(rule: &Rules, h: f64, faith: f64, b: Band) -> f64 { ((ground(rule, 0.0, faith, b) / h.max(rule.fight.implied_least) - 1.0).max(0.0) / rule.fight.ground).powf(1.0 / rule.fight.ground_power).clamp(rule.fight.implied[0], rule.fight.implied[1]) }
fn swell(rule: &Rules, faith: f64) -> f64 { rule.fight.swell[0] + rule.fight.swell[1] * faith }
fn crowd(rule: &Rules, w: &World, bases: &[Base], f: &Facts) -> f64 { bases.iter().map(|b| w.region(b.region).pop.total() * 1000.0 * rule.fight.ready * backing(w.region(b.region), &b.support).powf(rule.fight.ready_power) * (rule.fight.ready_poor[0] + rule.fight.ready_poor[1] * f.poor)).sum::<f64>() }
pub fn joiners(rule: &Rules, w: &World, m: &Movement, bases: &[Base], f: &Facts) -> f64 {
    let part = if m.band == Band::Separatist && w.country(m.home).regions.len() == 1 { rule.fight.alone } else { 1.0 };
    let people = bases.iter().map(|b| w.region(b.region).pop.total()).sum::<f64>();
    let pool = crowd(rule, w, bases, f) * m.room * part;
    pool / (1.0 + (pool / (people.max(1e-9) * 1000.0 * rule.fight.most.of(m.band) * part)).powi(2)).sqrt()
}
pub fn losses(rule: &Rules, m: &Movement, x: f64, s: &Counter, f: &Facts) -> [f64; 3] {
    if m.phase == Course::Frozen { let k = rule.fight.frozen_toll * m.fighters.min(rule.fight.crowd_size); return [k * rule.fight.frozen_parts[0], k * rule.fight.frozen_parts[1], k * rule.fight.frozen_parts[2]]; }
    let bold = 1.0 + rule.fight.bold * m.held;
    let force = rule.fight.push.of(s.approach);
    let crowd = (rule.fight.crowd_size / m.fighters.max(1.0)).min(1.0).powf(rule.fight.crowd_power);
    [rule.fight.toll_rebels * m.fighters * x.clamp(rule.fight.toll_odds[0], rule.fight.toll_odds[1]).sqrt() * force * bold * crowd, rule.fight.toll_state * m.fighters * edge(rule, m) * bold * crowd * (rule.fight.toll_press[0] + rule.fight.toll_press[1] * x.min(1.0)), rule.fight.toll_people * m.fighters * (rule.fight.toll_people_by[0] + rule.fight.toll_people_by[1] * rule.fight.cruelty.of(m.band) + rule.fight.toll_people_by[2] * harsh(rule, s, f)) * crowd].map(|v| v * rule.fight.deadly)
}

pub fn anchor(w: &mut World, ctx: &Ctx, facts: &[Facts], i: usize, a: &Against) {
    let rule = rules(ctx.data);
    let m = w.conflict.movements[i].clone();
    let foe = m.against();
    let (f, home) = (&facts[foe.i()], &facts[m.home.i()]);
    let s = w.conflict.stances.get(&foe).copied().unwrap_or_default();
    let (raw, faith) = standing(w, ctx.data, &m, a);
    let hold = m.bases.iter().map(|b| b.hold).sum::<f64>() / m.bases.len() as f64;
    let want = implied(rule, hold, faith, m.band);
    let tilt = if hold < rule.fight.anchor_free && raw > want { 1.0 } else { (want / raw.max(1e-6)).clamp(rule.fight.anchor_tilt[0], rule.fight.anchor_tilt[1]) };
    let x = raw * tilt;
    let n = losses(rule, &m, x, &s, f).map(|v| v * 12.0);
    let part = 1.0 - (rule.fight.quit + rule.fight.wounded * n[0] / 12.0 / m.fighters.max(1.0)) / swell(rule, faith);
    let room = (m.fighters / part.clamp(rule.fight.anchor_part, 1.0) / (crowd(rule, w, &m.bases, home) * if m.band == Band::Separatist && w.country(m.home).regions.len() == 1 { rule.fight.alone } else { 1.0 }).max(1.0)).clamp(rule.fight.anchor_room[0], rule.fight.anchor_room[1]);
    let people: Vec<f64> = m.bases.iter().map(|b| w.region(b.region).pop.total()).collect();
    let sum = people.iter().sum::<f64>().max(1e-9);
    let mut probe = Movement { recent: n, ..m.clone() };
    let drives: Vec<f64> = m.bases.iter().map(|b| if m.band == Band::Separatist { onset::drive(w, ctx.data, b.region) } else { 0.0 }).collect();
    let (mut low, mut high) = (-2.0, 2.0);
    for _ in 0..22 {
        probe.lean = 0.5 * (low + high);
        let v = m.bases.iter().zip(&people).zip(&drives).map(|((b, k), d)| backing(w.region(b.region), &mood(rule, w, &probe, b, &s, f, *d)) * k).sum::<f64>() / sum;
        if v < faith { low = probe.lean; } else { high = probe.lean; }
    }
    let lean = probe.lean;
    let grip = m.bases.iter().zip(&people).map(|(b, k)| rule.fight.grip_spare * b.hold * k / (m.fighters * k / sum).max(1.0)).fold(rule.fight.grip_none, f64::max);
    let nation = w.country(m.home).population().max(1e-9);
    let year = w.date.year();
    let m = &mut w.conflict.movements[i];
    m.recent = n;
    m.held = m.bases.iter().zip(&people).map(|(b, k)| b.hold * k).sum::<f64>() / nation;
    let long = f64::from(year - m.founded.year()).min(rule.fight.past_years) * rule.fight.past_rate;
    m.dead = n.map(|v| v * long);
    (m.odds, m.tilt, m.room, m.lean, m.grip) = (x, tilt, room, lean, grip);
    m.toll0 = n.iter().sum();
    if m.phase == Course::Insurgency && m.toll0 >= rule.fight.war { m.phase = Course::War; }
    if m.phase == Course::Insurgency && m.toll0 < rule.fight.opened * rule.fight.opened_start { m.phase = Course::Cells; }
}
pub fn warm(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let rule = rules(ctx.data);
    let force = deployed(rule, w, facts);
    let mut seen: [Vec<f64>; 4] = Default::default();
    for i in 0..w.conflict.movements.len() {
        let Some(a) = force.get(&w.conflict.movements[i].id) else { continue };
        let frozen = w.conflict.movements[i].phase == Course::Frozen;
        anchor(w, ctx, facts, i, a);
        let m = &w.conflict.movements[i];
        if m.band == Band::Cartel { seen[3].push(m.room.ln()); } else if !frozen { for (l, v) in seen.iter_mut().zip([m.tilt.ln(), m.room.ln(), m.lean]) { l.push(v); } }
    }
    w.conflict.spread = seen.map(|v| { let n = v.len().max(1) as f64; let a = v.iter().sum::<f64>() / n; [a, (v.iter().map(|x| (x - a) * (x - a)).sum::<f64>() / n).sqrt()] });
    let grudge: Vec<f64> = w.conflict.movements.iter().map(|m| if m.phase.armed() { let best = crate::ends::TERMS.iter().filter(|t| **t != "independence").map(|t| crate::ends::willing(rule, w, m, t)).fold(f64::MIN, f64::max); (best.max(0.0) + rule.fight.grudge[0] + rule.fight.grudge[1] * Rng::derive(w.seed, 0, "conflict.grudge", m.id as u64).f()).min(rule.fight.grudge[2]) } else { 0.0 }).collect();
    for (m, v) in w.conflict.movements.iter_mut().zip(grudge) { m.grudge = v; }
    let regions: Vec<RegionId> = w.conflict.movements.iter().flat_map(|m| m.bases.iter().map(|b| b.region)).collect();
    for r in regions { let v = harm(rule, w, r); w.conflict.harm0.insert(r, v); }
}

pub fn harm(rule: &Rules, w: &World, r: RegionId) -> f64 {
    let (mut dead, mut held) = (0.0, 0.0);
    for m in w.conflict.movements.iter().filter(|m| m.alive()) {
        let Some(b) = m.base(r) else { continue };
        let all: f64 = m.bases.iter().map(|x| w.region(x.region).pop.total()).sum::<f64>().max(1e-9);
        dead += m.toll() * w.region(r).pop.total() / all;
        if m.phase != Course::Frozen { held += b.hold; }
    }
    let rate = dead / (w.region(r).pop.total() / 100.0).max(1.0);
    if rate <= rule.fight.harm_from { return 0.0; }
    (rule.fight.harm_rate * rate.powf(rule.fight.harm_power) + rule.fight.harm_held * held.min(1.0)).min(rule.fight.harm_most)
}

fn kill(rule: &Rules, c: &mut Country, r: RegionId, dead: f64) {
    let Some(r) = c.regions.iter_mut().find(|x| x.id == r) else { return };
    let base = r.pop.aged(15, 60).max(1e-9);
    let k = (dead / 1000.0 / base).min(rule.fight.kill_most);
    for b in &mut r.pop.ages[3..12] { for e in b { *e *= 1.0 - k; } }
}
fn fallen(rule: &Rules, c: &mut Country, h: &HomeRules, dead: f64) {
    c.mourn(h, dead);
    let men: f64 = c.forces.units.iter().filter(|u| matches!(u.duty, Duty::Reserve | Duty::Garrison)).map(|u| u.men).sum();
    if men > 0.0 { let k = (rule.fight.fallen_men * dead / men).min(rule.fight.fallen_most); for u in c.forces.units.iter_mut().filter(|u| matches!(u.duty, Duty::Reserve | Duty::Garrison)) { u.men *= 1.0 - k; } }
}

fn take(rule: &Rules, c: &mut Country, r: RegionId, acc: Acc, sum: f64) -> f64 {
    let Some(r) = c.regions.iter().find(|x| x.id == r) else { return 0.0 };
    let n: f64 = r.groups.iter().map(|g| g.size * g.income.max(1e-9)).sum::<f64>().max(1e-12);
    let list: Vec<(Acc, f64)> = r.groups.iter().map(|g| (g.acc, g.size * g.income.max(1e-9) / n)).collect();
    list.into_iter().map(|(a, k)| { let v = (sum * k).min(rule.fight.take_most * c.econ.ledger.balance(a).max(0.0)); c.econ.ledger.pay(a, acc, v, Flow::Crime) }).sum()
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

fn purse(rule: &Rules, w: &mut World, i: usize, facts: &[Facts]) {
    let m = w.conflict.movements[i].clone();
    let f = &facts[m.home.i()];
    let mut income: Vec<(String, f64)> = vec![];
    let need = m.fighters * match m.band { Band::Mercenary => rule.fight.hired_pay * f.income, Band::Militia => rule.fight.pay * f.income, _ => rule.fight.pay * f.income + rule.fight.kit * f.fx } / 12.0;
    let mut add = |k: &str, v: f64| if v > 0.0 { income.push((format!("conflict.money.{k}"), v)); };
    let co = w.country_mut(m.home);
    let output: f64 = co.regions.iter().map(|r| r.econ.gdp_y).sum::<f64>().max(1e-12);
    if !matches!(m.band, Band::Mercenary) {
        let (mut tax, mut loot) = (0.0, 0.0);
        for b in &m.bases {
            let Some(r) = co.regions.iter().find(|r| r.id == b.region) else { continue };
            let gdp = co.econ.m.gdp * r.econ.gdp_y / output;
            tax += take(rule, co, b.region, m.acc, gdp * rule.fight.tax * b.hold.powf(rule.fight.tax_power) / 12.0);
            loot += take(rule, co, b.region, m.acc, (m.fighters / m.bases.len() as f64 * f.income * rule.fight.loot * (rule.fight.loot_weak + f.weak) * (rule.fight.loot_cruel[0] + rule.fight.loot_cruel[1] * rule.fight.cruelty.of(m.band)) / 12.0).min(rule.fight.loot_most * gdp / 12.0));
        }
        add("tax", tax);
        add("loot", loot);
        let def = m.home;
        let mines = { let v: f64 = co.econ.x.mining.max(0.0); v.min(rule.fight.mines_most * co.econ.m.gdp) };
        if mines > 0.0 && m.held > rule.fight.mines_from { let v = take(rule, co, m.bases[0].region, m.acc, mines * rule.fight.mines * m.held / 12.0); add("mines", v); }
        let gangs: Vec<(Acc, f64, f64)> = w.gangs.iter().filter(|g| g.home == def).map(|g| (g.acc, g.revenue, g.presence.iter().find(|p| p.0 == def).map_or(0.0, |p| p.1))).collect();
        let co = w.country_mut(m.home);
        let share = match m.band { Band::Cartel => rule.fight.drugs_cartel, Band::Militia => rule.fight.drugs[0], _ => rule.fight.drugs[0] + rule.fight.drugs[1] * m.held };
        let drugs: f64 = gangs.into_iter().map(|(a, rev, here)| { let v = (rev.max(0.0) * here * share).min(rule.fight.drugs_most[0] * co.econ.ledger.balance(a).max(0.0)).min(need * rule.fight.drugs_most[1]); co.econ.ledger.pay(a, m.acc, v, Flow::Crime) }).sum();
        add("drugs", drugs);
    }
    if m.band == Band::Separatist && m.fighters > rule.fight.diaspora_from {
        let hosts: Vec<CountryId> = w.country_ids().filter(|c| *c != m.home && w.country(*c).full() && usd(w.country(*c), w.country(*c).econ.m.gdp) > rule.fight.diaspora_host).collect();
        if let Some(h) = hosts.get(m.id as usize % hosts.len().max(1)).copied() {
            let give = (need / f.fx * rule.fight.diaspora).min(rule.fight.diaspora_most);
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
    let rest = co.econ.ledger.balance(m.acc) - need * rule.fight.saved;
    let mut bought = 0.0;
    if rest > 0.0 { let fx = co.econ.fx_dealer; bought = co.econ.ledger.pay(m.acc, fx, rest * rule.fight.bought, Flow::Import); }
    let arms: f64 = m.backing.iter().filter(|b| !b.state).map(|b| b.arms + if b.training { m.fighters * rule.fight.training } else { 0.0 }).sum::<f64>() + bought * 12.0 / f.fx;
    let level = (rule.fight.arms_level[0] + rule.fight.arms_level[1] * m.held.sqrt() + rule.fight.arms_level[2] * (arms / (m.fighters * rule.fight.arms_full).max(0.01)).min(rule.fight.arms_most) + if matches!(m.band, Band::Mercenary) { rule.fight.arms_hired } else { 0.0 } + rule.fight.arms_loot * (1.0 - f.will).max(0.0)).min(rule.fight.arms_cap);
    let m = &mut w.conflict.movements[i];
    m.income = income;
    m.need = need;
    m.funded += (funded - m.funded) * rule.fight.funded_pace;
    m.arms += (level - m.arms) * rule.fight.arms_pace;
}

fn mood(rule: &Rules, w: &World, m: &Movement, b: &Base, s: &Counter, f: &Facts, drive: f64) -> [f64; 10] {
    let r = w.region(b.region);
    let appeal = onset::appeal(rule, m.band);
    let hot = (m.toll() / rule.fight.hot).min(1.0);
    let sin = harsh(rule, s, f) * (rule.fight.sin_cold + hot);
    let own = rule.fight.cruelty.of(m.band) * (rule.fight.own_cruel[0] + rule.fight.own_cruel[1] * hot) * (rule.fight.own_unity[0] - rule.fight.own_unity[1] * m.unity);
    let calm = (rule.fight.hearts * s.hearts * (1.0 - rule.fight.hearts_weak * f.weak) + if s.approach == Strategy::Hearts { rule.fight.hearts_way } else { 0.0 }) * rule.fight.hearts_band.of(m.band);
    std::array::from_fn(|i| {
        let g = &r.groups[i];
        let base = match m.band { Band::Separatist => rule.fight.base_drive * drive.max(rule.fight.base_excluded[0] * f.excluded) + rule.fight.base_excluded[1] * f.excluded, Band::Jihadist => rule.fight.base_jihadist[0] * f.excluded + rule.fight.base_jihadist[1] * r.pop.faith.tension + rule.fight.base_jihadist[2] * f.sunni, Band::Cartel => rule.fight.base_cartel[0] + rule.fight.base_cartel[1] * f.weak * f.weak, _ => rule.fight.base_other[0] * f.excluded + rule.fight.base_other[1] };
        let want = m.lean + base + rule.fight.want_poor * f.poor * f.weak + rule.fight.want_radical * g.radicalism + rule.fight.want_anger * (rule.fight.want_content - g.approval).max(0.0) + rule.fight.want_unrest * r.unrest + sin + rule.fight.want_held * b.hold - own - calm - rule.fight.want_fear * g.fear.min(rule.fight.fear_most);
        (appeal[i] * want).clamp(rule.fight.support[0], rule.fight.support[1])
    })
}

pub fn month(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let rule = rules(ctx.data);
    let force = deployed(rule, w, facts);
    let mut spent: BTreeMap<CountryId, f64> = BTreeMap::new();
    let today = w.date;
    for i in 0..w.conflict.movements.len() {
        if !w.conflict.movements[i].alive() || w.conflict.movements[i].phase == Course::State { continue; }
        purse(rule, w, i, facts);
        let m = w.conflict.movements[i].clone();
        let foe = m.against();
        let f = &facts[foe.i()];
        let s = w.conflict.stances.get(&foe).copied().unwrap_or_default();
        let mut rng = ctx.rng("conflict.month", m.id as u64);
        let Some(a) = force.get(&m.id).copied() else { service(rule, w, i, facts); continue };
        *spent.entry(foe).or_default() += a.men;
        let (x, faith) = standing(w, ctx.data, &m, &a);
        let tempo = m.tempo * rule.fight.keep + (1.0 - rule.fight.keep * rule.fight.keep).sqrt() * rule.fight.tempo * rng.normal();
        let pace = (tempo - 0.5 * rule.fight.tempo * rule.fight.tempo).exp();
        let n = losses(rule, &m, x, &s, f).map(|v| v * pace * (rule.fight.scatter * rng.normal()).exp() / rule.fight.scatter_mean);
        let frozen = m.phase == Course::Frozen;
        let people: Vec<f64> = m.bases.iter().map(|b| w.region(b.region).pop.total()).collect();
        let crowd = people.iter().sum::<f64>().max(1e-9);
        let mut bases = m.bases.clone();
        let mut held = 0.0;
        let nation = w.country(m.home).population().max(1e-9);
        let alone = m.band == Band::Separatist && w.country(m.home).regions.len() == 1;
        for (k, b) in bases.iter_mut().enumerate() {
            let share = people[k] / crowd;
            let drive = if m.band == Band::Separatist { onset::drive(w, ctx.data, b.region) } else { 0.0 };
            let want = mood(rule, w, &m, b, &s, f, drive);
            for j in 0..10 { b.support[j] += (want[j] - b.support[j]) * rule.fight.support_pace; }
            let faith = backing(w.region(b.region), &b.support);
            b.cap = (m.fighters * share * m.grip / people[k].max(1.0)).min(if alone { rule.fight.alone } else { rule.fight.hold_most });
            if !frozen {
                let others: f64 = w.conflict.movements.iter().filter(|o| o.alive() && o.id != m.id).filter_map(|o| o.base(b.region)).map(|o| o.hold).sum();
                let goal = ground(rule, x, faith, m.band).min(b.cap).min((1.0 - others).max(0.0));
                let step = if goal > b.hold { rule.fight.hold_pace[0] } else { rule.fight.hold_pace[1] };
                b.hold = (b.hold + (goal - b.hold) * step).clamp(0.0, 1.0);
            }
            held += b.hold * people[k] / nation;
        }
        let own = m.fighters.max(1.0);
        let pool = joiners(rule, w, &m, &bases, f);
        let (grow, leave) = if frozen { (0.0, rule.fight.quit_frozen) } else { (swell(rule, faith) * (1.0 - own / pool.max(rule.fight.pool_least)).clamp(rule.fight.shrink_most, 1.0) * if own < pool { m.funded.max(rule.fight.funded_least) } else { 1.0 }, rule.fight.quit + rule.fight.quit_unpaid * (1.0 - m.funded) * f64::from(own > rule.fight.quit_from) + if s.amnesty.is_some_and(|d| d > today) && m.band != Band::Jihadist { rule.fight.amnesty * (rule.fight.amnesty_faith - faith) } else { 0.0 }) };
        let men = (own * (1.0 + grow - leave) - n[0] * rule.fight.wounded).max(0.0);
        let (shot, gone) = (n[0] * rule.fight.wounded, own * (leave - grow.min(0.0)));
        let beaten = m.beaten + (shot / (shot + gone).max(1e-9) - m.beaten) / rule.fight.beaten_pace;
        let odds = m.odds + (x - m.odds) * rule.fight.odds_pace;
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
            m.room *= (rule.fight.room_drift[0] * rng.normal() - rule.fight.room_drift[1]).exp();
            m.grudge *= rule.fight.grudge_keep;
            for k in 0..3 { m.dead[k] += n[k]; m.year[k] += n[k]; }
            m.unity = (m.unity + rule.fight.unity_gain - rule.fight.unity_unpaid * (1.0 - m.funded) - rule.fight.unity_large * f64::from(men > rule.fight.unity_size)).clamp(rule.fight.unity_least, 1.0);
            m.balance = [("why.conflict.men", (own * edge(rule, &m.clone())).ln()), ("why.conflict.support", faith), ("why.conflict.army", -(a.power.max(1.0)).ln()), ("why.conflict.guests", -(a.guests.max(1.0)).ln())].iter().map(|(k, v)| (k.to_string(), *v)).collect();
        }
        let place = m.bases[rng.weighted(&people).unwrap_or(0)].region;
        for (b, k) in m.bases.iter().zip(&people) { w.warfare.spill(b.region, n.iter().sum::<f64>() * k / crowd, n[2] * k / crowd); }
        fallen(rule, w.country_mut(foe), home_rules(ctx.data), n[1]);
        kill(rule, w.country_mut(m.home), place, n[0] + n[2]);
        for b in m.backing.iter().filter(|b| b.state && b.troops > 0.0) { let k = n[1] * rule.fight.guest_toll * (b.troops / (b.troops + a.men).max(1.0)); fallen(rule, w.country_mut(b.country), home_rules(ctx.data), k); if let Some(x) = w.conflict.movements[i].backing.iter_mut().find(|x| x.country == b.country) { x.dead += k; } }
        strike(rule, w, i, &n, place, f, &s, &mut rng);
        if men > 0.0 { spreading(rule, w, ctx, i, facts); }
        course(rule, w, i, today);
    }
    bills(rule, w, facts, &spent);
    ruin(rule, w);
    if today.month() == 12 { let y = today.year(); for m in w.conflict.movements.iter_mut().filter(|m| m.alive()) { let v = std::mem::take(&mut m.year); m.years.push((y, v.map(|x| x as f32))); if m.years.len() > 40 { m.years.remove(0); } } }
}

fn service(rule: &Rules, w: &mut World, i: usize, facts: &[Facts]) {
    let m = &mut w.conflict.movements[i];
    let f = &facts[m.home.i()];
    let s = w.conflict.stances.get(&m.home).copied().unwrap_or_default();
    if m.band == Band::Militia {
        let goal = s.militias * rule.fight.militia_size * f.men;
        m.fighters += (goal - m.fighters) * if goal > m.fighters { rule.fight.militia_pace[0] } else { rule.fight.militia_pace[1] };
        m.peak = m.peak.max(m.fighters);
        m.unity = (m.unity + rule.fight.militia_unity * (m.funded - rule.fight.militia_paid)).clamp(rule.fight.unity_least, 1.0);
    } else { m.fighters *= 1.0 - rule.fight.hired_quit * (1.0 - m.funded); }
}

fn strike(rule: &Rules, w: &mut World, i: usize, n: &[f64; 3], place: RegionId, f: &Facts, s: &Counter, rng: &mut Rng) {
    let m = w.conflict.movements[i].clone();
    let home = m.home;
    let sin = harsh(rule, s, f);
    let big = rule.fight.atrocity_from[0] + rule.fight.atrocity_from[1] * m.toll();
    if n[2] > big && w.date.months_since(w.conflict.movements[i].since) >= 0 {
        let theirs = rule.fight.cruelty.of(m.band) / (rule.fight.cruelty.of(m.band) + sin).max(1e-9);
        let blame = rng.f() < theirs;
        w.conflict.movements[i].atrocities += 1.0;
        let key = if !blame { "conflict.massacre_state" } else if rng.f() < rule.fight.bombing { "conflict.bombing" } else { "conflict.massacre" };
        let dead = (n[2] * rng.range(rule.fight.atrocity_dead[0], rule.fight.atrocity_dead[1])).round();
        let cause = w.cause(None, "cause.conflict.atrocity", args! {"name" => m.name.clone(), "region" => E::Region(place)}, false);
        w.emit(Event::new(key, (rule.fight.loud_atrocity[0] + rule.fight.loud_atrocity[1] * (dead / rule.fight.loud_atrocity[2]).max(1.0).ln()).min(rule.fight.loud_atrocity[3])).country(if blame { home } else { m.against() }).entity(E::Region(place)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(m.against()), "region" => E::Region(place), "dead" => dead}));
        w.impact(cref(home), rule.fight.atrocity_feel, 0.0, cause);
        if !blame { let c = &mut w.country_mut(m.against()).politics; c.legitimacy = (c.legitimacy - rule.fight.atrocity_legitimacy).max(rule.fight.legitimacy_least); }
    }
    if m.phase != Course::Frozen && m.fighters > rule.fight.hunt_from {
        let hunt = rule.fight.hunt * m.odds.min(rule.fight.hunt_odds) * f.quality.min(rule.fight.hunt_quality);
        if rng.chance(hunt.min(rule.fight.hunt_most)) && let Some(p) = m.leader.filter(|p| w.person(*p).active()) {
            let cause = w.cause(Some(m.against()), "cause.conflict.hunt", args! {"name" => m.name.clone(), "country" => cref(m.against())}, false);
            w.person_mut(p).status = LifeStatus::Dead;
            w.conflict.movements[i].unity *= rule.fight.hunt_unity;
            w.conflict.movements[i].leader = None;
            w.emit(Event::new("conflict.leader_killed", rule.fight.loud_hunt).country(m.against()).entity(E::Person(p)).entity(E::Region(place)).cause(cause).args(args! {"name" => m.name.clone(), "leader" => E::Person(p), "country" => cref(m.against()), "region" => E::Region(place)}));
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

pub fn roads(w: &World, d: &GameData, m: &Movement) -> Vec<(RegionId, RegionId, f64)> {
    let co = w.country(m.home);
    let n = w.network.regions;
    let kin = if m.band == Band::Separatist { ni_nations::territory::poll::whole(w, d, m.bases[0].region) } else { vec![] };
    let free = |r: RegionId| m.base(r).is_none() && w.owner(r) == m.home && w.region(r).occupied_by.is_none() && (m.band != Band::Separatist || kin.contains(&r) && r != co.capital);
    w.network.edges.iter().filter(|e| e.mode == Mode::Road && !e.closed && e.a < n && e.b < n).flat_map(|e| { let (a, b) = (RegionId(e.a as u16), RegionId(e.b as u16)); [(a, b, e.km), (b, a, e.km)] }).filter(|(a, b, _)| m.base(*a).is_some() && free(*b)).collect()
}
fn spreading(rule: &Rules, w: &mut World, ctx: &Ctx, i: usize, facts: &[Facts]) {
    let m = w.conflict.movements[i].clone();
    let co = w.country(m.home);
    if m.foe.is_some() || co.regions.len() == m.bases.len() || m.bases.len() > rule.fight.bases_most { return; }
    let f = &facts[m.home.i()];
    let s = w.conflict.stances.get(&m.home).copied().unwrap_or_default();
    let (crowd, nation) = (m.bases.iter().map(|b| w.region(b.region).pop.total()).sum::<f64>().max(1e-9), co.population().max(1e-9));
    let worth = worth(rule, &m);
    let spare = joiners(rule, w, &m, &m.bases, f) - m.fighters;
    let open = m.bases.iter().any(|b| b.hold >= rule.fight.spread_from);
    let (mut best, mut quiet): (Option<(f64, RegionId)>, Option<(f64, RegionId)>) = (None, None);
    for (from, to, km) in roads(w, ctx.data, &m) {
        let r = w.region(to);
        let mut b = Base { region: to, ..Default::default() };
        b.support = mood(rule, w, &m, &b, &s, f, if m.band == Band::Separatist { onset::drive(w, ctx.data, to) } else { 0.0 });
        let ready = joiners(rule, w, &m, &[b], f);
        let near = km.max(1.0);
        if !open && ready > spare.max(0.0) && quiet.is_none_or(|x| ready / near > x.0) { quiet = Some((ready / near, to)); }
        if m.base(from).is_none_or(|b| b.hold < rule.fight.spread_from) { continue; }
        let come = m.fighters * w.region(from).pop.total() / crowd + ready;
        let troops: f64 = co.forces.units.iter().filter(|u| u.region == to && u.ready()).map(|u| u.men).sum();
        let stand = (troops * f.quality + rule.fight.police_worth * f.police * r.pop.total() / nation) * f.will * (rule.fight.need[0] + rule.fight.need[1] * book(ctx.data).rough(ctx.data, to));
        let people = r.pop.total() / near;
        if come * worth > stand && best.is_none_or(|x| people > x.0) { best = Some((people, to)); }
    }
    if let Some((_, region)) = best.or(quiet) { let support = onset::appeal(rule, m.band).map(|x| rule.onset.born_support * x); w.conflict.movements[i].bases.push(Base { region, support, hold: 0.0, cap: 0.0 }); }
}

fn course(rule: &Rules, w: &mut World, i: usize, today: Date) {
    let m = w.conflict.movements[i].clone();
    let toll = m.toll();
    let age = if m.seeded { rule.fight.pace_age[0] } else { today.months_since(m.opened.unwrap_or(m.founded)).max(rule.fight.pace_age[1]) };
    let pace = toll / (1.0 - (11.0f64 / 12.0).powi(age));
    let home = m.home;
    let place = m.bases[0].region;
    let tell = |key: &str, big: f64, m: &Movement| Event::new(key, big).country(home).entity(E::Region(place)).cause(m.cause).args(args! {"name" => m.name.clone(), "country" => cref(home), "region" => E::Region(place), "dead" => m.toll().round(), "share" => (m.held * 100.0).round(), "men" => (m.fighters / 100.0).round() * 100.0});
    if m.phase == Course::Frozen { return; }
    let mut next = m.phase;
    if m.year.iter().sum::<f64>() >= rule.fight.opened && m.phase == Course::Cells { next = Course::Insurgency; }
    if m.phase == Course::Insurgency && pace >= rule.fight.war * rule.fight.war_in { next = Course::War; }
    if m.phase == Course::War && pace < rule.fight.war * rule.fight.war_out { next = Course::Insurgency; }
    if m.phase == Course::Insurgency && toll < rule.fight.opened * rule.fight.opened_out { next = Course::Cells; }
    if next != m.phase {
        w.conflict.movements[i].phase = next;
        w.conflict.movements[i].since = today;
        if next == Course::Insurgency && m.phase == Course::Cells {
            let again = m.opened.is_some();
            w.conflict.movements[i].opened = m.opened.or(Some(today));
            w.emit(tell(if again { "conflict.resumed" } else { "conflict.began" }, if again { rule.fight.loud_began[0] } else { rule.fight.loud_began[1] }, &m));
        }
        if next == Course::War { w.emit(tell("conflict.war", rule.fight.loud_war, &m)); }
    }
    let gate = if m.held > rule.fight.gates[0] { 3 } else if m.held > rule.fight.gates[1] { 2 } else if m.held > rule.fight.gates[2] { 1 } else { 0 };
    if gate > m.warned { w.conflict.movements[i].warned = gate; if !m.seeded || gate > 1 { w.emit(tell("conflict.ground", rule.fight.loud_ground[0] + rule.fight.loud_ground[1] * f64::from(gate), &m)); } }
    let quiet = toll < rule.fight.opened;
    let q = &mut w.conflict.movements[i].quiet;
    *q = if quiet { *q + 1 } else { 0 };
}

fn bills(rule: &Rules, w: &mut World, facts: &[Facts], men: &BTreeMap<CountryId, f64>) {
    let list: Vec<CountryId> = w.conflict.stances.keys().copied().chain(men.keys().copied()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|c| w.country(*c).alive()).collect();
    for c in list {
        let on = men.get(&c).copied().unwrap_or(0.0);
        let s = w.conflict.stances.entry(c).or_default();
        s.men = on;
        let s = *s;
        let f = &facts[c.i()];
        let places: Vec<RegionId> = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c).flat_map(|m| m.bases.iter().map(|b| b.region)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        let hired: Vec<(Acc, f64)> = w.conflict.movements.iter().filter(|m| m.alive() && m.home == c && matches!(m.band, Band::Militia | Band::Mercenary) && m.foe.is_none()).map(|m| (m.acc, m.need * if m.band == Band::Militia { rule.fight.hired_share[0] } else { rule.fight.hired_share[1] })).collect();
        let co = w.country_mut(c);
        let gov = co.econ.gov;
        let mut sum = 0.0;
        if let (true, Some(r)) = (s.approach != Strategy::Contain, places.first()) { sum += spread(co, *r, gov, (f.effort - rule.facts.effort.contain).max(0.0) * on * f.income * rule.fight.field_pay / 12.0, &[GroupKind::PublicServants], Flow::MilitarySpend); }
        if s.hearts > 0.0 { for r in &places { sum += spread(co, *r, gov, s.hearts * rule.fight.hearts_cost * co.econ.m.gdp / 12.0 / places.len() as f64, &[GroupKind::Farmers, GroupKind::Workers, GroupKind::Jobless, GroupKind::Students], Flow::MilitarySpend); } }
        for (a, v) in hired { sum += co.econ.ledger.pay(gov, a, v, Flow::MilitarySpend); }
        if sum > 0.0 { co.econ.x.enter("conflict", -sum, Flow::MilitarySpend); }
        w.conflict.stances.get_mut(&c).unwrap().spent = sum;
    }
}

fn ruin(rule: &Rules, w: &mut World) {
    let places: Vec<RegionId> = w.conflict.movements.iter().filter(|m| m.alive()).flat_map(|m| m.bases.iter().map(|b| b.region)).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for r in places {
        let now = harm(rule, w, r);
        let was = w.conflict.harm0.get(&r).copied().unwrap_or(0.0);
        if let Some(x) = w.conflict.harm0.get_mut(&r) { *x += ((now.min(*x)) - *x) / rule.fight.harm_forget; }
        let more = (now - was).max(0.0);
        if more > rule.fight.roads_from { let n = w.network.regions; for e in w.network.edges.iter_mut().filter(|e| (e.a == r.0 || e.b == r.0) && e.a < n && e.b < n && !matches!(e.mode, Mode::Sea)) { let gap = rule.fight.roads_goal * more - e.damage; if gap > 0.0 { e.damage += rule.fight.roads_step[0] + rule.fight.roads_step[1] * gap; } } }
        let x = w.region_mut(r);
        if more > x.damage { x.damage += (more - x.damage) * rule.fight.damage_pace[0] + rule.fight.damage_pace[1]; }
        if more > 0.0 { let to = (x.unrest + rule.fight.unrest * more).min(1.0); w.stir(r, to, "why.unrest.fighting", None); }
        let s = w.conflict.scars.entry(r).or_default();
        *s = s.max((now * rule.fight.scar).min(1.0));
    }
    for s in w.conflict.scars.values_mut() { *s *= 1.0 - 1.0 / rule.fight.scar_fade; }
    let hurt: Vec<(CountryId, f64, CauseId)> = w.conflict.movements.iter().filter(|m| m.alive() && m.phase.armed()).map(|m| (m.against(), ((m.toll() - m.toll0).max(0.0) / (w.country(m.against()).population() * 1000.0) * rule.fight.hurt[0] + rule.fight.hurt[1] * m.held).min(rule.fight.hurt[2]), m.cause)).collect();
    for (c, v, cause) in hurt {
        if v < rule.fight.hurt_from { continue; }
        w.impact(cref(c), rule.fight.hurt_feel * v, 0.0, cause);
        let p = &mut w.country_mut(c).politics;
        p.legitimacy = (p.legitimacy - rule.fight.hurt_legitimacy * v).max(rule.fight.legitimacy_least);
        p.stability = (p.stability - rule.fight.hurt_stability * v).max(rule.fight.stability_least);
    }
}

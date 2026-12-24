use crate::attitude::*;
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;

const HOPS: usize = 3;
const DECAY: f64 = 0.8;
const MIN: f64 = 0.02;

fn carry(k: TieKind) -> f64 {
    match k { TieKind::Owns | TieKind::Rival => 1.0, TieKind::Funds => 0.95, TieKind::WorksFor => 0.85, TieKind::Family => 0.8, TieKind::Member | TieKind::Patron => 0.7, TieKind::Agent => 0.6, TieKind::Friend | TieKind::Owes | TieKind::Influences | TieKind::Leverage => 0.5, TieKind::Sympathy => 0.4 }
}
struct Hit { person: PersonId, cause: CauseId, effect: f64, money: f64, via: Vec<E> }

fn spread(w: &World, i: &Impact) -> Vec<Hit> {
    let mut hits: Vec<Hit> = vec![];
    let mut seen: Vec<E> = vec![i.target];
    let mut front: Vec<(E, f64, f64, Vec<E>)> = vec![(i.target, i.magnitude.clamp(-1.0, 1.0), i.money, vec![])];
    if let E::Industry(c, ind) = i.target {
        for f in w.country(c).firms.iter().filter(|f| f.industry == ind && !f.bankrupt) { front.push((E::Firm(f.id), i.magnitude * 0.8, 0.0, vec![i.target])); seen.push(E::Firm(f.id)); }
    }
    for hop in 0..=HOPS {
        let mut next = vec![];
        for (at, effect, money, via) in front {
            if let E::Person(p) = at { hits.push(Hit { person: p, cause: i.cause, effect, money, via: via.clone() }); }
            if hop == HOPS { continue; }
            for t in w.ties.dependents(at) {
                let e = effect * t.strength * carry(t.kind) * if hop == 0 { 1.0 } else { DECAY };
                if e.abs() < MIN || seen.contains(&t.from) { continue; }
                seen.push(t.from);
                let mut v = via.clone();
                v.push(at);
                next.push((t.from, e, if t.kind == TieKind::Owns { money * t.strength } else { 0.0 }, v));
            }
        }
        next.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
        front = next;
    }
    hits
}

pub fn trace(w: &World, target: E, magnitude: f64) -> Vec<(PersonId, f64, Vec<E>)> {
    spread(w, &Impact { target, magnitude, money: 0.0, cause: CauseId(0) }).into_iter().map(|h| (h.person, h.effect, h.via)).collect()
}

pub fn drain(w: &mut World) {
    let mut sum: BTreeMap<(E, CauseId), (f64, f64)> = BTreeMap::new();
    for i in std::mem::take(&mut w.impacts) { let e = sum.entry((i.target, i.cause)).or_default(); e.0 += i.magnitude; e.1 += i.money; }
    let list: Vec<Impact> = sum.into_iter().map(|((target, cause), (magnitude, money))| Impact { target, magnitude, money, cause }).collect();
    let hits: Vec<Vec<Hit>> = list.par_iter().map(|i| spread(w, i)).collect();
    let mut by: BTreeMap<(PersonId, CauseId), Hit> = BTreeMap::new();
    for h in hits.into_iter().flatten() {
        match by.get_mut(&(h.person, h.cause)) {
            Some(o) => { o.money += h.money; if h.effect.abs() > o.effect.abs() { o.via = h.via; } o.effect += h.effect; }
            None => { by.insert((h.person, h.cause), h); }
        }
    }
    let date = w.date;
    for ((id, cause), h) in by {
        let Some(c) = w.causes.get(cause.i()) else { continue };
        let (actor, secret) = (c.actor, c.secret);
        let by_person = c.args.get("by").and_then(|v| v.as_str()).and_then(|s| s.parse().ok()).filter(|e| matches!(e, E::Person(_)) && *e != E::Person(id));
        let p = &mut w.people[id.i()];
        if matches!(p.status, LifeStatus::Dead | LifeStatus::Missing) { continue; }
        p.wealth = (p.wealth + if p.fortune.ready { h.money.min(0.25 * p.wealth) } else { h.money }).max(0.0);
        let e = (h.effect * (0.7 + 0.5 * if h.money != 0.0 { p.traits.greed } else { p.traits.empathy })).clamp(-1.0, 1.0);
        p.stress = (p.stress - e * 0.25).clamp(0.0, 1.0);
        let (about, weight) = match actor {
            _ if secret => (E::Person(id), e),
            Some(a) => (E::Country(a), e),
            None => (E::Country(p.country), e * 0.4),
        };
        remember(p, Memory { cause: Some(cause), via: h.via.clone(), ..Memory::new(date, about, weight, "memory.impact") });
        if let (Some(b), false) = (by_person, secret) { remember(p, Memory { cause: Some(cause), via: h.via, ..Memory::new(date, b, e * 0.8, "memory.impact") }); }
    }
}

pub fn ideology(w: &mut World, d: &GameData, by_country: &[Vec<PersonId>]) {
    let date = w.date;
    for c in w.country_ids() {
        let laws: Vec<(CauseId, Views)> = w.country(c).politics.laws.iter().rev().take_while(|l| l.date >= date).filter(|l| !l.repealed && l.date == date).map(|l| (l.cause, law_axes(w.country(c), d, &l.ops, &l.previous))).collect();
        for (cause, v) in laws {
            if v.iter().all(|x| x.abs() < 0.02) { continue; }
            for p in &by_country[c.i()] {
                let p = &mut w.people[p.i()];
                let e: f64 = p.views.iter().zip(v).map(|(a, b)| a * b).sum();
                if e.abs() > 0.04 { remember(p, Memory { cause: Some(cause), ..Memory::new(date, E::Country(c), (e * 0.9).clamp(-0.5, 0.35), if e > 0.0 { "memory.law_good" } else { "memory.law_bad" }) }); }
            }
        }
    }
}
pub fn law_axes(c: &Country, d: &GameData, ops: &[LawOp], previous: &[LawOp]) -> Views {
    let mut v = [0.0; 4];
    for op in ops {
        match op {
            LawOp::SetPolicy { policy, value } => if let Some(p) = d.find_policy(policy).map(|p| &d.policies[p.i()]) {
                let old = previous.iter().find_map(|o| match o { LawOp::SetPolicy { policy: q, value } if q == policy => Some(*value), _ => None }).unwrap_or(p.default);
                let dx = (value - old) / (p.max - p.min).max(1e-9);
                for i in 0..4 { v[i] += p.axes[i] * dx * 1.6; }
            },
            LawOp::Nationalize { .. } => v[0] -= 0.25,
            LawOp::Privatize { .. } => v[0] += 0.2,
            LawOp::Embargo { on, .. } => v[3] += if *on { 0.15 } else { -0.15 },
            LawOp::Border { level, .. } => v[3] += Bar::parse(level).map_or(0.0, |l| if l == Bar::Open { -0.1 } else { 0.15 * l.weight() }),
            LawOp::Tariff { rate, .. } => v[3] += (rate * 0.4).min(0.3),
            LawOp::BanParty { on, .. } => v[2] += if *on { 0.6 } else { -0.4 },
            LawOp::ChangeRegime { regime } => v[2] += if regime.democratic() { -0.6 } else { 0.8 },
            LawOp::Program { budget, .. } => v[0] -= (budget * 15.0).min(0.3),
            LawOp::Institution { institution, .. } => if let Some(back) = previous.iter().find(|o| matches!(o, LawOp::Institution { institution: q, .. } if q == institution)) { let x = ni_core::statute::axes(c, d, back); for i in 0..4 { v[i] -= x[i] * 0.55; } },
            _ => { let x = ni_core::statute::axes(c, d, op); for i in 0..4 { v[i] += x[i] * 0.55; } }
        }
    }
    v.map(|x| x.clamp(-1.0, 1.0))
}

pub fn fade(w: &mut World) {
    let now = w.date;
    w.people.par_iter_mut().for_each(|p| {
        p.memories.retain(|m| strength(m, now).abs() > 0.02);
        p.stress = (p.stress - 0.02).max(0.0);
        p.fear = (p.fear * 0.97 - 0.002).max(0.0);
    });
}

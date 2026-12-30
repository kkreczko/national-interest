use crate::rules::{Rules, rules};
use crate::attitude::*;
use ni_core::prelude::*;
use rayon::prelude::*;
use std::collections::BTreeMap;
use EntityRef as E;



fn carry(k: TieKind, rs: &'static Rules) -> f64 {
    let rule = &rs.impact;
    match k { TieKind::Owns | TieKind::Rival => rule.carry[0], TieKind::Funds => rule.carry[1], TieKind::WorksFor => rule.carry[2], TieKind::Family => rule.carry[3], TieKind::Member | TieKind::Patron => rule.carry[4], TieKind::Agent => rule.carry[5], TieKind::Friend | TieKind::Owes | TieKind::Influences | TieKind::Leverage => rule.carry[6], TieKind::Sympathy => rule.carry[7] }
}
struct Hit { person: PersonId, cause: CauseId, effect: f64, money: f64, via: Vec<E> }

fn spread(w: &World, i: &Impact, rs: &'static Rules) -> Vec<Hit> {
    let rule = &rs.impact;
    let mut hits: Vec<Hit> = vec![];
    let mut seen: Vec<E> = vec![i.target];
    let mut front: Vec<(E, f64, f64, Vec<E>)> = vec![(i.target, i.magnitude.clamp(-1.0, 1.0), i.money, vec![])];
    if let E::Industry(c, ind) = i.target {
        for f in w.country(c).firms.iter().filter(|f| f.industry == ind && !f.bankrupt) { front.push((E::Firm(f.id), i.magnitude * rule.industry, 0.0, vec![i.target])); seen.push(E::Firm(f.id)); }
    }
    for hop in 0..=rule.hops {
        let mut next = vec![];
        for (at, effect, money, via) in front {
            if let E::Person(p) = at { hits.push(Hit { person: p, cause: i.cause, effect, money, via: via.clone() }); }
            if hop == rule.hops { continue; }
            for t in w.ties.dependents(at) {
                let e = effect * t.strength * carry(t.kind, rs) * if hop == 0 { 1.0 } else { rule.decay };
                if e.abs() < rule.least || seen.contains(&t.from) { continue; }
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

pub fn trace(w: &World, target: E, magnitude: f64, rs: &'static Rules) -> Vec<(PersonId, f64, Vec<E>)> {
    spread(w, &Impact { target, magnitude, money: 0.0, cause: CauseId(0) }, rs).into_iter().map(|h| (h.person, h.effect, h.via)).collect()
}

pub fn drain(w: &mut World, rs: &'static Rules) {
    let rule = &rs.impact;
    let mut sum: BTreeMap<(E, CauseId), (f64, f64)> = BTreeMap::new();
    for i in std::mem::take(&mut w.impacts) { let e = sum.entry((i.target, i.cause)).or_default(); e.0 += i.magnitude; e.1 += i.money; }
    let list: Vec<Impact> = sum.into_iter().map(|((target, cause), (magnitude, money))| Impact { target, magnitude, money, cause }).collect();
    let hits: Vec<Vec<Hit>> = list.par_iter().map(|i| spread(w, i, rs)).collect();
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
        p.wealth = (p.wealth + if p.fortune.ready { h.money.min(rule.loss_most * p.wealth) } else { h.money }).max(0.0);
        let e = (h.effect * (rule.felt[0] + rule.felt[1] * if h.money != 0.0 { p.traits.greed } else { p.traits.empathy })).clamp(-1.0, 1.0);
        p.stress = (p.stress - e * rule.stress).clamp(0.0, 1.0);
        let (about, weight) = match actor {
            _ if secret => (E::Person(id), e),
            Some(a) => (E::Country(a), e),
            None => (E::Country(p.country), e * rule.blame_state),
        };
        remember(p, Memory { cause: Some(cause), via: h.via.clone(), ..Memory::new(date, about, weight, "memory.impact") }, rs);
        if let (Some(b), false) = (by_person, secret) { remember(p, Memory { cause: Some(cause), via: h.via, ..Memory::new(date, b, e * rule.blame_person, "memory.impact") }, rs); }
    }
}

pub fn ideology(w: &mut World, d: &GameData, by_country: &[Vec<PersonId>]) {
    let rs = rules(d);
    let rule = &rs.impact;
    let date = w.date;
    for c in w.country_ids() {
        let laws: Vec<(CauseId, Views)> = w.country(c).politics.laws.iter().rev().take_while(|l| l.date >= date).filter(|l| !l.repealed && l.date == date).map(|l| (l.cause, law_axes(w.country(c), d, &l.ops, &l.previous))).collect();
        for (cause, v) in laws {
            if v.iter().all(|x| x.abs() < rule.law_least) { continue; }
            for p in &by_country[c.i()] {
                let p = &mut w.people[p.i()];
                let e: f64 = p.views.iter().zip(v).map(|(a, b)| a * b).sum();
                if e.abs() > rule.law_felt { remember(p, Memory { cause: Some(cause), ..Memory::new(date, E::Country(c), (e * rule.law_opinion[0]).clamp(rule.law_opinion[1], rule.law_opinion[2]), if e > 0.0 { "memory.law_good" } else { "memory.law_bad" }) }, rs); }
            }
        }
    }
}
pub fn law_axes(c: &Country, d: &GameData, ops: &[LawOp], previous: &[LawOp]) -> Views {
    let rule = &rules(d).impact;
    let mut v = [0.0; 4];
    for op in ops {
        match op {
            LawOp::SetPolicy { policy, value } => if let Some(p) = d.find_policy(policy).map(|p| &d.policies[p.i()]) {
                let old = previous.iter().find_map(|o| match o { LawOp::SetPolicy { policy: q, value } if q == policy => Some(*value), _ => None }).unwrap_or(p.default);
                let dx = (value - old) / (p.max - p.min).max(1e-9);
                for i in 0..4 { v[i] += p.axes[i] * dx * rule.law_policy; }
            },
            LawOp::Nationalize { .. } => v[0] -= rule.law_nationalize,
            LawOp::Privatize { .. } => v[0] += rule.law_privatize,
            LawOp::Embargo { on, .. } => v[3] += if *on { rule.law_embargo } else { rule.law_embargo_end },
            LawOp::Border { level, .. } => v[3] += Bar::parse(level).map_or(0.0, |l| if l == Bar::Open { rule.law_border[0] } else { rule.law_border[1] * l.weight() }),
            LawOp::Tariff { rate, .. } => v[3] += (rate * rule.law_tariff[0]).min(rule.law_tariff[1]),
            LawOp::BanParty { on, .. } => v[2] += if *on { rule.law_ban[0] } else { rule.law_ban[1] },
            LawOp::ChangeRegime { regime } => v[2] += if regime.democratic() { rule.law_regime[0] } else { rule.law_regime[1] },
            LawOp::Program { budget, .. } => v[0] -= (budget * rule.law_program[0]).min(rule.law_program[1]),
            LawOp::Institution { institution, .. } => if let Some(back) = previous.iter().find(|o| matches!(o, LawOp::Institution { institution: q, .. } if q == institution)) { let x = ni_core::statute::axes(c, d, back); for i in 0..4 { v[i] -= x[i] * rule.law_other; } },
            _ => { let x = ni_core::statute::axes(c, d, op); for i in 0..4 { v[i] += x[i] * rule.law_other; } }
        }
    }
    v.map(|x| x.clamp(-1.0, 1.0))
}

pub fn fade(w: &mut World, rs: &'static Rules) {
    let rule = &rs.impact;
    let now = w.date;
    w.people.par_iter_mut().for_each(|p| {
        p.memories.retain(|m| strength(m, now, rs).abs() > rule.forgotten);
        p.stress = (p.stress - rule.calm).max(0.0);
        p.fear = (p.fear * rule.brave[0] - rule.brave[1]).max(0.0);
    });
}

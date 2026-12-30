use crate::{rules::{Rules, rules}, facts::*, ends};
use ni_core::prelude::*;
use std::collections::BTreeSet;
use EntityRef as E;

pub fn near_or_far(w: &World, near: &[BTreeSet<CountryId>], a: CountryId, b: CountryId) -> f64 { ni_nations::reach(w, near, a, b) }
pub fn row(w: &mut World, by: CountryId, holder: CountryId, kind: &str, weight: f64, origin: Option<u32>, cause: Option<CauseId>) {
    let today = w.date;
    if let Some(q) = w.conflict.disputes.iter_mut().find(|q| q.by == by && q.holder == holder && q.kind == kind) { q.weight = q.weight.max(weight); q.crisis = Some(today); q.origin = origin; q.cause = cause; return; }
    w.conflict.disputes.push(Quarrel { by, holder, kind: kind.into(), weight, crisis: Some(today), origin, cause, ..Default::default() });
}
pub fn reveal(rule: &Rules, w: &mut World, i: usize, country: CountryId, open: bool) {
    let m = w.conflict.movements[i].clone();
    let home = m.against();
    let Some(b) = w.conflict.movements[i].backing.iter_mut().find(|b| b.country == country && !b.state) else { return };
    let first = !b.known.contains(&home);
    if first { b.known.push(home); }
    let new = open && !b.public;
    b.public |= open;
    if !first && !new { return; }
    let cause = w.cause(Some(home), "cause.conflict.backing", args! {"name" => m.name.clone(), "country" => cref(country)}, !open);
    if first { ni_nations::shift(w, home, country, rule.abroad.exposed_score[0] - rule.abroad.exposed_score[1] * (m.toll() / rule.abroad.exposed_score[2]).max(1.0).log10(), rule.abroad.exposed_lasting); row(w, home, country, "backing", (rule.abroad.exposed_weight[0] + rule.abroad.exposed_weight[1] * (1.0 + m.toll()).log10()).min(rule.abroad.exposed_weight[2]), Some(m.id), Some(cause)); }
    let e = Event::new("conflict.exposed", rule.abroad.loud_exposed).country(home).country(country).entity(E::Region(m.bases[0].region)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(home), "backer" => cref(country)});
    w.emit(if open { e } else { e.secret(vec![home]) });
}

pub fn month(w: &mut World, ctx: &Ctx, facts: &[Facts]) {
    let rule = rules(ctx.data);
    for i in 0..w.conflict.movements.len() {
        let m = w.conflict.movements[i].clone();
        if !m.alive() { continue; }
        let mut rng = ctx.rng("conflict.abroad", m.id as u64);
        let home = m.against();
        for b in m.backing.iter().filter(|b| !b.state && !b.known.contains(&home)) {
            let eyes = w.country(home).services.intel.get(b.country.i()).copied().unwrap_or(rule.abroad.eyes_none) as f64;
            let size = rule.abroad.trace[0] + rule.abroad.trace[1] * f64::from(u8::from(b.haven)) + rule.abroad.trace[2] * (1.0 + b.money + b.arms).log10();
            if rng.f() < rule.abroad.found * size * (rule.abroad.found_eyes + eyes) { let open = rng.f() < rule.abroad.open; reveal(rule, w, i, b.country, open); }
        }
        let list: Vec<(CountryId, f64)> = m.backing.iter().filter(|b| b.state && b.troops > 0.0).map(|b| (b.country, b.troops)).collect();
        for (c, men) in list {
            let f = &facts[c.i()];
            let co = w.country_mut(c);
            let cost = men * (rule.abroad.field_kit * f.fx + rule.abroad.field_pay * f.income) / 12.0;
            let (gov, acc) = (co.econ.gov, co.regions[0].groups[GroupKind::PublicServants.i()].acc);
            let v = co.econ.ledger.pay(gov, acc, cost, Flow::MilitarySpend);
            co.econ.x.enter("conflict", -v, Flow::MilitarySpend);
        }
        let gone: Vec<CountryId> = m.backing.iter().map(|b| b.country).filter(|c| !w.country(*c).alive() || *c == m.home).collect();
        let x = &mut w.conflict.movements[i];
        x.backing.retain(|b| !gone.contains(&b.country) && !b.empty());
        if m.phase.armed() && m.band == Band::Jihadist { terror(rule, w, i, &mut rng); }
        if m.truce.is_some() && ends::guarded(w, m.home) { w.conflict.movements[i].talks = (w.conflict.movements[i].talks - rule.abroad.talks_ease).max(0.0); }
    }
}
fn terror(rule: &Rules, w: &mut World, i: usize, rng: &mut Rng) {
    let m = w.conflict.movements[i].clone();
    if rng.f() > (m.fighters / rule.abroad.terror_size).sqrt() * rule.abroad.terror * m.arms.max(rule.abroad.terror_arms) { return; }
    let pool: Vec<(CountryId, f64)> = w.country_ids().filter(|c| *c != m.home).map(|c| {
        let co = w.country(c);
        let foes = w.conflict.movements.iter().filter(|x| x.alive() && x.band == Band::Jihadist).flat_map(|x| x.backing.iter()).filter(|b| b.state && b.country == c && b.troops > 0.0).count() as f64;
        let here = m.backing.iter().any(|b| b.state && b.country == c);
        let close = (-km(rule, w, m.home, c) / rule.abroad.near_km).exp();
        (c, close + rule.abroad.target[0] * co.military.projection + rule.abroad.target[1] * foes + if here { rule.abroad.target[2] } else { 0.0 })
    }).collect();
    let Some(k) = rng.weighted(&pool.iter().map(|x| x.1 * x.1).collect::<Vec<_>>()) else { return };
    let c = pool[k].0;
    let dead = (rule.abroad.terror_dead[0] * (rule.abroad.terror_dead[1] * rng.normal()).exp()).clamp(rule.abroad.terror_dead[2], rule.abroad.terror_dead[3]).round();
    let co = w.country(c);
    let people: Vec<f64> = co.regions.iter().map(|r| r.pop.total()).collect();
    let r = co.regions[rng.weighted(&people).unwrap_or(0)].id;
    let cause = w.cause(None, "cause.conflict.terror", args! {"name" => m.name.clone(), "country" => cref(m.home)}, false);
    w.emit(Event::new("conflict.terror", (rule.abroad.loud_terror[0] + rule.abroad.loud_terror[1] * dead.max(1.0).log10() * rule.abroad.loud_terror[2]).min(rule.abroad.loud_terror[3])).country(c).country(m.home).entity(E::Region(r)).cause(cause).args(args! {"name" => m.name.clone(), "country" => cref(c), "home" => cref(m.home), "region" => E::Region(r), "dead" => dead}));
    let share = dead / (w.country(c).population() * 1000.0).max(1.0);
    w.impact(cref(c), -(rule.abroad.terror_feel[0] + rule.abroad.terror_feel[1] * share).min(rule.abroad.terror_feel[2]), 0.0, cause);
    for g in &mut w.region_mut(r).groups { g.fear = (g.fear + rule.abroad.terror_fear).min(1.0); }
}
pub fn km(rule: &Rules, w: &World, a: CountryId, b: CountryId) -> f64 {
    let at = |c: CountryId| { let c = w.country(c); c.regions.iter().find(|r| r.id == c.capital).or(c.regions.first()).map_or((0.0, 0.0), |r| (r.lat.to_radians(), r.lon.to_radians())) };
    let ((p, q), (s, t)) = (at(a), at(b));
    (p.sin() * s.sin() + p.cos() * s.cos() * (q - t).cos()).clamp(-1.0, 1.0).acos() * rule.abroad.earth_km
}

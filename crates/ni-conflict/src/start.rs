use crate::{book::*, facts::*, fight, onset};
use ni_core::prelude::*;

pub fn setup(w: &mut World, ctx: &Ctx) {
    if w.conflict.ready { return; }
    w.conflict.ready = true;
    let b = book(ctx.data);
    let year = w.date.year();
    let near = neighbours(w);
    for c in w.country_ids().collect::<Vec<_>>() { let v = b.excluded(&w.country(c).iso3, year); if v > 0.0 { w.conflict.excluded.insert(c, v); } }
    let id = |s: &str| ctx.data.find_country(s);
    let cause = w.cause(None, "cause.history", args! {}, false);
    for (n, p) in b.history.movements.iter().enumerate() {
        let (Some(c), Some(band)) = (id(&p.country).filter(|c| w.country(*c).alive()), Band::parse(&p.kind)) else { continue };
        let mut regions: Vec<RegionId> = p.regions.iter().filter_map(|r| ctx.data.find_region(r)).filter(|r| w.owner(*r) == c && w.region(*r).occupied_by.is_none()).collect();
        if regions.is_empty() && p.regions.is_empty() { regions.push(w.country(c).capital); }
        if p.since >= year || regions.is_empty() { continue; }
        if let Some(u) = p.until.filter(|u| *u <= year) {
            for r in regions { let v = (-f64::from(year - u) / 12.0).exp(); let s = w.conflict.scars.entry(r).or_default(); *s = s.max(v); }
            continue;
        }
        let men = level(&p.fighters, year);
        let held = level(&p.hold, year);
        let mut rng = Rng::derive(w.seed, 0, "conflict.start", n as u64);
        let k = onset::found(w, ctx, band, c, regions.clone(), men, 0.35, cause, &mut rng);
        let since = Date::new(p.since, 1 + rng.below(12) as u32);
        let foe = p.foe.as_deref().and_then(id);
        let backing: Vec<Backing> = p.patrons.iter().filter(|x| x.1 <= year && x.2.is_none_or(|u| u > year)).filter_map(|x| id(&x.0)).filter(|x| w.country(*x).alive() && *x != c)
            .map(|x| { let rich = usd(w.country(x), w.country(x).econ.m.gdp); Backing { country: x, money: (men * 0.0011).min(rich * 0.0008), arms: (men * 0.0006).min(rich * 0.0005), training: true, haven: near[c.i()].contains(&x), since, known: vec![c], public: true, cause, ..Default::default() } }).collect();
        let appeal = onset::appeal(band);
        let people = regions.iter().map(|r| w.region(*r).pop.total()).sum::<f64>().max(1.0);
        let faith = (0.45 * (men / (people * 1000.0) / 0.0045).sqrt() + 0.6 * held).clamp(0.05, 0.85);
        let m = w.conflict.get_mut(k).unwrap();
        m.founded = since;
        m.since = since;
        m.opened = Some(since);
        m.seeded = true;
        m.foe = foe;
        m.arms = (0.3 + 0.35 * held + if backing.is_empty() { 0.0 } else { 0.15 }).min(0.8);
        m.backing = backing;
        m.state = p.state.clone().or(m.state.take());
        m.held = held;
        for x in &mut m.bases { x.hold = held; x.support = appeal.map(|a| (a * faith).min(0.95)); }
        m.phase = if p.frozen.is_some_and(|y| y <= year) { Course::Frozen } else { Course::Insurgency };
        if m.phase == Course::Frozen { m.truce = p.frozen.map(|y| Date::new(y, 6)); }
        let (acc, need) = (m.acc, men);
        let co = w.country_mut(c);
        let pay = need * co.econ.m.gdp / (co.population() * 1000.0).max(1.0) * 0.8;
        let from = co.regions[0].groups.iter().map(|g| g.acc).collect::<Vec<_>>();
        let part = pay * 0.35 / from.len() as f64;
        for a in from { co.econ.ledger.pay(a, acc, part, Flow::Crime); }
    }
    for x in &b.history.disputes {
        let (Some(by), Some(holder)) = (id(&x.by), id(&x.holder)) else { continue };
        if x.since.is_some_and(|s| s > year) || x.until.is_some_and(|u| u <= year) || !w.country(by).alive() || !w.country(holder).alive() { continue; }
        let region = x.region.as_deref().and_then(|r| ctx.data.find_region(r)).filter(|r| w.owner(*r) == holder);
        let mut rng = Rng::derive(w.seed, 0, "conflict.quarrel", (by.0 as u64) << 16 | holder.0 as u64);
        w.conflict.disputes.push(Quarrel { by, holder, region, kind: x.kind.clone(), weight: x.weight, strain: rng.f(), ..Default::default() });
    }
    let busy: std::collections::BTreeSet<CountryId> = w.conflict.movements.iter().filter(|m| m.phase.armed()).map(|m| m.against()).collect();
    for c in busy { let approach = if ni_nations::aggression(w, c) > 0.5 { Strategy::Force } else { Strategy::Contain }; w.conflict.stances.insert(c, Counter { approach, effort: 0.3, since: w.date, ..Default::default() }); }
    remember(w, &near);
    let facts = learn(w, ctx.data, &near);
    fight::warm(w, ctx, &facts);
    let force = fight::deployed(w, &facts);
    let sent: Vec<(CountryId, f64)> = w.conflict.movements.iter().filter_map(|m| force.get(&m.id).map(|a| (m.against(), a.men))).collect();
    for (c, men) in sent { if let Some(s) = w.conflict.stances.get_mut(&c) { s.men += men; } }
}

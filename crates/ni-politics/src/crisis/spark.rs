use super::play::Spark;
use crate::{government, succession};
use ni_core::{model::climate::DisasterKind, prelude::*};
use std::collections::BTreeSet;
use EntityRef as E;

pub struct Scene<'a> { pub news: Vec<&'a Event>, pub near: Vec<BTreeSet<CountryId>>, pub power: Vec<f64>, pub great: Vec<CountryId> }
impl<'a> Scene<'a> {
    pub fn new(w: &'a World) -> Self {
        let n = w.countries.len();
        let mut near = vec![BTreeSet::new(); n];
        for e in &w.network.edges {
            if e.a >= w.network.regions || e.b >= w.network.regions || !matches!(e.mode, Mode::Road | Mode::Rail) { continue; }
            let (a, b) = (w.region_loc[e.a as usize].0, w.region_loc[e.b as usize].0);
            if a != b { near[a.i()].insert(b); near[b.i()].insert(a); }
        }
        let power: Vec<f64> = w.countries.iter().map(|c| c.military.strength() + 1e-9 + 0.00002 * c.econ.m.gdp / c.econ.m.fx.max(1e-9)).collect();
        let mut great: Vec<CountryId> = w.country_ids().collect();
        great.sort_by(|a, b| power[b.i()].total_cmp(&power[a.i()]).then(a.cmp(b)));
        great.truncate(10);
        Scene { news: w.events.iter().rev().take_while(|e| e.date == w.date).collect(), near, power, great }
    }
    fn event(&self, c: CountryId, keys: &[&str]) -> Option<&&'a Event> { self.news.iter().find(|e| keys.contains(&e.key.as_str()) && e.countries.first() == Some(&c)) }
}
fn at_war(w: &World, a: CountryId, b: Option<CountryId>) -> bool { w.wars.iter().any(|x| x.until.is_none() && [(&x.attackers, &x.defenders), (&x.defenders, &x.attackers)].iter().any(|(p, q)| p.contains(&a) && b.is_none_or(|b| q.contains(&b)))) }
fn hot(co: &Country) -> f64 { co.regions.iter().map(|r| { let n: f64 = r.groups.iter().map(|g| g.size).sum::<f64>().max(1e-9); r.groups.iter().map(|g| g.radicalism * g.size).sum::<f64>() / n }).fold(0.0, f64::max) }

fn hazard(heat: f64, floor: f64) -> f64 { (0.02 * ((heat - floor) / 0.4).max(0.0).powi(2)).min(0.25) }

pub const ORDER: [&str; 13] = ["coup", "assassination", "nuclear", "ultimatum", "border", "fraud", "bank_run", "currency", "industrial", "strike", "leak", "hostages", "giant"];

pub fn check(w: &World, ctx: &Ctx, s: &Scene, c: CountryId, kind: &str) -> Option<Spark> {
    let co = w.country(c);
    let p = &co.politics;
    let date = w.date;
    let settled = date.months_since(w.settings.start) >= 6;
    let v = |k: &str| co.policy(ctx.data.policy(k));
    let own = |e: &Event| Spark { cause: e.cause, stake: (e.importance / 100.0).clamp(0.3, 0.95), region: e.region, ..Default::default() };
    match kind {
        "coup" => p.plot.as_ref().filter(|_| p.crisis.coup).map(|q| Spark { stake: 0.9, foe: q.foreign, ..Default::default() }),
        "assassination" => { let e = s.event(c, &["people.leader_shot", "people.leader_attempt", "people.leader_murdered"])?; let who = e.entities.get(1).and_then(|x| if let E::Person(x) = x { Some(*x) } else { None }).or_else(|| p.plot.as_ref().and_then(|q| q.members.first().copied())); Some(Spark { person: who, stake: if e.key == "people.leader_attempt" { 0.55 } else { 0.85 }, ..own(e) }) }
        "nuclear" => {
            if let Some(e) = s.event(c, &["military.false_alarm"]) { let foe = e.countries.get(1).copied(); return Some(Spark { foe, stake: 0.95, ..own(e) }); }
            let (foe, e) = s.news.iter().filter(|e| matches!(e.key.as_str(), "military.escalation" | "military.nuclear_alert") && e.importance >= 70.0).filter_map(|e| { let f = *e.countries.first()?; (f != c && w.country(f).forces.arsenal.alert >= 2 && w.diplomacy.score(c, f) < -35.0).then_some((f, *e)) }).min_by(|a, b| w.diplomacy.score(c, a.0).total_cmp(&w.diplomacy.score(c, b.0)).then(a.0.cmp(&b.0)))?;
            let direct = at_war(w, c, Some(foe)) || e.countries.get(1) == Some(&c) || w.diplomacy.threats.iter().any(|t| !t.resolved && t.from == foe && t.to == c);
            let grave = w.country(foe).forces.arsenal.alert >= 3 && (co.military.nukes > 0 || s.near[c.i()].contains(&foe));
            (direct || grave).then(|| Spark { foe: Some(foe), stake: if direct { 0.9 } else { 0.75 }, cause: e.cause, ..Default::default() })
        }
        "ultimatum" => { if !matches!(co.controller, Controller::Player { .. }) { return None; } let t = w.diplomacy.threats.iter().find(|t| t.to == c && !t.resolved && date.months_since(t.made) <= 1 && matches!(t.action.as_str(), "war" | "nuclear" | "invasion" | "strike"))?; Some(Spark { foe: Some(t.from), threat: Some(t.id), stake: if t.nuclear { 0.95 } else { 0.8 }, ..Default::default() }) }
        "border" => {
            if at_war(w, c, None) { return None; }
            let foe = s.near[c.i()].iter().copied().filter(|x| !at_war(w, *x, Some(c))).map(|x| {
                let f = w.country(x);
                let score = w.diplomacy.score(c, x);
                let heat = (-score - 30.0).max(0.0) / 70.0 + 0.35 * f64::from(co.military.mobilization.max(f.military.mobilization)) + 0.3 * w.diplomacy.threat(c, x).max(w.diplomacy.threat(x, c)) + 0.15 * w.country(x).military.readiness.max(co.military.readiness) - 0.25 * f64::from(u8::from(w.diplomacy.treaty(c, x, TreatyKind::NonAggression)));
                (heat, x)
            }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))?;
            (settled && ctx.rng("crisis.border", c.0 as u64).chance(hazard(foe.0, 0.6))).then(|| { let region = co.regions.iter().filter(|r| w.network.edges.iter().any(|e| e.a < w.network.regions && e.b < w.network.regions && ((RegionId(e.a as u16) == r.id && w.region_loc[e.b as usize].0 == foe.1) || (RegionId(e.b as u16) == r.id && w.region_loc[e.a as usize].0 == foe.1)))).map(|r| r.id).next(); Spark { foe: Some(foe.1), region, stake: (0.35 + 0.4 * foe.0).min(0.9), ..Default::default() } })
        }
        "fraud" => { let e = p.elections.last().filter(|e| e.date == date && e.fraud > 0.02)?; let seen = e.fraud * (0.3 + 0.7 * v("press_freedom")) * 12.0 + (1.0 - p.legitimacy) * 0.4; (seen > 0.55).then(|| Spark { stake: seen.min(0.95), ..Default::default() }) }
        "bank_run" => s.event(c, &["bank_run", "bank_crisis"]).map(|e| own(e)),
        "currency" => { let e = s.event(c, &["peg_broken", "currency_fall"])?; let fall = e.args.get("change").and_then(Value::as_f64).unwrap_or(25.0); (e.key == "peg_broken" || fall > 14.0).then(|| Spark { stake: (0.35 + fall / 60.0).min(0.95), ..own(e) }) }
        "industrial" => { let d = w.climate.disasters.iter().rev().take(60).find(|d| d.country == c && d.kind == DisasterKind::Accident && d.started == date && (d.dead > 40.0 || d.displaced > 20000.0))?; Some(Spark { region: d.sites.first().map(|x| x.region), stake: (0.35 + (d.dead / 400.0).min(0.5)).min(0.95), cause: Some(d.cause), ..Default::default() }) }
        "strike" => { let pr = &co.services.pressure; let heat = 0.8 * co.society.strikes.min(1.0) + 0.9 * pr.strike + 0.35 * pr.protest + 0.5 * (0.45 - p.approval).max(0.0) + 0.3 * v("union_rights") * (0.5 - p.approval).max(0.0); (settled && heat > 0.85 && p.approval < 0.5 && ctx.rng("crisis.strike", c.0 as u64).chance(0.12)).then(|| Spark { stake: (heat * 0.7).min(0.9), region: Some(co.capital), ..Default::default() }) }
        "leak" => {
            let e = s.news.iter().find(|e| (e.key == "people.scandal" || e.key == "politics.rollout_exposed" || e.key == "politics.audit_theft") && e.countries.first() == Some(&c) && e.importance >= 40.0 && match e.entities.first() { Some(E::Person(x)) => { let q = w.person(*x); q.office.is_some_and(|o| o != Office::OppositionLeader) || Some(*x) == succession::chief(w, c) } _ => e.key != "people.scandal" })?;
            Some(Spark { person: e.entities.first().and_then(|x| if let E::Person(x) = x { Some(*x) } else { None }), stake: (e.importance / 80.0).min(0.9), cause: e.cause, ..Default::default() })
        }
        "hostages" => {
            let cells: f64 = p.parties.iter().map(|q| q.cells).sum();
            let heat = 1.1 * hot(co) + 1.6 * cells + 0.35 * (1.0 - co.services.counter) + 0.25 * f64::from(u8::from(at_war(w, c, None))) - 0.2 * v("police_powers") - 0.25 * v("surveillance");
            let foe = w.country_ids().filter(|x| *x != c && w.diplomacy.score(c, *x) < -45.0 && !w.country(*x).politics.regime.democratic()).min_by(|a, b| w.diplomacy.score(c, *a).total_cmp(&w.diplomacy.score(c, *b)).then(a.cmp(b)));
            (settled && ctx.rng("crisis.hostages", c.0 as u64).chance(hazard(heat, 0.7))).then(|| Spark { foe, stake: (0.4 + 0.4 * heat).min(0.9), region: co.regions.iter().max_by(|a, b| a.unrest.total_cmp(&b.unrest).then(b.id.cmp(&a.id))).map(|r| r.id), ..Default::default() })
        }
        "giant" => {
            let e = s.news.iter().find(|e| matches!(e.key.as_str(), "politics.ruler_died" | "politics.leader_died" | "politics.coup") && e.countries.first().is_some_and(|f| *f != c && s.great.contains(f) && !at_war(w, c, Some(*f)) && (s.near[c.i()].contains(f) || w.diplomacy.score(c, *f).abs() > 45.0 || s.great.contains(&c))))?;
            let f = e.countries[0];
            let near = s.near[c.i()].contains(&f);
            (near || matches!(co.controller, Controller::Player { .. })).then(|| Spark { foe: Some(f), stake: if near { 0.7 } else { 0.5 }, cause: e.cause, ..Default::default() })
        }
        _ => None,
    }.filter(|_| co.population() > 0.05 && government::weight(co) > 0.0)
}

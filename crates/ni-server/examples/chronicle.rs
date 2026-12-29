#![recursion_limit = "1024"]
use ni_core::prelude::*;
use std::io::Write;
use std::sync::Arc;

fn round(x: f64) -> Value { if x.is_finite() && x != 0.0 { let k = 10f64.powi(5 - x.abs().log10().floor() as i32); let y = (x * k).round() / k; if y.is_finite() { json!(y) } else { json!(x) } } else if x == 0.0 { json!(0) } else { json!(null) } }
fn list(v: &[f64]) -> Value { Value::Array(v.iter().map(|x| round(*x)).collect()) }
fn aged(c: &Country, lo: usize, hi: usize) -> f64 { c.regions.iter().map(|r| r.pop.aged(lo, hi)).sum::<f64>() }
fn staff(c: &Country) -> Vec<f64> { let mut v = vec![0.0; c.econ.x.output.len()]; for p in &c.econ.plants { if let Some(x) = v.get_mut(p.industry.i()) { *x += p.workers; } } v }
fn power(c: &Country, d: &GameData) -> Vec<f64> { ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().map(|k| d.find_industry(k).map_or(0.0, |i| c.econ.plants.iter().filter(|p| p.industry == i).map(|p| p.capacity * p.utilization).sum())).collect() }
fn table(w: &World, c: &Country) -> [f64; 4] {
    let (mut rain, mut heat, mut all) = (0.0, 0.0, 1e-9);
    for r in &c.regions { let (e, n) = (w.climate.effect(r.id), r.groups[GroupKind::Farmers.i()].size); rain += n * f64::from(e.crops); heat += n * f64::from(e.grain); all += n; }
    let b = &c.society.ills.body;
    [rain / all, heat / all, b.eaten / b.fact("kcal").max(1e-9), b.lacking]
}
fn grid(w: &World, d: &GameData, c: &Country) -> Value {
    let (e, u, lit) = (&c.econ, &c.econ.x.upkeep, d.good("electricity").i());
    let kinds: Vec<Value> = ["power_coal", "power_gas", "power_nuclear", "power_renewable"].iter().filter_map(|k| d.find_industry(k)).map(|i| { let own = || e.plants.iter().filter(|p| p.industry == i); list(&[own().map(|p| p.capacity).sum(), own().map(|p| p.capacity * c.regions[p.region as usize].econ.eff).sum(), e.x.run0.get(i.i()).copied().unwrap_or(0.0)]) }).collect();
    let n = c.regions.len().max(1) as f64;
    let sky = |f: fn(&ni_core::model::climate::Effects) -> f32| c.regions.iter().map(|r| f64::from(f(&w.climate.effect(r.id)))).sum::<f64>() / n;
    json!({"state": round(c.asset(2).condition()), "paid": round(u.paid), "bill": round(u.bill), "urgent": round(u.urgent), "price": round(u.price), "plants": kinds, "sky": list(&[sky(|e| e.hydro), sky(|e| e.wind), sky(|e| e.solar)]), "bought": round(e.imports[lit]), "sold": round(e.exports[lit]), "asked": round(e.x.dem[lit])})
}
fn state(w: &World, d: &GameData, c: &Country, mean: &[f64; 15]) -> Value {
    let (e, m, x, s, p) = (&c.econ, &c.econ.m, &c.econ.x, &c.society, &c.politics);
    let sum = |v: &[f64]| list(v);
    json!({"iso": c.iso3, "full": c.full(), "alive": c.alive(), "pop": round(c.population()), "regions": c.regions.len(), "regime": format!("{:?}", p.regime), "approval": round(p.approval), "stability": round(p.stability), "legitimacy": round(p.legitimacy), "coup_risk": round(p.coup_risk),
        "gdp": round(m.gdp), "usd": round(mean[0]), "real": round(mean[1]), "real_end": round(m.gdp_real), "growth": round(m.growth), "cpi": round(m.cpi), "inflation": round(m.inflation), "unemployment": round(mean[2]), "rate": round(mean[3]), "yield": round(mean[4]), "fx": round(m.fx), "fx_mean": round(mean[5]),
        "exports": round(mean[6]), "imports": round(mean[7]), "revenue": round(m.revenue), "spending": round(m.spending), "debt": round(m.debt), "reserves": round(m.reserves), "stock": round(m.stock_index), "gini": round(m.gini), "shadow": round(m.shadow_share), "wage": round(m.wage),
        "fx_regime": format!("{:?}", x.cur.regime), "fx_debt": round(x.cur.fx_debt), "default_months": x.default_months, "funding": round(x.funding), "expected": round(x.expected), "panic": round(x.panic), "equity": round(e.bank_equity), "loans": round(e.loans), "hh_loans": round(x.hh_loans), "bad": round(e.bad_loans), "capital_flow": round(x.capital_flow), "foreign_assets": round(x.foreign_assets), "ext_value": round(x.ext_value), "fund": round(x.owed_abroad()),
        "bonds": sum(&[x.bonds.bank, x.bonds.central, x.bonds.foreign, x.bonds.domestic]), "avg_yield": round(x.avg_yield), "participation": round(x.participation), "u_natural": round(x.u_natural), "labor_force": round(x.labor_force), "tfp": round(x.tfp_index), "trend": round(x.tfp_trend), "adopt": sum(&x.adopt), "dispatch": sum(&x.dispatch), "gwh": round(x.gwh), "final": sum(&x.final_use),
        "chase": sum(&[x.chase.level0, x.chase.level, x.chase.gap, x.chase.catchup, x.chase.rebound, x.chase.under, x.chase.worth]), "parts": sum(&x.chase.parts),
        "births": round(c.regions.iter().map(|r| r.pop.births_y).sum()), "deaths": round(c.regions.iter().map(|r| r.pop.deaths_y).sum()), "migration": round(s.migration), "foreign_born": round(s.foreign_born), "fertility": round(s.folk.period * s.birth_k), "wished": round(s.folk.children), "median": round(s.folk.median(s.folk.passed(w.date))), "came": round(s.folk.came), "left": round(s.folk.left), "schooled": round(s.folk.girls), "planned": round(s.folk.planned), "learnt": round(s.folk.learnt), "taught": round(s.folk.taught), "why_births": s.folk.why, "young": round(aged(c, 0, 15)), "old": round(aged(c, 65, 85)), "life": round(s.ills.body.life), "starved": round(s.ills.body.starved), "health": round(s.health), "education": round(s.education), "crime": round(s.crime), "mood": round(s.mood), "displaced": round(s.refuge.displaced), "abroad": round(s.refuge.abroad()),
        "town": round(c.regions.iter().map(|r| r.pop.townspeople()).sum::<f64>() / c.population().max(1e-9)), "slum": round(c.regions.iter().map(|r| r.pop.slums() * r.pop.total()).sum::<f64>()), "moved": round(s.towns.moved), "pace": s.towns.why.values().map(|x| round(*x)).collect::<Vec<_>>(), "farmers": round(c.regions.iter().map(|r| r.groups[1].size).sum()), "working": round(c.regions.iter().flat_map(|r| &r.groups[..7]).map(|g| g.size).sum()), "crime": round(s.crime),
        "suicides": round(s.ills.body.suicides), "smoke": round(s.ills.body.fact("smoke")),
        "military": round(c.policy(w_policy(w, "spend_military"))), "personnel": round(c.military.personnel), "nukes": c.military.nukes, "price": mean[8], "wars": w.wars.iter().filter(|x| x.until.is_none() && (x.attackers.contains(&c.id) || x.defenders.contains(&c.id))).count(),
        "top": c.regions.iter().map(|r| r.pop.total()).fold(0.0, f64::max) / c.population().max(1e-9),
        "supply": sum(&e.supply), "made": sum(&x.output), "crew": sum(&staff(c)), "own": sum(&[0, 1].map(|k| c.regions.iter().map(|r| r.econ.own.people[k]).sum())), "worth": round(c.firms.iter().map(|f| f.share_price * f.shares).sum()), "real_rate": round(x.neutral), "vacancies": round(x.vacancies), "distress": round(x.distress), "home": round(c.regions.iter().map(|r| r.econ.home.price * r.pop.total()).sum::<f64>() / c.population().max(1e-9)), "used": [round(x.grip[0]), round(x.grip[1])], "power": sum(&power(c, d)), "burn": sum(&x.burn), "infeed": sum(&d.industries.iter().enumerate().filter(|(_, i)| i.id.starts_with("power_")).map(|(i, _)| x.infeed[i]).collect::<Vec<_>>()), "grid": grid(w, d, c), "dark": round(mean[11]), "unlit": round(mean[14]), "table": sum(&[mean[9], mean[10], mean[12], mean[13]]), "fleet": sum(&[x.fleet.cars[0], x.fleet.cars[1], x.fleet.sold[0], x.fleet.sold[1], x.fleet.goal, x.fleet.worth[0], x.fleet.worth[1], x.fleet.worth[3], x.fleet.lorry[0], x.fleet.lorry[1], x.fleet.lorry[2], x.fleet.heat[0], x.fleet.heat[1], x.fleet.heat[2], x.fleet.warm[0], x.fleet.warm[1], x.fleet.thirst, x.fleet.load, x.fleet.swap[0], x.fleet.swap[1], x.fleet.swap[2]]), "tech": c.tech.level.values().map(|v| round(*v)).collect::<Vec<_>>()})
}
thread_local! { static POLICY: std::cell::RefCell<std::collections::BTreeMap<String, PolicyId>> = Default::default(); }
fn w_policy(_: &World, k: &str) -> PolicyId { POLICY.with(|p| p.borrow()[k]) }

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years, start): (u64, i32, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"), args[3].parse().expect("start year"));
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args[4]).expect("output"));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    POLICY.with(|p| { p.borrow_mut().insert("spend_military".into(), data.policy("spend_military")); });
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let lit = data.good("electricity").i();
    let still = |w: &World| w.countries.iter().map(|c| { let m = &c.econ.m; let f = m.fx.max(1e-12); let q = table(w, c); [m.gdp / f, m.gdp_real, m.unemployment, m.policy_rate, m.bond_yield, m.fx, m.exports / f, m.imports / f, 0.0, q[0], q[1], c.econ.x.short.get(lit).map_or(0.0, |v| v.max(0.0)), q[2], q[3], 1.0 - c.econ.x.fill[lit]] }).collect::<Vec<_>>();
    writeln!(out, "{}", json!({"kind": "head", "seed": seed, "start": start, "goods": data.goods.iter().map(|g| g.id.clone()).collect::<Vec<_>>(), "industries": data.industries.iter().map(|g| g.id.clone()).collect::<Vec<_>>(), "states": e.world.countries.iter().map(|c| c.iso3.clone()).collect::<Vec<_>>()})).unwrap();
    let zero = still(&e.world);
    for (c, m) in e.world.countries.iter().zip(&zero) { writeln!(out, "{}", json!({"kind": "state", "year": start - 1, "v": state(&e.world, &data, c, m)})).unwrap(); }
    for y in 0..years {
        let mut sum = vec![[0.0; 15]; e.world.countries.len()];
        for _ in 0..12 {
            let seen = e.world.events.len();
            e.step_month(&[]);
            let w = &e.world;
            for (s, m) in sum.iter_mut().zip(still(w)) { for (a, b) in s.iter_mut().zip(m) { *a += b / 12.0; } }
            let d = w.date.plus(-1);
            let now = [d.year(), d.month() as i32];
            writeln!(out, "{}", json!({"kind": "month", "at": now, "price": list(&w.trade.world_price), "assets": list(&w.trade.asset_price), "stock": w.countries.iter().map(|c| round(c.econ.m.stock_index)).collect::<Vec<_>>(), "fx": w.countries.iter().map(|c| round(c.econ.m.fx)).collect::<Vec<_>>(), "cpi": w.countries.iter().map(|c| round(c.econ.m.cpi)).collect::<Vec<_>>(), "bank": w.countries.iter().map(|c| list(&[c.econ.m.inflation, c.econ.x.expected, c.econ.m.policy_rate])).collect::<Vec<_>>()})).unwrap();
            for x in &w.events[seen.min(w.events.len())..] {
                let who: Vec<&str> = x.countries.iter().take(4).map(|c| w.country(*c).iso3.as_str()).collect();
                writeln!(out, "{}", json!({"kind": "event", "at": now, "key": x.key, "who": who, "args": x.args})).unwrap();
            }
        }
        let w = &e.world;
        for (c, m) in w.countries.iter().zip(&sum) { writeln!(out, "{}", json!({"kind": "state", "year": start + y, "v": state(w, &data, c, m)})).unwrap(); }
        let (lo, hi) = (Date::new(start + y, 1), Date::new(start + y + 1, 1));
        let hurt: Vec<Value> = w.climate.disasters.iter().filter(|g| g.started >= lo && g.started < hi).map(|g| json!([g.kind.id(), w.country(g.country).iso3, round(g.dead), round(g.loss / w.country(g.country).econ.m.fx.max(1e-12)), round(g.displaced)])).collect();
        let bands: Vec<Value> = w.conflict.movements.iter().filter(|m| m.opened.is_some()).map(|m| json!([m.id, w.country(m.home).iso3, m.band.id(), m.phase.id(), round(m.fighters), round(m.killed()), round(m.toll()), m.seeded])).collect();
        let wars: Vec<Value> = w.wars.iter().map(|x| json!([x.attackers.iter().map(|c| w.country(*c).iso3.clone()).collect::<Vec<_>>(), x.defenders.iter().map(|c| w.country(*c).iso3.clone()).collect::<Vec<_>>(), x.goal, x.since.year(), x.until.map(|d| d.year()), round(x.losses.iter().sum()), round(x.civilian), x.outcome])).collect();
        let plagues: Vec<Value> = w.plagues.list.iter().map(|p| json!([p.id, p.kind, p.name, p.since.year(), round(p.dead), round(p.cases), round(p.r0), p.over.map(|d| d.year())])).collect();
        writeln!(out, "{}", json!({"kind": "world", "year": start + y, "warming": round(w.climate.warming), "emissions": round(w.climate.emissions), "emitted": round(w.climate.emitted), "pack": round(w.trade.fuels.pack), "cells": round(w.trade.fuels.cells), "electric": round(w.trade.fuels.share), "disasters": hurt, "movements": bands, "wars": wars, "plagues": plagues, "frontier": w.progress.frontier, "known": w.countries.iter().map(|c| c.society.ills.known.iter().map(|k| k.dead).sum::<f64>()).sum::<f64>()})).unwrap();
        println!("{} done", start + y);
    }
}

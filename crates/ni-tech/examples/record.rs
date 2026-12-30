use ni_core::prelude::*;
use std::collections::BTreeMap;
use std::sync::Arc;

struct Run { since: Date, first: f64, truth: f64, reached: f64, spent: f64 }

fn main() {
    let arg = |i: usize, usual: i32| std::env::args().nth(i).and_then(|x| x.parse().ok()).unwrap_or(usual);
    let (seed, years, start) = (arg(1, 1), arg(2, 10), arg(3, 2027));
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let mut engine = ni_server::new_engine(data.clone(), seed as u64, "en");
    let mut open: BTreeMap<(CountryId, String, bool), Run> = BTreeMap::new();
    let mut count: BTreeMap<(bool, &str), u32> = BTreeMap::new();
    let (mut usual, mut dropped): (Vec<f64>, Vec<f64>) = Default::default();
    let mut wished: BTreeMap<(CountryId, String), u32> = BTreeMap::new();
    for _ in 0..years * 12 {
        let ctx = engine.ctx();
        for c in engine.world.countries.iter().filter(|c| c.tech.ventures.iter().any(|v| v.mega)) {
            for o in ni_tech::TechSystem.candidates(&engine.world, &ctx, c.id).into_iter().filter(|o| o.action == "tech.stop") { *wished.entry((c.id, o.params["venture"].as_str().unwrap_or_default().to_string())).or_default() += 1; }
        }
        drop(ctx);
        engine.step_month(&[]);
        let w = &engine.world;
        for c in &w.countries {
            if c.tech.ventures.iter().any(|v| v.mega) { usual.push(c.econ.x.fiscal.held); }
            for v in &c.tech.ventures {
                let key = (c.id, v.what.clone(), v.mega);
                if !open.contains_key(&key) { *count.entry((v.mega, "begun")).or_default() += 1; }
                let r = open.entry(key).or_insert(Run { since: v.since, first: v.cost, truth: v.hidden, reached: 0.0, spent: 0.0 });
                r.reached = v.progress;
                r.spent = v.spent;
            }
        }
        let gone: Vec<_> = open.keys().filter(|k| !w.country(k.0).tech.ventures.iter().any(|v| v.what == k.1 && v.mega == k.2)).cloned().collect();
        for k in gone {
            let r = open.remove(&k).unwrap();
            let t = &w.country(k.0).tech;
            let end = if k.2 && t.built.contains_key(&k.1) || !k.2 && t.has(&k.1) { "finished" } else { "abandoned" };
            *count.entry((k.2, end)).or_default() += 1;
            if k.2 && end == "abandoned" { dropped.push(w.country(k.0).econ.x.fiscal.held); }
            println!("{} {} {} {end} after {} months at {:.0}%, truth {:.2} of the estimate, spent {:.2}", w.date.year(), w.country(k.0).iso3, k.1, w.date.months_since(r.since), r.reached * 100.0, r.truth / r.first, r.spent / r.first);
        }
    }
    for ((mega, what), n) in &count { println!("{} {what}: {n}", if *mega { "megaprojects" } else { "programmes" }); }
    println!("megaprojects their state wished to stop in some month: {}", wished.len());
    for ((c, what, mega), r) in open.iter().filter(|x| x.0.2) {
        let v = engine.world.country(*c).tech.ventures.iter().find(|v| v.what == *what && v.mega == *mega).unwrap();
        println!("runs on: {} {what} for {} months at {:.0}%, truth {:.2} of the estimate, monthly {:.4} of its budget, wished to stop in {} months", engine.world.country(*c).iso3, engine.world.date.months_since(r.since), r.reached * 100.0, r.truth / r.first, v.monthly * 12.0 / (v.budget * engine.world.country(*c).econ.m.gdp).max(1e-9), wished.get(&(*c, what.clone())).copied().unwrap_or(0));
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    println!("part of planned spending held back: {:.3} in a month with a megaproject, {:.3} when one is dropped", mean(&usual), mean(&dropped));
    println!("still running: {} megaprojects, {} programmes", open.keys().filter(|k| k.2).count(), open.keys().filter(|k| !k.2).count());
    let w = &engine.world;
    let thefts: Vec<&Operation> = w.ops.iter().filter(|o| o.kind == "steal_tech").collect();
    let done: Vec<&&Operation> = thefts.iter().filter(|o| o.status == OpStatus::Succeeded).collect();
    let found = done.iter().filter(|o| matches!(o.target, EntityRef::Country(c) if o.detected_by.contains(&c))).count();
    println!("thefts of technology: {} ordered, {} networks placed, {found} of them found out", thefts.len(), done.len());
    let mut by: BTreeMap<(&str, String), u32> = BTreeMap::new();
    for o in &thefts { if let EntityRef::Country(c) = o.target { *by.entry((&w.country(o.actor).iso3, w.country(c).iso3.to_string())).or_default() += 1; } }
    println!("thief and victim: {by:?}");
    let mut kept: Vec<(f64, String)> = w.countries.iter().map(|c| (c.tech.stolen.values().sum::<f64>() / 16.0, c.iso3.to_string())).filter(|x| x.0 > 0.0).collect();
    kept.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("years of development held by theft, mean of the fields: {:?}", kept.iter().take(8).map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>());
    let mut list: BTreeMap<String, u32> = BTreeMap::new();
    for e in engine.world.events.iter().filter(|e| e.key.starts_with("tech.")) { *list.entry(e.key.clone()).or_default() += 1; }
    println!("{list:?}");
}

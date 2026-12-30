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
    for _ in 0..years * 12 {
        engine.step_month(&[]);
        let w = &engine.world;
        for c in &w.countries {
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
            println!("{} {} {} {end} after {} months at {:.0}%, truth {:.2} of the estimate, spent {:.2}", w.date.year(), w.country(k.0).iso3, k.1, w.date.months_since(r.since), r.reached * 100.0, r.truth / r.first, r.spent / r.first);
        }
    }
    for ((mega, what), n) in &count { println!("{} {what}: {n}", if *mega { "megaprojects" } else { "programmes" }); }
    println!("still running: {} megaprojects, {} programmes", open.keys().filter(|k| k.2).count(), open.keys().filter(|k| !k.2).count());
    let mut list: BTreeMap<String, u32> = BTreeMap::new();
    for e in engine.world.events.iter().filter(|e| e.key.starts_with("tech.")) { *list.entry(e.key.clone()).or_default() += 1; }
    println!("{list:?}");
}

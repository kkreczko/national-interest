use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("ziarno"), args[2].parse().expect("lata"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("dane"));
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    e.paranoid = true;
    let t = std::time::Instant::now();
    let mut peak = BTreeMap::<usize, f64>::new();
    let start: Vec<(f64, f64)> = e.world.countries.iter().map(|c| (c.econ.m.gdp_real, c.econ.m.debt / c.econ.m.gdp)).collect();
    let watch: Vec<CountryId> = args.get(3).map(|v| v.split(',').filter_map(|k| data.find_country(k)).collect()).unwrap_or_default();
    let mut lap = std::time::Instant::now();
    let mut seen = BTreeMap::<String, f64>::new();
    for month in 0..years * 12 {
        if month % 6 == 0 {
            for id in &watch {
                let c = e.world.country(*id);
                let p = &c.politics;
                let n = c.population().max(1e-9);
                let mean = |f: &dyn Fn(&Region, &Group) -> f64| c.regions.iter().flat_map(|r| r.groups.iter().map(move |g| f(r, g) * g.size)).sum::<f64>() / c.regions.iter().flat_map(|r| r.groups.iter()).map(|g| g.size).sum::<f64>().max(1e-9);
                let unrest = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / n;
                let why = |k: &str| { let mut v: Vec<(String, f64)> = p.anchors.iter().filter(|(a, _)| a.starts_with(k) && !a.ends_with("/base") && !a.ends_with("/last")).map(|(a, b)| (a.trim_start_matches(k).trim_start_matches("why.").to_string(), *b)).collect(); v.sort_by(|a, b| a.0.cmp(&b.0)); v.iter().map(|(a, b)| format!("{a} {b:+.3}")).collect::<Vec<_>>().join(" ") };
                println!("{} mies {:3} stab {:.2} legit {:.2} poparcie {:.2} zaufanie {:.2} bunt {:.3} radykalizm {:.3} nastrój {:+.3} strajki {:.2} | bezr {:.1} infl {:.1} wzrost {:.1}", c.iso3, month, p.stability, p.legitimacy, p.approval, c.society.trust, unrest, mean(&|_, g| g.radicalism), mean(&|_, g| g.mood), c.society.strikes, c.econ.m.unemployment * 100.0, c.econ.m.inflation * 100.0, c.econ.m.growth * 100.0);
                println!("    stab: {}", why("stability/"));
                println!("    legit: {}", why("legitimacy/"));
            }
        }
        e.step_month(&[]);
        if month % 12 == 11 {
            let now = e.spent().clone();
            let w = &e.world;
            let mem: usize = w.people.iter().map(|p| p.memories.len()).sum();
            println!("rok {:2}: {:5.1} s | {} | zdarzeń {} przyczyn {} operacji {} osób {} wspomnień {} więzi {}", month / 12 + 1, lap.elapsed().as_secs_f64(), now.iter().map(|(k, v)| format!("{k} {:.1}", (v - seen.get(k).copied().unwrap_or(0.0)) / 1000.0)).collect::<Vec<_>>().join(" "), w.events.len(), w.causes.len(), w.ops.len(), w.people.len(), mem, w.ties.list.len());
            seen = now;
            lap = std::time::Instant::now();
        }
        for c in e.world.countries.iter().filter(|c| c.full()) { let u = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / c.population().max(1e-9); let p = peak.entry(c.id.i()).or_default(); *p = p.max(u); }
    }
    println!("ziarno {seed}, {years} lat, {:.1} s", t.elapsed().as_secs_f64());
    let mut keys = BTreeMap::<String, usize>::new();
    for x in &e.world.events { *keys.entry(x.key.clone()).or_default() += 1; }
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{}", keys.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    for x in e.world.events.iter().filter(|x| ["politics.revolution", "politics.coup", "uprising", "uprising_wave", "politics.regime_change", "default", "hyperinflation"].contains(&x.key.as_str())) { println!("{:?} {} {}", x.date, x.key, x.countries.iter().map(|c| data.countries[c.i()].iso3.as_str()).collect::<Vec<_>>().join("+")); }
    for id in &watch {
        let c = e.world.country(*id);
        let (mut office, mut camp, mut other, mut weight) = (0, 0, 0, 0.0);
        for x in e.world.events.iter().filter(|x| x.key == "people.scandal" && x.countries.contains(id)) {
            let Some(EntityRef::Person(p)) = x.entities.first() else { continue };
            let p = e.world.person(*p);
            if p.office.is_some_and(|o| o != Office::OppositionLeader) { office += 1; weight += p.influence; } else if p.party.is_some_and(|i| c.politics.governing(i)) { camp += 1; weight += p.influence; } else { other += 1; }
        }
        let mut own = BTreeMap::<String, usize>::new();
        for x in e.world.events.iter().filter(|x| x.countries.first() == Some(id) && (x.key.starts_with("people.") || x.key.starts_with("politics."))) { *own.entry(x.key.clone()).or_default() += 1; }
        let mut own: Vec<_> = own.into_iter().collect();
        own.sort_by_key(|x| std::cmp::Reverse(x.1));
        println!("{} zdarzenia: {}", c.iso3, own.iter().take(22).map(|(k, n)| format!("{} {n}", k.trim_start_matches("people.").trim_start_matches("politics."))).collect::<Vec<_>>().join(", "));
        let mut ops = BTreeMap::<String, [usize; 2]>::new();
        for o in e.world.ops.iter().filter(|o| o.actor == *id) { let x = ops.entry(o.kind.clone()).or_default(); x[0] += 1; if o.published.is_some() { x[1] += 1; } }
        println!("{} operacje (wszystkie/ujawnione): {}", c.iso3, ops.iter().map(|(k, n)| format!("{k} {}/{}", n[0], n[1])).collect::<Vec<_>>().join(", "));
        let people = e.world.people.iter().filter(|p| p.country == *id && p.active()).count();
        let ruling = e.world.people.iter().filter(|p| p.country == *id && p.active() && p.party.is_some_and(|i| c.politics.governing(i))).count();
        println!("{} skandale: urzędnicy {office}, obóz rządzący {camp}, inni {other}, suma wpływu {weight:.2}; ludzi {people}, w obozie rządzącym {ruling}, presja {:.2}", c.iso3, c.services.pressure.scandal);
    }
    println!("kraj  wzrost% infl% bezr% dług0 dług saldo% poparcie stab bunt(szczyt)");
    for c in e.world.countries.iter().filter(|c| c.full()) {
        let m = &c.econ.m;
        let s = start[c.id.i()];
        println!("{} {:6.1} {:6.1} {:5.1} {:5.0} {:5.0} {:6.1} {:5.0} {:4.0} {:4.0}", c.iso3, ((m.gdp_real / s.0).powf(1.0 / years as f64) - 1.0) * 100.0, m.inflation * 100.0, m.unemployment * 100.0, s.1 * 100.0, m.debt / m.gdp * 100.0, (m.revenue - m.spending) / m.gdp * 100.0, c.politics.approval * 100.0, c.politics.stability * 100.0, peak[&c.id.i()] * 100.0);
    }
}

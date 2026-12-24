use ni_core::prelude::*;
use std::{collections::BTreeMap, sync::Arc};
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (args[1].parse().expect("seed"), args[2].parse().expect("years"));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "pl");
    e.paranoid = true;
    let t = std::time::Instant::now();
    let mut peak = BTreeMap::<usize, f64>::new();
    let start: Vec<(f64, f64)> = e.world.countries.iter().map(|c| (c.econ.m.gdp_real, c.econ.m.debt / c.econ.m.gdp)).collect();
    let watch: Vec<CountryId> = args.get(3).map(|v| v.split(',').filter_map(|k| data.find_country(k)).collect()).unwrap_or_default();
    let price0 = e.world.trade.world_price.clone();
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
                println!("{} month {:3} stab {:.2} legit {:.2} approval {:.2} trust {:.2} revolt {:.3} radicalism {:.3} mood {:+.3} strikes {:.2} | unempl {:.1} infl {:.1} growth {:.1}", c.iso3, month, p.stability, p.legitimacy, p.approval, c.society.trust, unrest, mean(&|_, g| g.radicalism), mean(&|_, g| g.mood), c.society.strikes, c.econ.m.unemployment * 100.0, c.econ.m.inflation * 100.0, c.econ.m.growth * 100.0);
                println!("    stab: {}", why("stability/"));
                println!("    legit: {}", why("legitimacy/"));
                println!("    pillars: {}", p.pillars.iter().map(|x| format!("{x:.2}")).collect::<Vec<_>>().join(" "));
                for k in ["pillar.army/", "pillar.services/", "pillar.elites/", "pillar.fourth/"] { let t = why(k); if !t.is_empty() { println!("      {k} {t}"); } }
            }
        }
        e.step_month(&[]);
        if month % 12 == 11 {
            let mut moved: Vec<(f64, &str)> = e.world.trade.world_price.iter().zip(&price0).zip(&data.goods).map(|((p, q), g)| (p / q.max(1e-9), g.id.as_str())).collect();
            moved.sort_by(|a, b| b.0.total_cmp(&a.0));
            println!("world prices year {:2}: {} ... {}", month / 12 + 1, moved.iter().take(7).map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>().join(", "), moved.iter().rev().take(3).map(|x| format!("{} {:.2}", x.1, x.0)).collect::<Vec<_>>().join(", "));
            let now = e.spent().clone();
            let w = &e.world;
            let mem: usize = w.people.iter().map(|p| p.memories.len()).sum();
            println!("year {:2}: {:5.1} s | {} | events {} causes {} operations {} people {} memories {} ties {}", month / 12 + 1, lap.elapsed().as_secs_f64(), now.iter().map(|(k, v)| format!("{k} {:.1}", (v - seen.get(k).copied().unwrap_or(0.0)) / 1000.0)).collect::<Vec<_>>().join(" "), w.events.len(), w.causes.len(), w.ops.len(), w.people.len(), mem, w.ties.list.len());
            seen = now;
            lap = std::time::Instant::now();
        }
        for c in e.world.countries.iter().filter(|c| c.full()) { let u = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / c.population().max(1e-9); let p = peak.entry(c.id.i()).or_default(); *p = p.max(u); }
    }
    let mut routes: BTreeMap<String, usize> = BTreeMap::new();
    for x in e.world.events.iter().filter(|x| x.key == "people.op_exposed") { *routes.entry(format!("{} {}", x.args.get("kind").and_then(|v| v.as_str()).unwrap_or("?").trim_start_matches("#op."), x.args.get("route").and_then(|v| v.as_str()).unwrap_or("?").trim_start_matches("#route."))).or_default() += 1; }
    let mut kinds: BTreeMap<String, [usize; 2]> = BTreeMap::new();
    for o in &e.world.ops { let k = kinds.entry(o.kind.clone()).or_default(); k[0] += 1; if o.published.is_some() { k[1] += 1; } }
    println!("operations in the world (all/exposed): {}", kinds.iter().map(|(k, v)| format!("{k} {}/{}", v[0], v[1])).collect::<Vec<_>>().join(", "));
    println!("ways of exposure: {}", routes.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", "));
    println!("seed {seed}, {years} years, {:.1} s", t.elapsed().as_secs_f64());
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
        println!("{} events: {}", c.iso3, own.iter().take(22).map(|(k, n)| format!("{} {n}", k.trim_start_matches("people.").trim_start_matches("politics."))).collect::<Vec<_>>().join(", "));
        let mut ops = BTreeMap::<String, [usize; 2]>::new();
        for o in e.world.ops.iter().filter(|o| o.actor == *id) { let x = ops.entry(o.kind.clone()).or_default(); x[0] += 1; if o.published.is_some() { x[1] += 1; } }
        println!("{} operations (all/exposed): {}", c.iso3, ops.iter().map(|(k, n)| format!("{k} {}/{}", n[0], n[1])).collect::<Vec<_>>().join(", "));
        let people = e.world.people.iter().filter(|p| p.country == *id && p.active()).count();
        let ruling = e.world.people.iter().filter(|p| p.country == *id && p.active() && p.party.is_some_and(|i| c.politics.governing(i))).count();
        let own = EntityRef::Country(c.id);
        let mut mem: BTreeMap<String, (f64, usize)> = BTreeMap::new();
        let mut folk = 0usize;
        for q in e.world.people.iter().filter(|q| q.country == c.id && q.active()) { folk += 1; for m in q.memories.iter().filter(|m| m.about == own) { let a = m.weight.abs(); let v = if a >= 0.6 { m.weight } else { m.weight * 0.5f64.powf(e.world.date.months_since(m.date).max(0) as f64 / (14.0 + 90.0 * a)) }; let x = mem.entry(m.key.clone()).or_default(); x.0 += v; x.1 += 1; } }
        let mut mem: Vec<_> = mem.into_iter().collect();
        mem.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
        println!("{} memory of their own country ({folk} people, sum per person {:+.3}): {}", c.iso3, mem.iter().map(|x| x.1.0).sum::<f64>() / folk.max(1) as f64, mem.iter().take(9).chain(mem.iter().rev().take(5)).map(|(k, (v, n))| format!("{k} {:+.3}/{n}", v / folk.max(1) as f64)).collect::<Vec<_>>().join(", "));
        println!("{} scandals: officials {office}, governing camp {camp}, others {other}, sum of influence {weight:.2}; people {people}, in the governing camp {ruling}, pressure {:.2}", c.iso3, c.services.pressure.scandal);
    }
    println!("country  growth% infl% unempl% debt0 debt balance% approval stab revolt(peak)");
    for c in e.world.countries.iter().filter(|c| c.full()) {
        let m = &c.econ.m;
        let s = start[c.id.i()];
        println!("{} {:6.1} {:6.1} {:5.1} {:5.0} {:5.0} {:6.1} {:5.0} {:4.0} {:4.0}", c.iso3, ((m.gdp_real / s.0).powf(1.0 / years as f64) - 1.0) * 100.0, m.inflation * 100.0, m.unemployment * 100.0, s.1 * 100.0, m.debt / m.gdp * 100.0, (m.revenue - m.spending) / m.gdp * 100.0, c.politics.approval * 100.0, c.politics.stability * 100.0, peak[&c.id.i()] * 100.0);
    }
}

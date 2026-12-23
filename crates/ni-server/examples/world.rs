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
    for _ in 0..years * 12 {
        e.step_month(&[]);
        for c in e.world.countries.iter().filter(|c| c.full()) { let u = c.regions.iter().map(|r| r.unrest * r.pop.total()).sum::<f64>() / c.population().max(1e-9); let p = peak.entry(c.id.i()).or_default(); *p = p.max(u); }
    }
    println!("ziarno {seed}, {years} lat, {:.1} s", t.elapsed().as_secs_f64());
    let mut keys = BTreeMap::<String, usize>::new();
    for x in &e.world.events { *keys.entry(x.key.clone()).or_default() += 1; }
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{}", keys.iter().map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", "));
    for x in e.world.events.iter().filter(|x| ["politics.revolution", "politics.coup", "uprising", "uprising_wave", "politics.regime_change", "default", "hyperinflation"].contains(&x.key.as_str())) { println!("{:?} {} {}", x.date, x.key, x.countries.iter().map(|c| data.countries[c.i()].iso3.as_str()).collect::<Vec<_>>().join("+")); }
    println!("kraj  wzrost% infl% bezr% dług0 dług saldo% poparcie stab bunt(szczyt)");
    for c in e.world.countries.iter().filter(|c| c.full()) {
        let m = &c.econ.m;
        let s = start[c.id.i()];
        println!("{} {:6.1} {:6.1} {:5.1} {:5.0} {:5.0} {:6.1} {:5.0} {:4.0} {:4.0}", c.iso3, ((m.gdp_real / s.0).powf(1.0 / years as f64) - 1.0) * 100.0, m.inflation * 100.0, m.unemployment * 100.0, s.1 * 100.0, m.debt / m.gdp * 100.0, (m.revenue - m.spending) / m.gdp * 100.0, c.politics.approval * 100.0, c.politics.stability * 100.0, peak[&c.id.i()] * 100.0);
    }
}

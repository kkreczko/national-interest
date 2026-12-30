use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (seed, months): (u64, usize) = (args[1].parse().expect("seed"), args[2].parse().expect("months"));
    let start = std::env::var("NI_START").ok().and_then(|x| x.parse().ok()).unwrap_or(ni_core::genesis::START_YEAR);
    let data = Arc::new(GameData::load_start(&GameData::locate(), start).expect("data"));
    let mut e = ni_server::new_engine(data.clone(), seed, "en");
    let watch: Vec<CountryId> = args[3].split(',').filter_map(|k| data.find_country(k)).collect();
    let mut worst = (0.0f64, String::new());
    for month in 1..=months {
        e.step_month(&[]);
        for c in e.world.countries.iter().filter(|c| c.alive()) {
            let gap = (c.econ.x.books.rest / c.econ.m.gdp.max(1e-9)).abs();
            if gap > worst.0 { worst = (gap, format!("{} month {month}", c.iso3)); }
        }
        if month % 12 != 0 { continue; }
        for id in &watch {
            let c = e.world.country(*id);
            let (b, x, y) = (&c.econ.x.books, &c.econ.x.bonds, c.econ.m.gdp.max(1e-9));
            let mut s = Sides::default();
            for mut p in b.past.iter().copied() { for (a, v) in s.cells().into_iter().zip(p.cells()) { *a += 100.0 * *v / y; } }
            println!("{} {month:>3} state {:7.2} central {:7.2} private {:7.2} abroad {:7.2} | debt held by banks {:5.1} central {:5.1} abroad {:5.1} at home {:5.1} | banks owe abroad {:5.1} | growth {:6.2} prices {:6.2} work {:5.2} dollar {:.3}", c.iso3, s.state, s.central, s.private, s.abroad, 100.0 * x.bank / y, 100.0 * x.central / y, 100.0 * x.foreign / y, 100.0 * x.domestic / y, 100.0 * b.owed / y, 100.0 * c.econ.m.growth, 100.0 * c.econ.m.inflation, 100.0 * c.econ.m.unemployment, c.econ.m.fx);
        }
    }
    println!("largest unexplained change of a month: {:e} of yearly output, {}", worst.0, worst.1);
}

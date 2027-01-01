use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = a[0].parse().unwrap();
    let months: usize = a[1].parse().unwrap();
    let years: Vec<i32> = a[2..].iter().filter_map(|x| x.parse().ok()).collect();
    let root = GameData::locate();
    for year in GameData::starts(&root).into_iter().filter(|y| years.is_empty() || years.contains(y)) {
        let d = Arc::new(GameData::load_start(&root, year).unwrap());
        let mut e = ni_server::new_engine(d.clone(), seed, "en");
        let record = ni_economy::holdings::record(&e.world, &d);
        for h in &e.world.countries { for o in &e.world.countries { let v = record[h.id.i()][o.id.i()]; if v > 0.0 { println!("R\t{year}\t0\t{}\t{}\t{v:.4}", h.iso3, o.iso3); } } }
        for m in 0..=months {
            if m > 0 { e.step_month(&[]); }
            if m == 0 || m == months {
                for c in e.world.countries.iter().filter(|c| c.alive()) {
                    let fx = c.econ.m.fx.max(1e-12);
                    println!("C\t{year}\t{m}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.5}\t{:.4}\t{:.4}", c.iso3, c.econ.m.gdp / fx, c.econ.m.reserves, c.econ.m.fx, c.econ.m.exports / fx, c.econ.m.imports / fx, c.econ.x.capital_flow, c.market.size, c.market.cap / c.econ.m.gdp);
                    let mut capital = vec![0.0; c.firms.len()];
                    let mut small = 0.0;
                    for p in &c.econ.plants {
                        let i = p.industry.i();
                        let k = d.industries[i].capital * c.econ.x.cap_scale * p.capacity * p.utilization * WEEKS_PER_YEAR / fx;
                        match p.owner { Some(x) => capital[x.idx()] += k, None => small += k }
                    }
                    println!("K\t{year}\t{m}\t{}\t{:.4}\t{:.4}\t{:.4}", c.iso3, c.econ.x.cap_scale, small, capital.iter().sum::<f64>());
                    for f in c.firms.iter().filter(|f| !f.bankrupt) {
                        let owners: Vec<String> = f.owners.iter().map(|(o, s)| format!("{}:{s:.7}", match o { EntityRef::Firm(x) => format!("{}-{}", e.world.country(x.country()).iso3, x.idx()), EntityRef::Country(k) => format!("state-{}", e.world.country(*k).iso3), _ => "other".into() })).collect();
                        println!("F\t{year}\t{m}\t{}-{}\t{}\t{:?}\t{:.4}\t{:.4}\t{:.4}\t{}\t{:.4}", c.iso3, f.id.idx(), d.industries[f.industry.i()].id, f.ownership, ni_economy::act::value(f) / fx, f.revenue_y / fx, f.profit_y / fx, owners.join(","), capital[f.id.idx()]);
                    }
                }
            }
        }
    }
}

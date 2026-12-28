use ni_core::prelude::*;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (start, seed, years): (i32, u64, i32) = (a[0].parse().unwrap(), a[1].parse().unwrap(), a[2].parse().unwrap());
    let list: Vec<&str> = a[3].split(',').collect();
    let laws: Vec<(&str, f64)> = a.get(4).map_or(vec![], |x| x.split(',').filter_map(|y| y.split_once('=')).map(|(k, v)| (k, v.parse().unwrap())).collect());
    let mut e = ni_server::new_engine(Arc::new(GameData::load_start(&GameData::locate(), start).unwrap()), seed, "en");
    for _ in 0..2 { e.step_month(&[]); }
    let mut table = String::from("year,iso,rate,start,share,income,traffic,speed,drink,safety,fleet,roads,walkers\n");
    for y in 0..=years {
        for c in e.world.countries.iter().filter(|c| c.alive() && c.society.roads.ready) { let x = &c.society.roads; table += &format!("{},{},{:.3},{:.3},{:.3},{:.5},{}\n", e.world.date.year(), c.iso3, x.rate, x.base, x.share, c.econ.m.gdp_real / c.population() * 1000.0, x.parts.map(|v| format!("{v:.4}")).join(",")); }
        for iso in &list {
            let c = e.world.country(e.data.find_country(iso).unwrap());
            let x = &c.society.roads;
            println!("{:4} {iso} per 100k {:5.1} killed {:6.0} share of injuries {:.2} | {}", e.world.date.year(), x.rate, x.killed * 1000.0, x.share, ROAD_RISKS.iter().zip(x.parts).map(|(k, v)| format!("{k} {v:.2}")).collect::<Vec<_>>().join(" "));
        }
        if y == 0 { for iso in &list { let id = e.data.find_country(iso).unwrap(); for (k, v) in &laws { let p = e.data.policy(k).i(); e.world.country_mut(id).policies[p] = *v; } } }
        if y < years { for _ in 0..12 { e.step_month(&[]); } }
    }
    if let Some(to) = a.get(5) { std::fs::write(to, table).unwrap(); }
    let all: Vec<(f64, f64)> = e.world.countries.iter().filter(|c| c.society.roads.ready).map(|c| (c.society.roads.rate, c.population())).collect();
    println!("world {:.1} per 100k, {:.0} killed a year", all.iter().map(|x| x.0 * x.1).sum::<f64>() / all.iter().map(|x| x.1).sum::<f64>(), all.iter().map(|x| x.0 * x.1 / 100.0).sum::<f64>());
}

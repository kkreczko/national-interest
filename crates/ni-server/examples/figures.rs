use ni_core::prelude::*;
use std::sync::Arc;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let read = |i: usize, or: u64| args.get(i).and_then(|x| x.parse().ok()).unwrap_or(or);
    let (seed, months) = (read(1, 1), read(2, 24));
    let data = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(data, seed, "en");
    e.world.borders.quiet = args.iter().any(|x| x == "quiet");
    e.step_month(&[]);
    let t = std::time::Instant::now();
    for _ in 1..months { e.step_month(&[]); }
    eprintln!("{:.1} ms per month, {:?}", t.elapsed().as_secs_f64() * 1000.0 / (months - 1).max(1) as f64, e.spent().iter().map(|(k, v)| format!("{k} {v:.0}")).collect::<Vec<_>>());
    for c in &e.world.countries { let m = &c.econ.m; println!("{} {:.9e} {:.9e} {:.9e} {:.9e} {:.9e} {:.9e} {:.9e} {:.9e}", c.iso3, m.gdp, m.gdp_real, m.inflation, m.unemployment, m.exports, m.imports, c.politics.approval, c.population()); }
}

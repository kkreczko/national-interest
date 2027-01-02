use ni_core::prelude::*;
use std::sync::Arc;

const SHOWN: [&str; 15] = ["growth", "unemployment", "inflation", "crime", "education", "stability", "trust", "crime_toll", "investment", "home.price", "visitors", "prisoners", "productivity", "births_per_woman", "net_migration"];

fn year(w: &World) {
    let live: Vec<&Country> = w.countries.iter().filter(|c| c.alive()).collect();
    let dollars: f64 = live.iter().map(|c| c.econ.m.gdp / c.econ.m.fx).sum();
    let mean = |f: &dyn Fn(&Country) -> f64, by: &dyn Fn(&Country) -> f64| { let (s, n) = live.iter().fold((0.0, 1e-12), |a, c| (a.0 + f(c) * by(c), a.1 + by(c))); s / n };
    let money = |c: &Country| c.econ.m.gdp / c.econ.m.fx;
    let heads = |c: &Country| c.population();
    let mut rise: Vec<f64> = live.iter().map(|c| c.econ.m.inflation).collect();
    rise.sort_by(f64::total_cmp);
    println!("{} output {:.1} bn, growth {:.2}%, jobless {:.2}%, prices {:.2}% (middle state {:.2}%), crime {:.4}, education {:.4}, stability {:.4}, moved abroad {:.0} k, homes {:.0} bn", w.date.plus(-1).year(), dollars, 100.0 * mean(&|c| c.econ.m.growth, &money),
        100.0 * mean(&|c| c.econ.m.unemployment, &heads), 100.0 * mean(&|c| c.econ.m.inflation, &money), 100.0 * rise[rise.len() / 2], mean(&|c| c.society.crime, &heads), mean(&|c| c.society.education, &heads), mean(&|c| c.politics.stability, &heads),
        live.iter().map(|c| c.society.folk.left).sum::<f64>(), live.iter().map(|c| c.regions.iter().map(ni_economy::housing::worth).sum::<f64>() / c.econ.m.fx).sum::<f64>());
}
fn state(w: &World, d: &GameData, iso: &str) {
    let c = w.country(d.find_country(iso).expect("state"));
    let said = |k: &str| c.why.trails.get(k).and_then(|t| t.value).or_else(|| ni_core::why::figure(c, k));
    println!("  {} {}", iso, SHOWN.iter().map(|k| format!("{k} {}", said(k).map_or("-".into(), |v| format!("{v:.5}")))).collect::<Vec<_>>().join(", "));
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (seed, years): (u64, i32) = (a[1].parse().expect("seed"), a[2].parse().expect("years"));
    let states: Vec<&str> = a.get(3).map_or(vec![], |s| s.split(',').filter(|x| !x.is_empty()).collect());
    let push: Option<(&str, f64, &str)> = a.get(4).map(|s| { let p: Vec<&str> = s.split(':').collect(); (p[0], p[1].parse().expect("size"), p[2]) });
    let d = Arc::new(GameData::load(&GameData::locate()).expect("data"));
    let mut e = ni_server::new_engine(d.clone(), seed, "en");
    for month in 0..years * 12 {
        if let Some((what, by, iso)) = push.filter(|_| month >= 3) {
            let c = e.world.country_mut(d.find_country(iso).expect("state"));
            match what {
                "crime" => if month == 3 && let Some(k) = &mut c.society.anchor { k[2] += by; },
                "stability" => c.politics.stability = (c.politics.stability - by).max(0.0),
                _ => if month == 3 { let p = d.policy(what); c.policies[p.i()] *= by; },
            }
        }
        e.step_month(&[]);
        if month % 12 == 11 { year(&e.world); for s in &states { state(&e.world, &d, s); } }
    }
    for s in &states {
        let c = e.world.country(d.find_country(s).expect("state"));
        for k in ["crime", "education", "stability", "investment", "home.price", "visitors", "prisoners", "productivity", "births_per_woman", "net_migration", "business", "crime_toll", "trust", "capital_inflow"] {
            if let Some(x) = c.why.change(k, 12) { println!("  {s} {k}: {:.5} to {:.5}: {}", x.from, x.to, x.steps.iter().take(7).map(|p| format!("{} {:+.5}", p.key, p.value)).collect::<Vec<_>>().join(", ")); }
        }
    }
}

use ni_core::{engine::{Engine, Idle}, prelude::*};
use std::sync::Arc;
const BIG: [&str; 10] = ["POL", "CHN", "IND", "DEU", "USA", "JPN", "FRA", "GBR", "BRA", "KOR"];
struct Pace { real: f64, work: f64, load: f64, tfp: f64, folk: f64, jobless: f64, rate: f64 }
fn pace(e: &Engine, k: &str) -> Pace {
    let c = e.world.country(e.data.find_country(k).unwrap());
    let x = &c.econ.x;
    let (used, all) = c.econ.plants.iter().fold((0.0, 0.0), |a, p| { let v = p.capacity * e.data.industries[p.industry.i()].labor; (a.0 + v * p.utilization, a.1 + v) });
    Pace { real: x.gdp_real_months.last().copied().unwrap_or(1.0), work: c.econ.plants.iter().map(|p| p.workers).sum(), load: used / all, tfp: if x.tfp_index > 0.0 { x.tfp_index } else { 1.0 }, folk: c.regions.iter().flat_map(|r| r.pop.ages.iter().skip(4).take(9).flatten()).sum(), jobless: c.econ.m.unemployment, rate: c.econ.m.policy_rate }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (start, months): (i32, u32) = (a[1].parse().unwrap(), a[2].parse().unwrap());
    let d = Arc::new(GameData::load_start(&GameData::locate(), start).unwrap());
    let mut e = Engine::new(d.clone(), vec![Box::new(ni_economy::Economy)], Box::new(Idle), 7, "pl");
    for c in &e.world.countries {
        let def = &d.countries[c.id.i()];
        let x = &c.econ.x;
        println!("NEUTRAL {start} {} neutral {:.4} habit {:.4} rate {:.4} recorded {} inflation {:.4} expected {:.4} gdp {:.0}", c.iso3, x.neutral, x.habit, c.econ.m.policy_rate, def.ind.contains_key("policy_rate"), def.ind("inflation"), x.expected, c.econ.m.gdp);
    }
    if months == 0 { return; }
    let first = BIG.map(|k| pace(&e, k));
    for _ in 0..months {
        for c in &mut e.world.countries {
            let def = &d.countries[c.id.i()];
            let k = 1.0 + (def.ind("birth_rate") - def.ind("death_rate") + def.ind("net_migration") / def.ind("population").max(1.0)).clamp(-0.01, 0.03) / 12.0;
            for r in &mut c.regions { for v in r.pop.ages.iter_mut().flatten() { *v *= k; } for g in &mut r.groups { g.size *= k; } }
        }
        e.step_month(&[]);
    }
    let (mut strict, mut whole) = (vec![], vec![]);
    for (k, a) in BIG.iter().zip(&first) {
        let b = pace(&e, k);
        let y = 12.0 / f64::from(months);
        let (growth, trend) = ((b.real / a.real).powf(y) - 1.0, (b.tfp / a.tfp).powf(y) - 1.0);
        let (work, load) = (b.work / a.work, b.load - a.load);
        println!("{start} {k} growth {:.1} trend {:.1} people {:.1} jobs {work:.3} capacity {load:+.3} jobless {:.1} -> {:.1} rate {:.1} -> {:.1}", growth * 100.0, trend * 100.0, ((b.folk / a.folk).powf(y) - 1.0) * 100.0, a.jobless * 100.0, b.jobless * 100.0, a.rate * 100.0, b.rate * 100.0);
        let hands = b.folk / a.folk;
        let more = hands.powf(y);
        if (growth - trend).abs() > 0.008 || work < 0.985 || load.abs() > 0.02 { whole.push(k); }
        if ((1.0 + growth) / more - 1.0 - trend).abs() > 0.008 || work / hands < 0.985 || load.abs() > 0.02 { strict.push(k); }
    }
    println!("{start} outside the strict threshold: {whole:?}, per person of working age: {strict:?}");
}
